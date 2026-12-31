//! Núcleo da aplicação: casos de uso da Fase 1 (setup, autenticação, sessão, bloqueio,
//! recuperação, troca de senha, auditoria, backup/restauração e remoção segura).

use crate::ports::{
    AuditRecord, BackupRecord, BootstrapData, RestoreReport, StoragePort, UserRecord,
};
use crate::security::crypto::{self, KdfParams, SecretKey};
use crate::security::vault::{self, VaultFile};
use chrono::{DateTime, Utc};
use odontoclinic_domain::audit::{AuditAction, AuditEvent};
use odontoclinic_domain::ports::Clock;
use odontoclinic_domain::role::{Permission, Role};
use odontoclinic_shared::dto::{
    AppearanceSettings, AppInfoDto, AuditListDto, AuditLogDto, BackupInfoDto, BackupListDto, BootstrapStatusDto,
    ChangePasswordInput, DashboardWidgetPref, LocalAppSettings, LocalSettingsDto, LoginInput, RecoverAccessInput,
    RecoverAccessResult, RestoreBackupInput, RestoreReportDto, SafeRemovalInput,
    SafeRemovalReportDto, SessionDto, SessionUserDto, SetupInput, SetupResult, SystemDiagnosticsDto,
    UpdateLocalSettingsInput, ALLOWED_AUTO_LOCK_MINUTES, APPEARANCE_DENSITIES, APPEARANCE_FONTS, APPEARANCE_MOTIONS,
    APPEARANCE_PALETTES, APPEARANCE_RADII, APPEARANCE_THEMES, APP_VERSION, DASHBOARD_WIDGET_IDS,
};
use odontoclinic_shared::error::{codes, AppError, AppResult};
use odontoclinic_shared::time::{format_datetime_br, to_iso_utc};
use odontoclinic_shared::validation::{
    normalize_username, validate_non_empty, validate_password, MAX_PASSWORD_LEN,
};
use parking_lot::Mutex;
use std::sync::Arc;
use uuid::Uuid;

const MAX_PENDING_FAILURES: usize = 100;
const DEFAULT_BACKUP_ROTATION: u32 = 10;

struct SessionState {
    user: UserRecord,
    last_activity: DateTime<Utc>,
}

struct PendingFailure {
    username: String,
    at: DateTime<Utc>,
}

struct CoreState {
    dek: Option<SecretKey>,
    session: Option<SessionState>,
    pending_failures: Vec<PendingFailure>,
    clinic_name: Option<String>,
}

/// Fachada da aplicação. Uma única instância vive no estado gerenciado do Tauri.
pub struct AppCore {
    pub(crate) storage: Arc<dyn StoragePort>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) kdf: KdfParams,
    state: Mutex<CoreState>,
}

impl AppCore {
    pub fn new(storage: Arc<dyn StoragePort>, clock: Arc<dyn Clock>, kdf: KdfParams) -> Self {
        Self {
            storage,
            clock,
            kdf,
            state: Mutex::new(CoreState {
                dek: None,
                session: None,
                pending_failures: Vec::new(),
                clinic_name: None,
            }),
        }
    }

    /// Construtor de produção: Argon2id com parâmetros fortes.
    pub fn production(storage: Arc<dyn StoragePort>, clock: Arc<dyn Clock>) -> Self {
        Self::new(storage, clock, KdfParams::PRODUCTION)
    }

    // -----------------------------------------------------------------------
    // Helpers internos
    // -----------------------------------------------------------------------

    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.clock.now_utc()
    }

    pub(crate) fn sanitize_settings(mut s: LocalAppSettings) -> LocalAppSettings {
        s.auto_lock_minutes = s.auto_lock_minutes.clamp(1, 120);
        if s.backup_rotation == 0 {
            s.backup_rotation = DEFAULT_BACKUP_ROTATION;
        }
        s.backup_rotation = s.backup_rotation.clamp(1, 100);
        s
    }

    pub(crate) fn load_local_settings(&self) -> LocalAppSettings {
        match self.storage.read_settings() {
            Ok(Some(raw)) => match serde_json::from_str::<LocalAppSettings>(&raw) {
                Ok(parsed) => Self::sanitize_settings(parsed),
                Err(_) => {
                    tracing::warn!(code = "SETTINGS_INVALID_JSON");
                    LocalAppSettings::default()
                }
            },
            _ => LocalAppSettings::default(),
        }
    }

    pub(crate) fn save_local_settings(&self, settings: &LocalAppSettings) -> AppResult<()> {
        let raw = serde_json::to_string_pretty(settings)
            .map_err(|_| AppError::internal("Falha ao serializar configurações locais"))?;
        self.storage.write_settings(&raw)
    }

    pub(crate) fn read_vault_optional(&self) -> AppResult<Option<VaultFile>> {
        match self.storage.read_vault()? {
            Some(raw) => Ok(Some(VaultFile::parse(&raw)?)),
            None => Ok(None),
        }
    }

    pub(crate) fn read_vault_required(&self) -> AppResult<VaultFile> {
        self.read_vault_optional()?
            .ok_or_else(|| AppError::new(codes::VAULT_NOT_FOUND, "Cofre de chaves não encontrado"))
    }

    pub(crate) fn make_audit(
        &self,
        actor: Option<&UserRecord>,
        action: AuditAction,
        entity: &str,
        entity_id: Option<String>,
        summary: impl Into<String>,
    ) -> AuditEvent {
        AuditEvent {
            id: Uuid::new_v4(),
            timestamp_utc: self.now(),
            user_id: actor.map(|u| u.id),
            user_role: actor.map(|u| u.role.as_str().to_string()),
            action,
            entity: entity.to_string(),
            entity_id,
            summary: summary.into(),
            before_json: None,
            after_json: None,
        }
    }

    /// Cópia da DEK ativa (para embrulhar novos slots no cofre). Falha se a sessão estiver bloqueada.
    pub(crate) fn clone_dek(&self) -> AppResult<SecretKey> {
        let st = self.state.lock();
        st.dek
            .as_ref()
            .cloned()
            .ok_or_else(|| AppError::session_required("Sessão bloqueada. Entre novamente."))
    }

    /// Atualiza o nome da clínica mantido em memória para a sessão atual.
    pub(crate) fn set_clinic_name_memory(&self, name: String) {
        self.state.lock().clinic_name = Some(name);
    }

    /// Aplica uma alteração ao usuário da sessão ativa (ex.: ao editar o próprio cadastro).
    pub(crate) fn update_session_user(&self, f: impl FnOnce(&mut UserRecord)) {
        let mut st = self.state.lock();
        if let Some(s) = st.session.as_mut() {
            f(&mut s.user);
        }
    }

    /// Fecha o banco e zera a chave/sessão em memória, sem auditar.
    fn close_all_silent(&self) {
        self.storage.close_database();
        let mut st = self.state.lock();
        st.dek = None;
        st.session = None;
    }

    pub(crate) fn append_audit_best_effort(&self, event: &AuditEvent) {
        if let Err(e) = self.storage.append_audit(event) {
            tracing::warn!(code = "AUDIT_APPEND_FAILED", error_code = %e.code);
        }
    }

    fn record_failure(&self, username: &str) {
        let mut st = self.state.lock();
        if st.pending_failures.len() >= MAX_PENDING_FAILURES {
            st.pending_failures.remove(0);
        }
        st.pending_failures.push(PendingFailure {
            username: username.trim().to_lowercase(),
            at: self.now(),
        });
    }

    fn flush_pending_failures(&self) {
        let pending: Vec<PendingFailure> = {
            let mut st = self.state.lock();
            std::mem::take(&mut st.pending_failures)
        };
        for failure in pending {
            let event = AuditEvent {
                id: Uuid::new_v4(),
                timestamp_utc: failure.at,
                user_id: None,
                user_role: None,
                action: AuditAction::LoginFail,
                entity: "auth".into(),
                entity_id: None,
                summary: format!("Tentativa de login malsucedida para o usuário '{}'", failure.username),
                before_json: None,
                after_json: None,
            };
            self.append_audit_best_effort(&event);
        }
    }

    /// Bloqueia a sessão (se houver), audita e destrói a chave em memória.
    fn lock_internal(&self, user: Option<&UserRecord>, action: AuditAction, summary: &str) {
        if let Some(u) = user {
            if self.storage.db_is_open() {
                let ev = self.make_audit(Some(u), action, "session", None, summary);
                self.append_audit_best_effort(&ev);
            }
        }
        self.storage.close_database();
        let mut st = self.state.lock();
        st.dek = None;
        st.session = None;
    }

    /// Verifica inatividade; se expirou, bloqueia e retorna `true`.
    fn check_timeout(&self) -> AppResult<bool> {
        let timeout_min = self.load_local_settings().auto_lock_minutes as i64;
        let expired_user = {
            let st = self.state.lock();
            match &st.session {
                Some(s) if (self.now() - s.last_activity).num_seconds() >= timeout_min * 60 => {
                    Some(s.user.clone())
                }
                _ => None,
            }
        };
        if let Some(user) = expired_user {
            self.lock_internal(Some(&user), AuditAction::Lock, "Bloqueio automático por inatividade");
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn require_authenticated(&self) -> AppResult<UserRecord> {
        self.check_timeout()?;
        let st = self.state.lock();
        st.session
            .as_ref()
            .map(|s| s.user.clone())
            .ok_or_else(|| AppError::session_required("Sessão bloqueada. Entre novamente."))
    }

    pub(crate) fn require_permission(&self, permission: Permission) -> AppResult<UserRecord> {
        let user = self.require_authenticated()?;
        if !user.role.can(permission) {
            return Err(AppError::forbidden("Seu perfil não tem permissão para esta operação"));
        }
        Ok(user)
    }

    fn session_dto(&self, st: &CoreState) -> SessionDto {
        let settings = self.load_local_settings();
        let now = self.now();
        match &st.session {
            Some(s) => SessionDto {
                authenticated: true,
                user: Some(Self::session_user_dto(&s.user)),
                timeout_minutes: settings.auto_lock_minutes,
                idle_seconds: (now - s.last_activity).num_seconds().max(0),
                clinic_name: st.clinic_name.clone(),
                auto_lock_minutes_allowed: ALLOWED_AUTO_LOCK_MINUTES.to_vec(),
            },
            None => SessionDto {
                authenticated: false,
                user: None,
                timeout_minutes: settings.auto_lock_minutes,
                idle_seconds: 0,
                clinic_name: st.clinic_name.clone(),
                auto_lock_minutes_allowed: ALLOWED_AUTO_LOCK_MINUTES.to_vec(),
            },
        }
    }

    fn session_user_dto(user: &UserRecord) -> SessionUserDto {
        SessionUserDto {
            user_id: user.id.to_string(),
            username: user.username.clone(),
            display_name: user.display_name.clone(),
            role: user.role.as_str().to_string(),
            dentist_id: user.dentist_id.map(|d| d.to_string()),
            permissions: user.role.permissions().iter().map(|p| p.as_str().to_string()).collect(),
        }
    }

    // -----------------------------------------------------------------------
    // Bootstrap / estado público
    // -----------------------------------------------------------------------

    pub fn bootstrap_status(&self) -> AppResult<BootstrapStatusDto> {
        let vault = self.read_vault_optional()?;
        let db_exists = self.storage.db_file_exists();
        let vault_exists = vault.is_some();
        let initialized = db_exists && vault_exists;
        let users = if initialized { vault.as_ref().map(|v| v.users()).unwrap_or_default() } else { Vec::new() };
        let clinic_name = if initialized { vault.as_ref().and_then(|v| v.clinic_name.clone()) } else { None };
        Ok(BootstrapStatusDto {
            initialized,
            db_exists,
            vault_exists,
            users,
            clinic_name,
            settings: self.load_local_settings().to_dto(),
            app_version: APP_VERSION.to_string(),
            portable_root: self.storage.portable_root(),
        })
    }

    pub fn app_info(&self) -> AppInfoDto {
        let cipher_version = if self.storage.db_is_open() {
            self.storage.cipher_version().ok().flatten()
        } else {
            None
        };
        AppInfoDto {
            app_version: APP_VERSION.to_string(),
            portable_root: self.storage.portable_root(),
            data_dir: self.storage.data_dir(),
            logs_dir: self.storage.logs_dir(),
            backup_dir: self.storage.backup_dir(),
            db_path: self.storage.db_path(),
            cipher_version,
            instance_lock_path: self.storage.lock_file_path(),
            webview2_fixed_runtime: false,
        }
    }

    /// Diagnóstico técnico somente leitura (perfil Técnico/QA). Não expõe dados clínicos/PII.
    pub fn system_diagnostics(&self) -> AppResult<SystemDiagnosticsDto> {
        let actor = self.require_permission(Permission::SystemDiagnosticsView)?;
        let db_open = self.storage.db_is_open();
        let cipher_version = if db_open {
            self.storage.cipher_version().ok().flatten()
        } else {
            None
        };
        let db_path = self.storage.db_path();
        let db_size_bytes = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
        let (integrity_ok, integrity_message) = if db_open {
            match self.storage.full_integrity_check() {
                Ok(()) => (true, "Integridade do banco verificada com sucesso (SQLCipher PRAGMA integrity_check).".to_string()),
                Err(err) => (false, format!("Falha na verificação de integridade: {}", err.message)),
            }
        } else {
            (false, "Banco de dados está fechado no momento.".to_string())
        };
        let backups = self.storage.list_backups().unwrap_or_default();
        let last = backups
            .iter()
            .max_by(|a, b| a.created_at.cmp(&b.created_at))
            .map(|b| (b.created_at.clone(), b.file_name.clone()));
        let now = self.now();
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::View,
            "system_diagnostics",
            None,
            "Diagnóstico técnico do sistema consultado",
        );
        self.append_audit_best_effort(&audit);
        Ok(SystemDiagnosticsDto {
            app_version: APP_VERSION.to_string(),
            checked_at: to_iso_utc(now),
            portable_root: self.storage.portable_root(),
            data_dir: self.storage.data_dir(),
            logs_dir: self.storage.logs_dir(),
            backup_dir: self.storage.backup_dir(),
            db_path,
            cipher_version,
            db_open,
            db_size_bytes,
            integrity_ok,
            integrity_message,
            backups_count: backups.len(),
            last_backup_at: last.as_ref().map(|(at, _)| at.clone()),
            last_backup_file: last.map(|(_, name)| name),
            webview2_fixed_runtime: false,
        })
    }

    // -----------------------------------------------------------------------
    // Setup inicial
    // -----------------------------------------------------------------------

    pub fn setup(&self, input: SetupInput) -> AppResult<SetupResult> {
        if self.storage.db_file_exists() || self.storage.read_vault()?.is_some() {
            return Err(AppError::already_initialized("O sistema já foi configurado neste dispositivo"));
        }
        if self.state.lock().session.is_some() {
            return Err(AppError::already_initialized("Já existe uma sessão ativa"));
        }

        let clinic_name = input.clinic_name.trim().to_string();
        validate_non_empty("Nome da clínica", &clinic_name, 120)?;
        let admin_name = input.admin_name.trim().to_string();
        validate_non_empty("Nome do administrador", &admin_name, 120)?;
        let username = normalize_username(&input.username)?;
        validate_password(&input.password)?;

        let now = self.now();
        let admin_id = Uuid::new_v4();
        let dek = crypto::generate_dek()?;
        let recovery_code = crypto::generate_recovery_code()?;

        let password_slot = vault::create_password_slot(
            admin_id,
            &username,
            &admin_name,
            Role::Administrador,
            &input.password,
            &dek,
            &self.kdf,
            now,
        )?;
        let recovery_slot = vault::create_recovery_slot(
            admin_id,
            &username,
            &admin_name,
            Role::Administrador,
            &recovery_code,
            &dek,
            &self.kdf,
            now,
        )?;

        let vault_file = VaultFile {
            version: vault::VAULT_VERSION,
            clinic_name: Some(clinic_name.clone()),
            slots: vec![password_slot, recovery_slot],
        };

        let password_hash = crypto::hash_password(&input.password, &self.kdf)?;
        let admin = UserRecord {
            id: admin_id,
            username: username.clone(),
            password_hash,
            display_name: admin_name,
            role: Role::Administrador,
            dentist_id: None,
            active: true,
            created_at: now,
            updated_at: now,
        };

        let mut setup_audit = self.make_audit(
            Some(&admin),
            AuditAction::Setup,
            "clinic",
            Some(admin_id.to_string()),
            "Configuração inicial da clínica",
        );
        setup_audit.after_json = Some(
            serde_json::json!({ "demo_seed_enabled": input.load_demo_data }).to_string(),
        );

        let bootstrap = BootstrapData {
            clinic_name: clinic_name.clone(),
            admin,
            demo_seed_enabled: input.load_demo_data,
            setup_audit,
        };

        // 1) Cria o banco criptografado (se falhar, remove resíduos).
        if let Err(e) = self.storage.create_database(&dek, &bootstrap) {
            let _ = self.storage.remove_database_files();
            return Err(e);
        }

        // 2) Grava o cofre atomicamente. Se falhar, desfaz o banco para não deixar estado órfão.
        let vault_json = vault_file.to_json_pretty()?;
        if let Err(e) = self.storage.write_vault(&vault_json) {
            let _ = self.storage.remove_database_files();
            return Err(e);
        }

        tracing::info!(code = "SETUP_OK");
        Ok(SetupResult {
            recovery_code,
            clinic_name,
            username,
            demo_seed_enabled: input.load_demo_data,
        })
    }

    // -----------------------------------------------------------------------
    // Login / bloqueio / sessão
    // -----------------------------------------------------------------------

    pub fn login(&self, input: LoginInput) -> AppResult<SessionDto> {
        if self.state.lock().session.is_some() {
            return Err(AppError::conflict("Já existe uma sessão autenticada. Bloqueie a tela antes de trocar de usuário."));
        }
        let username_input = input.username.trim().to_string();
        if username_input.is_empty() {
            return Err(AppError::validation("Informe o usuário"));
        }
        if input.password.is_empty() {
            return Err(AppError::validation("Informe a senha"));
        }

        let vault_file = self.read_vault_required()?;
        let slot = match vault_file.password_slot_by_username(&username_input) {
            Some(s) => s.clone(),
            None => {
                self.record_failure(&username_input);
                return Err(AppError::invalid_credentials("Usuário ou senha inválidos"));
            }
        };

        // A autenticação criptográfica (unwrap da DEK) já falha se a senha estiver errada.
        let dek = match vault::unwrap_slot(&slot, &input.password) {
            Ok(k) => k,
            Err(_) => {
                self.record_failure(&username_input);
                return Err(AppError::invalid_credentials("Usuário ou senha inválidos"));
            }
        };

        // Garante estado limpo antes de abrir o banco.
        self.storage.close_database();
        self.storage.open_database(&dek)?;

        let user = match self.storage.find_user_by_id(slot.user_id) {
            Ok(Some(u)) => u,
            Ok(None) => {
                self.record_failure(&username_input);
                self.storage.close_database();
                return Err(AppError::invalid_credentials("Usuário ou senha inválidos"));
            }
            Err(e) => {
                self.storage.close_database();
                return Err(e);
            }
        };

        if !crypto::verify_password(&input.password, &user.password_hash) {
            self.record_failure(&username_input);
            self.storage.close_database();
            return Err(AppError::invalid_credentials("Usuário ou senha inválidos"));
        }
        if !user.active {
            self.storage.close_database();
            return Err(AppError::new(codes::ACCOUNT_INACTIVE, "Usuário inativo. Procure o administrador."));
        }

        let now = self.now();
        {
            let mut st = self.state.lock();
            st.clinic_name = vault_file.clinic_name.clone();
            st.dek = Some(dek);
            st.session = Some(SessionState { user: user.clone(), last_activity: now });
        }

        // Persiste falhas anteriores (ocorridas com o banco fechado) e registra o login.
        self.flush_pending_failures();
        let login_audit = self.make_audit(Some(&user), AuditAction::Login, "session", Some(user.id.to_string()), "Login realizado com sucesso");
        if let Err(e) = self.storage.append_audit(&login_audit) {
            self.close_all_silent();
            return Err(e);
        }

        tracing::info!(code = "AUTH_LOGIN_OK", role = user.role.as_str());
        let st = self.state.lock();
        Ok(self.session_dto(&st))
    }

    /// Bloqueio manual da tela. Idempotente.
    pub fn lock(&self) -> AppResult<SessionDto> {
        let user = self.state.lock().session.as_ref().map(|s| s.user.clone());
        if let Some(u) = user {
            self.lock_internal(Some(&u), AuditAction::Lock, "Tela bloqueada manualmente");
        }
        let st = self.state.lock();
        Ok(self.session_dto(&st))
    }

    /// Heartbeat: verifica expiração sem renovar a atividade.
    pub fn heartbeat(&self) -> AppResult<SessionDto> {
        self.check_timeout()?;
        let st = self.state.lock();
        Ok(self.session_dto(&st))
    }

    /// Atividade do usuário: renova o timestamp de inatividade (se ainda não expirou).
    pub fn touch_activity(&self) -> AppResult<SessionDto> {
        if !self.check_timeout()? {
            let mut st = self.state.lock();
            let now = self.now();
            if let Some(s) = st.session.as_mut() {
                s.last_activity = now;
            }
        }
        let st = self.state.lock();
        Ok(self.session_dto(&st))
    }

    pub fn current_session(&self) -> AppResult<SessionDto> {
        self.check_timeout()?;
        let st = self.state.lock();
        Ok(self.session_dto(&st))
    }

    // -----------------------------------------------------------------------
    // Recuperação de acesso e troca de senha
    // -----------------------------------------------------------------------

    pub fn recover_access(&self, input: RecoverAccessInput) -> AppResult<RecoverAccessResult> {
        if self.state.lock().session.is_some() {
            return Err(AppError::conflict("Bloqueie a sessão atual antes de usar o código de recuperação"));
        }
        let normalized_code = crypto::normalize_recovery_code(&input.recovery_code)?;
        validate_password(&input.new_password)?;
        let vault_file = self.read_vault_required()?;
        let old_vault_json = self.storage.read_vault()?.unwrap_or_default();

        let (user_id, dek) = match vault_file.find_recovery_user(&normalized_code)? {
            Some(found) => found,
            None => return Err(AppError::invalid_credentials("Código de recuperação inválido")),
        };

        self.storage.close_database();
        self.storage.open_database(&dek)?;

        let result = (|| -> AppResult<RecoverAccessResult> {
            let user = self
                .storage
                .find_user_by_id(user_id)?
                .ok_or_else(|| AppError::invalid_credentials("Usuário do código de recuperação não existe"))?;
            if !user.active {
                return Err(AppError::new(codes::ACCOUNT_INACTIVE, "Usuário inativo. Procure o administrador."));
            }
            if user.role != Role::Administrador {
                return Err(AppError::forbidden("A recuperação por código só é permitida para administradores"));
            }

            let now = self.now();
            let new_password_hash = crypto::hash_password(&input.new_password, &self.kdf)?;
            let new_recovery_code = crypto::generate_recovery_code()?;
            let new_password_slot = vault::create_password_slot(
                user.id,
                &user.username,
                &user.display_name,
                user.role,
                &input.new_password,
                &dek,
                &self.kdf,
                now,
            )?;
            let new_recovery_slot = vault::create_recovery_slot(
                user.id,
                &user.username,
                &user.display_name,
                user.role,
                &new_recovery_code,
                &dek,
                &self.kdf,
                now,
            )?;

            let mut new_vault = vault_file.clone();
            new_vault.update_user_metadata(user.id, &user.username, &user.display_name, user.role);
            new_vault.upsert_password_slot(new_password_slot);
            new_vault.set_recovery_slot(new_recovery_slot);
            let new_vault_json = new_vault.to_json_pretty()?;

            // 1) grava cofre novo; 2) atualiza hash da senha no banco (rollback do cofre se falhar).
            self.storage.write_vault(&new_vault_json)?;
            if let Err(e) = self.storage.update_password_hash(user.id, &new_password_hash) {
                let _ = self.storage.write_vault(&old_vault_json);
                return Err(e);
            }

            let audit = AuditEvent {
                id: Uuid::new_v4(),
                timestamp_utc: now,
                user_id: Some(user.id),
                user_role: Some(user.role.as_str().to_string()),
                action: AuditAction::RecoverAccess,
                entity: "user".into(),
                entity_id: Some(user.id.to_string()),
                summary: "Acesso recuperado por código de recuperação; senha e código renovados".into(),
                before_json: None,
                after_json: None,
            };
            self.storage.append_audit(&audit)?;

            tracing::info!(code = "AUTH_RECOVER_OK");
            Ok(RecoverAccessResult { new_recovery_code, username: user.username.clone() })
        })();

        // Sempre fecha o banco e descarta a DEK após a recuperação (o usuário deve fazer login).
        self.storage.close_database();
        result
    }

    pub fn change_password(&self, input: ChangePasswordInput) -> AppResult<()> {
        let user = self.require_authenticated()?;
        if !crypto::verify_password(&input.current_password, &user.password_hash) {
            return Err(AppError::invalid_credentials("Senha atual incorreta"));
        }
        validate_password(&input.new_password)?;
        if input.new_password.len() > MAX_PASSWORD_LEN {
            return Err(AppError::validation("Senha muito longa"));
        }
        if input.new_password == input.current_password {
            return Err(AppError::validation("A nova senha deve ser diferente da senha atual"));
        }

        let vault_file = self.read_vault_required()?;
        let old_vault_json = self.storage.read_vault()?.unwrap_or_default();
        let now = self.now();

        let (new_vault, new_hash) = {
            let st = self.state.lock();
            let dek = st.dek.as_ref().ok_or_else(|| AppError::session_required("Sessão bloqueada. Entre novamente."))?;
            let new_slot = vault::create_password_slot(
                user.id,
                &user.username,
                &user.display_name,
                user.role,
                &input.new_password,
                dek,
                &self.kdf,
                now,
            )?;
            let mut new_vault = vault_file.clone();
            new_vault.upsert_password_slot(new_slot);
            let new_hash = crypto::hash_password(&input.new_password, &self.kdf)?;
            (new_vault, new_hash)
        };
        let new_vault_json = new_vault.to_json_pretty()?;

        self.storage.write_vault(&new_vault_json)?;
        if let Err(e) = self.storage.update_password_hash(user.id, &new_hash) {
            let _ = self.storage.write_vault(&old_vault_json);
            return Err(e);
        }

        {
            let mut st = self.state.lock();
            if let Some(s) = st.session.as_mut() {
                s.user.password_hash = new_hash;
                s.last_activity = now;
            }
        }

        let audit = self.make_audit(
            Some(&user),
            AuditAction::ChangePassword,
            "user",
            Some(user.id.to_string()),
            "Senha alterada pelo próprio usuário",
        );
        self.storage.append_audit(&audit)?;
        tracing::info!(code = "AUTH_CHANGE_PASSWORD_OK");
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Configurações locais (Fase 1: bloqueio/backup; aparência completa na Fase 2)
    // -----------------------------------------------------------------------

    pub fn update_local_settings(&self, input: UpdateLocalSettingsInput) -> AppResult<LocalSettingsDto> {
        self.require_permission(Permission::SettingsBackupManage)?;
        let mut settings = self.load_local_settings();
        if let Some(minutes) = input.auto_lock_minutes {
            if !(1..=120).contains(&minutes) {
                return Err(AppError::validation("Tempo de bloqueio deve estar entre 1 e 120 minutos"));
            }
            settings.auto_lock_minutes = minutes;
        }
        if let Some(flag) = input.backup_on_exit {
            settings.backup_on_exit = flag;
        }
        if let Some(rotation) = input.backup_rotation {
            if !(1..=100).contains(&rotation) {
                return Err(AppError::validation("Retenção de backups deve estar entre 1 e 100 arquivos"));
            }
            settings.backup_rotation = rotation;
        }
        self.save_local_settings(&settings)?;
        let user = self.require_authenticated()?;
        let audit = self.make_audit(
            Some(&user),
            AuditAction::Update,
            "settings",
            None,
            "Preferências locais atualizadas (bloqueio/backup)",
        );
        self.storage.append_audit(&audit)?;
        Ok(settings.to_dto())
    }

    // -----------------------------------------------------------------------
    // Aparência e personalização (Fase 2) — preferência local da interface
    // -----------------------------------------------------------------------

    /// Atualiza tema, paleta, fonte, densidade, raio, movimento, sidebar e widgets do painel.
    /// Qualquer usuário autenticado pode personalizar a própria interface (é preferência local).
    pub fn update_appearance(&self, input: AppearanceSettings) -> AppResult<LocalSettingsDto> {
        self.require_authenticated()?;
        let appearance = validate_appearance(input)?;
        let mut settings = self.load_local_settings();
        settings.appearance = appearance;
        self.save_local_settings(&settings)?;
        Ok(settings.to_dto())
    }

    // -----------------------------------------------------------------------
    // Auditoria
    // -----------------------------------------------------------------------

    pub fn list_audit(&self, limit: u32) -> AppResult<AuditListDto> {
        self.require_permission(Permission::AuditView)?;
        let limit = limit.clamp(1, 500);
        let events = self.storage.list_audit(limit)?;
        let events = events.into_iter().map(Self::audit_to_dto).collect();
        Ok(AuditListDto { events, limit })
    }

    fn audit_to_dto(r: AuditRecord) -> AuditLogDto {
        AuditLogDto {
            id: r.id.to_string(),
            timestamp_utc: to_iso_utc(r.timestamp_utc),
            timestamp_br: format_datetime_br(r.timestamp_utc),
            user_id: r.user_id.map(|u| u.to_string()),
            user_role: r.user_role,
            action: r.action,
            entity: r.entity,
            entity_id: r.entity_id,
            summary: r.summary,
            before_json: r.before_json,
            after_json: r.after_json,
        }
    }

    // -----------------------------------------------------------------------
    // Backup / restauração
    // -----------------------------------------------------------------------

    fn backup_to_dto(r: BackupRecord) -> BackupInfoDto {
        BackupInfoDto {
            file_name: r.file_name,
            created_at: r.created_at,
            size_bytes: r.size_bytes,
            reason: r.reason,
            clinic_name: r.clinic_name,
            db_sha256: r.db_sha256,
        }
    }

    pub fn backup_now(&self) -> AppResult<BackupInfoDto> {
        let user = self.require_permission(Permission::SettingsBackupManage)?;
        let mut settings = self.load_local_settings();
        let record = self.storage.create_backup("manual", settings.backup_rotation)?;
        let audit = self.make_audit(
            Some(&user),
            AuditAction::Backup,
            "backup",
            Some(record.file_name.clone()),
            format!("Backup manual criado: {}", record.file_name),
        );
        self.append_audit_best_effort(&audit);
        settings.last_backup_at = Some(to_iso_utc(self.now()));
        if let Err(e) = self.save_local_settings(&settings) {
            tracing::warn!(code = "SETTINGS_SAVE_FAILED", error_code = %e.code);
        }
        tracing::info!(code = "BACKUP_OK", reason = "manual");
        Ok(Self::backup_to_dto(record))
    }

    pub fn list_backups(&self) -> AppResult<BackupListDto> {
        self.require_permission(Permission::SettingsBackupManage)?;
        let backups = self.storage.list_backups()?.into_iter().map(Self::backup_to_dto).collect();
        Ok(BackupListDto { backups, backup_dir: self.storage.backup_dir() })
    }

    pub fn restore_backup(&self, input: RestoreBackupInput) -> AppResult<RestoreReportDto> {
        let user = self.require_permission(Permission::SettingsBackupManage)?;
        let file_name = input.file_name.trim().to_string();
        let RestoreReport { restored_from, pre_restore_backup, integrity_ok } = self.storage.restore_backup(&file_name)?;
        let audit = self.make_audit(
            Some(&user),
            AuditAction::Restore,
            "backup",
            Some(restored_from.clone()),
            format!(
                "Banco restaurado de '{}'; backup pré-restauração: {}",
                restored_from,
                pre_restore_backup.as_deref().unwrap_or("nenhum")
            ),
        );
        self.append_audit_best_effort(&audit);
        tracing::info!(code = "RESTORE_OK");
        Ok(RestoreReportDto {
            restored_from,
            pre_restore_backup,
            integrity_ok,
            message: "Backup restaurado e validado com sucesso.".to_string(),
        })
    }

    /// Preparação para remoção segura: integrity check completo, backup opcional, auditoria,
    /// fechamento do banco e descarte da chave. A ejeção da mídia é feita na camada desktop.
    pub fn prepare_safe_removal(&self, input: SafeRemovalInput) -> AppResult<SafeRemovalReportDto> {
        let user = self.require_permission(Permission::SettingsBackupManage)?;
        let settings = self.load_local_settings();

        self.storage.full_integrity_check()?;

        let mut backup_created = None;
        if input.run_backup {
            let record = self.storage.create_backup("pre-remocao", settings.backup_rotation)?;
            let audit = self.make_audit(
                Some(&user),
                AuditAction::Backup,
                "backup",
                Some(record.file_name.clone()),
                format!("Backup rápido antes da remoção: {}", record.file_name),
            );
            self.append_audit_best_effort(&audit);
            backup_created = Some(record.file_name);
        }

        let audit = self.make_audit(
            Some(&user),
            AuditAction::SafeRemove,
            "session",
            None,
            "Remoção segura preparada: banco validado, fechado e chave descartada",
        );
        self.append_audit_best_effort(&audit);

        self.storage.close_database();
        {
            let mut st = self.state.lock();
            st.dek = None;
            st.session = None;
        }

        tracing::info!(code = "SAFE_REMOVE_READY");
        Ok(SafeRemovalReportDto {
            backup_created,
            integrity_ok: true,
            db_closed: true,
            instance_lock_released: false,
            volume_ejected: false,
            message: "Banco validado, fechado e chaves descartadas da memória.".to_string(),
        })
    }

    /// Encerramento seguro do processo: backup opcional, auditoria de saída, fecha banco e zera chaves.
    pub fn shutdown(&self) {
        let (user, dek_present) = {
            let st = self.state.lock();
            (st.session.as_ref().map(|s| s.user.clone()), st.dek.is_some())
        };
        if let Some(user) = &user {
            let settings = self.load_local_settings();
            if settings.backup_on_exit && dek_present && self.storage.db_is_open() {
                match self.storage.create_backup("encerramento", settings.backup_rotation) {
                    Ok(record) => {
                        let mut audit = self.make_audit(
                            Some(user),
                            AuditAction::Backup,
                            "backup",
                            Some(record.file_name.clone()),
                            format!("Backup automático no encerramento: {}", record.file_name),
                        );
                        audit.timestamp_utc = self.now();
                        self.append_audit_best_effort(&audit);
                        let mut s = settings.clone();
                        s.last_backup_at = Some(to_iso_utc(self.now()));
                        let _ = self.save_local_settings(&s);
                    }
                    Err(e) => tracing::warn!(code = "BACKUP_ON_EXIT_FAILED", error_code = %e.code),
                }
            }
            if self.storage.db_is_open() {
                let audit = self.make_audit(
                    Some(user),
                    AuditAction::Logout,
                    "session",
                    Some(user.id.to_string()),
                    "Sessão encerrada (fechamento do aplicativo)",
                );
                self.append_audit_best_effort(&audit);
            }
        }
        self.storage.close_database();
        let mut st = self.state.lock();
        st.dek = None;
        st.session = None;
        tracing::info!(code = "APP_SHUTDOWN_CLEAN");
    }
}

/// Normaliza e valida a aparência enviada pelo frontend. A paleta personalizada exige contraste
/// WCAG AA (≥ 4,5:1) das cores primária e de destaque sobre branco.
pub(crate) fn validate_appearance(input: AppearanceSettings) -> AppResult<AppearanceSettings> {
    use odontoclinic_shared::color::{ensure_contrast, normalize_hex_color};

    let theme = input.theme.trim().to_lowercase();
    if !APPEARANCE_THEMES.contains(&theme.as_str()) {
        return Err(AppError::validation("Tema inválido (use claro, escuro ou automático)"));
    }
    let palette = input.palette.trim().to_lowercase();
    if !APPEARANCE_PALETTES.contains(&palette.as_str()) {
        return Err(AppError::validation("Paleta de cores inválida"));
    }
    let font = input.font.trim().to_lowercase();
    if !APPEARANCE_FONTS.contains(&font.as_str()) {
        return Err(AppError::validation("Fonte inválida"));
    }
    let density = input.density.trim().to_lowercase();
    if !APPEARANCE_DENSITIES.contains(&density.as_str()) {
        return Err(AppError::validation("Densidade inválida"));
    }
    let radius = input.radius.trim().to_lowercase();
    if !APPEARANCE_RADII.contains(&radius.as_str()) {
        return Err(AppError::validation("Arredondamento inválido"));
    }
    let motion = input.motion.trim().to_lowercase();
    if !APPEARANCE_MOTIONS.contains(&motion.as_str()) {
        return Err(AppError::validation("Modo de movimento inválido"));
    }

    let custom_primary = normalize_hex_color(&input.custom_primary)?;
    let custom_accent = normalize_hex_color(&input.custom_accent)?;
    if palette == "personalizada" {
        ensure_contrast(&custom_primary, "#FFFFFF", 4.5, "Cor primária")?;
        ensure_contrast(&custom_accent, "#FFFFFF", 4.5, "Cor de destaque")?;
    }

    let mut widgets: Vec<DashboardWidgetPref> = Vec::with_capacity(DASHBOARD_WIDGET_IDS.len());
    for w in &input.dashboard_widgets {
        if DASHBOARD_WIDGET_IDS.contains(&w.id.as_str()) && !widgets.iter().any(|x| x.id == w.id) {
            widgets.push(DashboardWidgetPref { id: w.id.clone(), visible: w.visible });
        }
    }
    for id in DASHBOARD_WIDGET_IDS {
        if !widgets.iter().any(|x| x.id == id) {
            widgets.push(DashboardWidgetPref { id: id.to_string(), visible: true });
        }
    }

    Ok(AppearanceSettings {
        theme,
        palette,
        custom_primary,
        custom_accent,
        font,
        density,
        radius,
        motion,
        sidebar_collapsed: input.sidebar_collapsed,
        dashboard_widgets: widgets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_defaults_are_valid_and_complete() {
        let normalized = validate_appearance(AppearanceSettings::default()).unwrap();
        assert_eq!(normalized.dashboard_widgets.len(), DASHBOARD_WIDGET_IDS.len());
        assert!(normalized.dashboard_widgets.iter().all(|w| w.visible));
    }

    #[test]
    fn appearance_rejects_low_contrast_custom_palette() {
        let mut input = AppearanceSettings { palette: "personalizada".into(), custom_primary: "#FDE68A".into(), ..AppearanceSettings::default() };
        let err = validate_appearance(input.clone()).unwrap_err();
        assert_eq!(err.code, codes::VALIDATION);
        assert!(err.message.contains("contraste insuficiente"), "{}", err.message);
        input.custom_primary = "#1D4ED8".into();
        input.custom_accent = "#0F766E".into();
        let ok = validate_appearance(input).unwrap();
        assert_eq!(ok.custom_primary, "#1D4ED8");
    }

    #[test]
    fn appearance_sanitizes_widget_order_and_rejects_unknown() {
        let input = AppearanceSettings {
            theme: "DARK".into(),
            dashboard_widgets: vec![
                DashboardWidgetPref { id: "device_data".into(), visible: false },
                DashboardWidgetPref { id: "desconhecido".into(), visible: true },
                DashboardWidgetPref { id: "device_data".into(), visible: true },
                DashboardWidgetPref { id: "welcome".into(), visible: true },
            ],
            ..AppearanceSettings::default()
        };
        let out = validate_appearance(input).unwrap();
        assert_eq!(out.theme, "dark");
        assert_eq!(out.dashboard_widgets.len(), DASHBOARD_WIDGET_IDS.len());
        assert_eq!(out.dashboard_widgets[0].id, "device_data");
        assert!(!out.dashboard_widgets[0].visible);
        assert_eq!(out.dashboard_widgets[1].id, "welcome");
        assert!(out.dashboard_widgets.iter().filter(|w| w.id == "device_data").count() == 1);
        assert!(out.dashboard_widgets.iter().any(|w| w.id == "indicators"));
    }
}
