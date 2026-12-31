//! Testes de integração da Fase 1: criptografia real, portabilidade, lock, RBAC, auditoria,
//! backup/restauração e remoção segura — usando SQLCipher e sistema de arquivos reais.

use chrono::{DateTime, Duration, TimeZone, Utc};
use odontoclinic_application::ports::StoragePort;
use odontoclinic_application::security::crypto::{self, KdfParams};
use odontoclinic_application::security::vault::{self, VaultFile};
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_domain::role::Role;
use odontoclinic_infrastructure::db::open_encrypted;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::codes;
use parking_lot::Mutex;
use std::sync::Arc;
use uuid::Uuid;

const ADMIN_PW: &str = "SenhaInicial123";

struct FakeClock {
    now: Mutex<DateTime<Utc>>,
}

impl FakeClock {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            now: Mutex::new(Utc.with_ymd_and_hms(2026, 12, 30, 12, 0, 0).unwrap()),
        })
    }
    fn advance(&self, seconds: i64) {
        let mut n = self.now.lock();
        *n += Duration::seconds(seconds);
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock()
    }
}

struct Env {
    _tmp: tempfile::TempDir,
    paths: PortablePaths,
    storage: Arc<SqliteStorage>,
    clock: Arc<FakeClock>,
    core: AppCore,
}

fn new_env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Pendrive Ação — Clínica São João");
    let paths = PortablePaths::new(root);
    paths.ensure_dirs().unwrap();
    let storage = Arc::new(SqliteStorage::new(paths.clone()));
    let clock = FakeClock::new();
    let core = AppCore::new(storage.clone(), clock.clone(), KdfParams::TESTING);
    Env { _tmp: tmp, paths, storage, clock, core }
}

fn setup_input() -> SetupInput {
    SetupInput {
        clinic_name: "Clínica Sorriso São João".into(),
        admin_name: "Dra. Ana Administradora".into(),
        username: "admin".into(),
        password: ADMIN_PW.into(),
        load_demo_data: false,
    }
}

fn do_setup(env: &Env) -> SetupResult {
    env.core.setup(setup_input()).unwrap()
}

fn login(env: &Env, username: &str, password: &str) -> Result<SessionDto, odontoclinic_shared::error::AppError> {
    env.core.login(LoginInput { username: username.into(), password: password.into() })
}

fn login_admin(env: &Env) -> SessionDto {
    login(env, "admin", ADMIN_PW).unwrap()
}

/// Insere um usuário diretamente via banco/cofre (simula o CRUD de usuários da Fase 2).
fn add_user_via_db(env: &Env, username: &str, display_name: &str, password: &str, role: Role) -> Uuid {
    let vault_path = &env.paths.vault_file;
    let mut vf = VaultFile::parse(&std::fs::read_to_string(vault_path).unwrap()).unwrap();
    let admin_slot = vf.password_slot_by_username("admin").unwrap().clone();
    let dek = vault::unwrap_slot(&admin_slot, ADMIN_PW).unwrap();
    let now = env.clock.now_utc();
    let user_id = Uuid::new_v4();
    let slot = vault::create_password_slot(user_id, username, display_name, role, password, &dek, &KdfParams::TESTING, now).unwrap();
    vf.upsert_password_slot(slot);
    std::fs::write(vault_path, vf.to_json_pretty().unwrap()).unwrap();

    let conn = open_encrypted(&env.paths.db_file, &dek).unwrap();
    let hash = crypto::hash_password(password, &KdfParams::TESTING).unwrap();
    conn.execute(
        "INSERT INTO users (id, username, password_hash, display_name, role, dentist_id, active, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL, 1, ?6, ?6)",
        rusqlite::params![user_id.to_string(), username, hash, display_name, role.as_str(), odontoclinic_shared::time::to_iso_utc(now)],
    )
    .unwrap();
    user_id
}

fn sidecar_exists(env: &Env, suffix: &str) -> bool {
    std::path::PathBuf::from(format!("{}{}", env.paths.db_file.to_string_lossy(), suffix)).exists()
}

// ---------------------------------------------------------------------------

#[test]
fn setup_creates_encrypted_db_vault_and_bootstrap_status() {
    let env = new_env();
    let before = env.core.bootstrap_status().unwrap();
    assert!(!before.initialized);
    assert!(!before.db_exists && !before.vault_exists);
    assert!(before.users.is_empty());
    assert_eq!(before.settings.auto_lock_minutes, 5);

    let result = do_setup(&env);
    assert_eq!(result.clinic_name, "Clínica Sorriso São João");
    assert_eq!(result.username, "admin");
    assert_eq!(result.recovery_code.len(), 49, "código de recuperação deve ter 10 grupos de 4 hex");
    assert!(!result.demo_seed_enabled);

    assert!(env.paths.db_file.is_file());
    assert!(env.paths.vault_file.is_file());

    // Arquivo do banco NÃO tem cabeçalho de SQLite puro (está criptografado pelo SQLCipher).
    let header = std::fs::read(&env.paths.db_file).unwrap();
    assert!(!header.starts_with(b"SQLite format 3\0"), "banco não pode estar em texto claro");
    // Sem arquivos -wal/-shm (journal_mode=DELETE).
    assert!(!sidecar_exists(&env, "-wal"));
    assert!(!sidecar_exists(&env, "-shm"));

    let status = env.core.bootstrap_status().unwrap();
    assert!(status.initialized);
    assert_eq!(status.clinic_name.as_deref(), Some("Clínica Sorriso São João"));
    assert_eq!(status.users.len(), 1);
    assert_eq!(status.users[0].username, "admin");
    assert_eq!(status.users[0].role, "ADMINISTRADOR");

    // Vault não contém senha nem código de recuperação em texto claro.
    let vault_raw = std::fs::read_to_string(&env.paths.vault_file).unwrap();
    assert!(!vault_raw.contains(ADMIN_PW));
    assert!(!vault_raw.contains(&result.recovery_code));
    assert!(!vault_raw.contains(&result.recovery_code.replace('-', "")));

    // Segundo setup é rejeitado.
    let second = env.core.setup(setup_input()).unwrap_err();
    assert_eq!(second.code, codes::ALREADY_INITIALIZED);

    // Enquanto bloqueado, o banco está fechado e não há cipher_version.
    assert!(!env.storage.db_is_open());
    assert!(env.core.app_info().cipher_version.is_none());
}

#[test]
fn setup_validates_inputs_and_does_not_leave_partial_files() {
    let env = new_env();

    let mut bad = setup_input();
    bad.password = "123".into();
    assert_eq!(env.core.setup(bad).unwrap_err().code, codes::VALIDATION);

    let mut bad = setup_input();
    bad.username = "a".into();
    assert_eq!(env.core.setup(bad).unwrap_err().code, codes::VALIDATION);

    let mut bad = setup_input();
    bad.clinic_name = "   ".into();
    assert_eq!(env.core.setup(bad).unwrap_err().code, codes::VALIDATION);

    let mut bad = setup_input();
    bad.admin_name = "".into();
    assert_eq!(env.core.setup(bad).unwrap_err().code, codes::VALIDATION);

    let status = env.core.bootstrap_status().unwrap();
    assert!(!status.initialized);
    assert!(!env.paths.db_file.exists());
    assert!(!env.paths.vault_file.exists());

    // Setup válido funciona depois das tentativas inválidas.
    do_setup(&env);
    assert!(env.core.bootstrap_status().unwrap().initialized);
}

#[test]
fn setup_rolls_back_database_if_vault_cannot_be_written() {
    let env = new_env();
    // Cria um diretório no lugar do vault.json para forçar falha na gravação do cofre.
    std::fs::create_dir(&env.paths.vault_file).unwrap();
    let err = env.core.setup(setup_input()).unwrap_err();
    assert_eq!(err.code, codes::IO);
    assert!(!env.paths.db_file.exists(), "banco não pode ficar órfão se o cofre falhar");
    assert!(!sidecar_exists(&env, "-journal"));
}

#[test]
fn login_failures_are_audited_and_successful_login_opens_session() {
    let env = new_env();
    do_setup(&env);

    let wrong = login(&env, "admin", "SenhaErrada999").unwrap_err();
    assert_eq!(wrong.code, codes::INVALID_CREDENTIALS);
    let unknown = login(&env, "ninguem", "Qualquer123").unwrap_err();
    assert_eq!(unknown.code, codes::INVALID_CREDENTIALS);
    assert!(!env.storage.db_is_open());

    let session = login_admin(&env);
    assert!(session.authenticated);
    assert_eq!(session.clinic_name.as_deref(), Some("Clínica Sorriso São João"));
    assert_eq!(session.timeout_minutes, 5);
    let user = session.user.unwrap();
    assert_eq!(user.role, "ADMINISTRADOR");
    assert!(user.permissions.contains(&"audit.view".to_string()));
    assert!(user.permissions.contains(&"settings.backup_manage".to_string()));
    assert_eq!(user.permissions.len(), odontoclinic_domain::role::Permission::all().len());

    let info = env.core.app_info();
    assert!(info.cipher_version.is_some(), "SQLCipher deve estar ativo");
    assert!(env.storage.db_is_open());
    assert!(!sidecar_exists(&env, "-wal"));
    assert!(!sidecar_exists(&env, "-shm"));

    let audit = env.core.list_audit(50).unwrap();
    let actions: Vec<&str> = audit.events.iter().map(|e| e.action.as_str()).collect();
    assert!(actions.contains(&"LOGIN"));
    assert!(actions.contains(&"SETUP"));
    assert_eq!(actions.iter().filter(|a| **a == "LOGIN_FAIL").count(), 2, "duas falhas devem ter sido persistidas após abrir o banco");
    assert!(audit.events[0].timestamp_br.contains('/'));

    // Bloqueio manual: sessão some, banco fecha, auditoria registra LOCK.
    let locked = env.core.lock().unwrap();
    assert!(!locked.authenticated);
    assert!(locked.user.is_none());
    assert!(!env.storage.db_is_open());
    login_admin(&env);
    let audit = env.core.list_audit(50).unwrap();
    assert!(audit.events.iter().any(|e| e.action == "LOCK"));
}

#[test]
fn audit_log_is_append_only_at_database_level() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);

    let vault_raw = std::fs::read_to_string(&env.paths.vault_file).unwrap();
    let vf = VaultFile::parse(&vault_raw).unwrap();
    let dek = vault::unwrap_slot(vf.password_slot_by_username("admin").unwrap(), ADMIN_PW).unwrap();

    // Abre uma segunda conexão direta e tenta adulterar/apagar a auditoria.
    let other = open_encrypted(&env.paths.db_file, &dek).unwrap();
    let upd = other.execute("UPDATE audit_logs SET summary = 'adulterado'", []).unwrap_err();
    assert!(upd.to_string().contains("append-only"), "UPDATE deve ser bloqueado por trigger: {upd}");
    let del = other.execute("DELETE FROM audit_logs", []).unwrap_err();
    assert!(del.to_string().contains("append-only"), "DELETE deve ser bloqueado por trigger: {del}");
    let count: i64 = other.query_row("SELECT count(*) FROM audit_logs", [], |r| r.get(0)).unwrap();
    assert!(count >= 2);
}

#[test]
fn recovery_code_rotates_and_replaces_password() {
    let env = new_env();
    let setup = do_setup(&env);

    let bad = env
        .core
        .recover_access(RecoverAccessInput { recovery_code: "0000-0000-0000-0000-0000-0000-0000-0000-0000-0000".into(), new_password: "NovaSenha456".into() })
        .unwrap_err();
    assert_eq!(bad.code, codes::INVALID_CREDENTIALS);

    let weak = env
        .core
        .recover_access(RecoverAccessInput { recovery_code: setup.recovery_code.clone(), new_password: "curta".into() })
        .unwrap_err();
    assert_eq!(weak.code, codes::VALIDATION);

    let recovered = env
        .core
        .recover_access(RecoverAccessInput { recovery_code: setup.recovery_code.clone(), new_password: "NovaSenha456".into() })
        .unwrap();
    assert_eq!(recovered.username, "admin");
    assert_ne!(recovered.new_recovery_code, setup.recovery_code);
    assert_eq!(recovered.new_recovery_code.len(), 49);
    assert!(!env.storage.db_is_open(), "após recuperar, o usuário deve fazer login");

    // Senha antiga não entra mais; a nova entra.
    assert_eq!(login(&env, "admin", ADMIN_PW).unwrap_err().code, codes::INVALID_CREDENTIALS);
    assert!(login(&env, "admin", "NovaSenha456").is_ok());
    env.core.lock().unwrap();

    // Código antigo não funciona mais; o novo funciona (aceitando sem hífens e minúsculo).
    let old_code = env
        .core
        .recover_access(RecoverAccessInput { recovery_code: setup.recovery_code.clone(), new_password: "OutraSenha789".into() })
        .unwrap_err();
    assert_eq!(old_code.code, codes::INVALID_CREDENTIALS);
    let typed_without_dashes = recovered.new_recovery_code.replace('-', " ").to_lowercase();
    let second = env
        .core
        .recover_access(RecoverAccessInput { recovery_code: typed_without_dashes, new_password: "OutraSenha789".into() })
        .unwrap();
    assert_eq!(second.username, "admin");
    assert!(login(&env, "admin", "OutraSenha789").is_ok());
    let audit = env.core.list_audit(100).unwrap();
    assert_eq!(audit.events.iter().filter(|e| e.action == "RECOVER_ACCESS").count(), 2);

    // Código de recuperação não aparece na auditoria.
    let all = serde_json::to_string(&audit.events).unwrap();
    assert!(!all.contains(&recovered.new_recovery_code));
    assert!(!all.contains(&setup.recovery_code));
}

#[test]
fn change_password_rewraps_dek_and_keeps_data_readable() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);

    let wrong = env
        .core
        .change_password(ChangePasswordInput { current_password: "Errada123".into(), new_password: "SenhaNova456".into() })
        .unwrap_err();
    assert_eq!(wrong.code, codes::INVALID_CREDENTIALS);

    let weak = env
        .core
        .change_password(ChangePasswordInput { current_password: ADMIN_PW.into(), new_password: "123".into() })
        .unwrap_err();
    assert_eq!(weak.code, codes::VALIDATION);

    env.core
        .change_password(ChangePasswordInput { current_password: ADMIN_PW.into(), new_password: "SenhaNova456".into() })
        .unwrap();

    // Sessão continua ativa e o banco continua aberto.
    assert!(env.storage.db_is_open());
    assert!(env.core.current_session().unwrap().authenticated);

    env.core.lock().unwrap();
    assert_eq!(login(&env, "admin", ADMIN_PW).unwrap_err().code, codes::INVALID_CREDENTIALS);
    assert!(login(&env, "admin", "SenhaNova456").is_ok());

    let audit = env.core.list_audit(100).unwrap();
    assert!(audit.events.iter().any(|e| e.action == "CHANGE_PASSWORD"));
    let raw = serde_json::to_string(&audit.events).unwrap();
    assert!(!raw.contains("SenhaNova456"));
    assert!(!raw.contains(ADMIN_PW));
}

#[test]
fn auto_lock_triggers_after_inactivity_and_touch_extends_it() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);

    let updated = env
        .core
        .update_local_settings(UpdateLocalSettingsInput { auto_lock_minutes: Some(1), backup_on_exit: None, backup_rotation: None })
        .unwrap();
    assert_eq!(updated.auto_lock_minutes, 1);
    assert!(env.paths.settings_file.is_file(), "settings.json deve ser persistido");

    env.clock.advance(30);
    assert!(env.core.heartbeat().unwrap().authenticated);
    assert!(env.core.touch_activity().unwrap().authenticated);
    env.clock.advance(30); // 30s desde o último toque: ainda não expirou
    assert!(env.core.heartbeat().unwrap().authenticated);

    env.clock.advance(31); // 61s de inatividade
    let hb = env.core.heartbeat().unwrap();
    assert!(!hb.authenticated, "deve bloquear por inatividade");
    assert!(!env.storage.db_is_open(), "banco deve fechar ao bloquear");
    assert!(!env.core.touch_activity().unwrap().authenticated);

    // Login funciona e a auditoria registra o bloqueio automático.
    login_admin(&env);
    let audit = env.core.list_audit(100).unwrap();
    assert!(audit.events.iter().any(|e| e.action == "LOCK" && e.summary.contains("inatividade")));

    // Atividade em comando protegido também respeita o timeout.
    env.clock.advance(61);
    let expired = env.core.list_audit(10).unwrap_err();
    assert_eq!(expired.code, codes::SESSION_REQUIRED);
    assert!(!env.storage.db_is_open());
}

#[test]
fn admin_only_operations_are_blocked_for_reception() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);
    add_user_via_db(&env, "recepcao", "Renata Recepção", "Recepcao123", Role::Recepcao);
    env.core.lock().unwrap();

    let session = login(&env, "recepcao", "Recepcao123").unwrap();
    let user = session.user.unwrap();
    assert_eq!(user.role, "RECEPCAO");
    for forbidden_perm in ["audit.view", "settings.backup_manage", "settings.users_manage", "price_tables.manage", "commissions.manage", "anamnesis.view", "odontogram.manage"] {
        assert!(!user.permissions.contains(&forbidden_perm.to_string()), "recepção não deve ter {forbidden_perm}");
    }
    assert!(user.permissions.contains(&"agenda.manage".to_string()));
    assert!(user.permissions.contains(&"financial.manage_payments".to_string()));

    assert_eq!(env.core.list_audit(10).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(env.core.backup_now().unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(env.core.list_backups().unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        env.core
            .update_local_settings(UpdateLocalSettingsInput { auto_lock_minutes: Some(1), backup_on_exit: None, backup_rotation: None })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    assert_eq!(
        env.core.restore_backup(RestoreBackupInput { file_name: "backup-x.ocbackup".into() }).unwrap_err().code,
        codes::FORBIDDEN
    );
    assert_eq!(
        env.core.prepare_safe_removal(SafeRemovalInput { run_backup: true }).unwrap_err().code,
        codes::FORBIDDEN
    );
    // A sessão continua ativa após tentativas proibidas.
    assert!(env.core.current_session().unwrap().authenticated);

    env.core.lock().unwrap();
    let status = env.core.bootstrap_status().unwrap();
    assert_eq!(status.users.len(), 2, "tela de bloqueio lista os dois usuários do cofre");
    login_admin(&env);
}

#[test]
fn backup_restore_keeps_credentials_and_rejects_tampering() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);

    let backup1 = env.core.backup_now().unwrap();
    assert!(backup1.file_name.ends_with(".ocbackup"));
    assert!(env.paths.backups_dir.join(&backup1.file_name).is_file());
    assert_eq!(backup1.clinic_name.as_deref(), Some("Clínica Sorriso São João"));
    assert_eq!(backup1.db_sha256.len(), 64);

    // Backup não contém o banco em texto claro.
    let raw = std::fs::read(env.paths.backups_dir.join(&backup1.file_name)).unwrap();
    assert!(raw.starts_with(b"OCBKP2\0\0"));
    assert!(!raw.windows(16).any(|w| w == b"SQLite format 3\0"));

    // Troca a senha (altera hash no banco e slot no cofre) e cria outro backup.
    env.core
        .change_password(ChangePasswordInput { current_password: ADMIN_PW.into(), new_password: "SenhaNova456".into() })
        .unwrap();
    let backup2 = env.core.backup_now().unwrap();
    assert_ne!(backup1.file_name, backup2.file_name);
    let list = env.core.list_backups().unwrap();
    assert_eq!(list.backups.len(), 2);
    assert!(list.backups[0].created_at >= list.backups[1].created_at);
    assert!(list.backup_dir.contains("backups"));

    // Restaura o backup 1 (anterior à troca de senha): credenciais atuais continuam válidas.
    let report = env.core.restore_backup(RestoreBackupInput { file_name: backup1.file_name.clone() }).unwrap();
    assert!(report.integrity_ok);
    let pre = report.pre_restore_backup.clone().expect("deve criar backup pré-restauração");
    assert!(env.paths.backups_dir.join(&pre).is_file());
    assert!(env.storage.db_is_open());
    assert!(env.core.current_session().unwrap().authenticated);

    env.core.lock().unwrap();
    assert_eq!(login(&env, "admin", ADMIN_PW).unwrap_err().code, codes::INVALID_CREDENTIALS);
    let session = login(&env, "admin", "SenhaNova456").unwrap();
    assert!(session.authenticated);

    // Auditoria pós-restauração contém RESTORE (e o backup pré-restauração é listado).
    let audit = env.core.list_audit(100).unwrap();
    assert!(audit.events.iter().any(|e| e.action == "RESTORE"));
    let list = env.core.list_backups().unwrap();
    assert!(list.backups.iter().any(|b| b.file_name == pre && b.reason == "pre-restauracao"));

    // Backups adulterados ou nomes maliciosos são rejeitados sem afetar o banco aberto.
    let tampered_path = env.paths.backups_dir.join(&backup2.file_name);
    let mut bytes = std::fs::read(&tampered_path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xFF;
    std::fs::write(&tampered_path, &bytes).unwrap();
    let err = env.core.restore_backup(RestoreBackupInput { file_name: backup2.file_name.clone() }).unwrap_err();
    assert_eq!(err.code, codes::BACKUP_INVALID);
    assert!(env.storage.db_is_open(), "banco atual deve permanecer aberto após backup inválido");
    assert!(env.core.current_session().unwrap().authenticated);

    assert_eq!(
        env.core.restore_backup(RestoreBackupInput { file_name: "../vault.json".into() }).unwrap_err().code,
        codes::BACKUP_INVALID
    );
    assert_eq!(
        env.core.restore_backup(RestoreBackupInput { file_name: "inexistente.ocbackup".into() }).unwrap_err().code,
        codes::NOT_FOUND
    );

    // Nenhum arquivo -wal/-shm após backup/restauração.
    assert!(!sidecar_exists(&env, "-wal"));
    assert!(!sidecar_exists(&env, "-shm"));
}

#[test]
fn backup_rotation_keeps_only_configured_number_of_files() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);
    env.core
        .update_local_settings(UpdateLocalSettingsInput { auto_lock_minutes: None, backup_on_exit: None, backup_rotation: Some(2) })
        .unwrap();
    env.core.backup_now().unwrap();
    env.clock.advance(2);
    env.core.backup_now().unwrap();
    env.clock.advance(2);
    let last = env.core.backup_now().unwrap();
    let list = env.core.list_backups().unwrap();
    assert_eq!(list.backups.len(), 2);
    assert!(list.backups.iter().any(|b| b.file_name == last.file_name));
}

#[test]
fn safe_removal_and_shutdown_close_db_and_backup() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);

    env.core
        .update_local_settings(UpdateLocalSettingsInput { auto_lock_minutes: None, backup_on_exit: Some(true), backup_rotation: Some(5) })
        .unwrap();
    let report = env.core.prepare_safe_removal(SafeRemovalInput { run_backup: true }).unwrap();
    assert!(report.integrity_ok);
    assert!(report.db_closed);
    assert!(report.backup_created.is_some());
    assert!(env.paths.backups_dir.join(report.backup_created.unwrap()).is_file());
    assert!(!env.storage.db_is_open());
    assert!(!env.core.heartbeat().unwrap().authenticated);
    assert!(!sidecar_exists(&env, "-journal"));

    // Novo login e encerramento seguro: gera backup automático e auditoria de logout.
    login_admin(&env);
    let count_before = env.core.list_backups().unwrap().backups.len();
    env.core.shutdown();
    assert!(!env.storage.db_is_open());
    let backup_count = std::fs::read_dir(&env.paths.backups_dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".ocbackup"))
        .count();
    assert_eq!(backup_count, count_before + 1);

    login_admin(&env);
    let audit = env.core.list_audit(200).unwrap();
    assert!(audit.events.iter().any(|e| e.action == "LOGOUT"));
    assert!(audit.events.iter().any(|e| e.action == "SAFE_REMOVE"));
    assert!(audit.events.iter().filter(|e| e.action == "BACKUP").count() >= 2);
}

#[test]
fn corrupt_vault_is_reported_and_blocks_login() {
    let env = new_env();
    do_setup(&env);
    std::fs::write(&env.paths.vault_file, "{ isto não é um cofre }").unwrap();
    assert_eq!(env.core.bootstrap_status().unwrap_err().code, codes::VAULT_CORRUPT);
    assert_eq!(login(&env, "admin", ADMIN_PW).unwrap_err().code, codes::VAULT_CORRUPT);
    assert!(!env.storage.db_is_open());
}

#[test]
fn database_from_other_install_does_not_open_with_current_vault() {
    let env = new_env();
    do_setup(&env);
    let vf = VaultFile::parse(&std::fs::read_to_string(&env.paths.vault_file).unwrap()).unwrap();
    let original_dek = vault::unwrap_slot(vf.password_slot_by_username("admin").unwrap(), ADMIN_PW).unwrap();

    // Simula um banco criado por outra instalação (outra DEK) colocado nesta pasta data/.
    let other_key = crypto::generate_dek().unwrap();
    let other_path = env.paths.data_dir.join("outro.db");
    {
        let c = open_encrypted(&other_path, &other_key).unwrap();
        c.execute_batch("CREATE TABLE marker (id INTEGER PRIMARY KEY, v TEXT); INSERT INTO marker (v) VALUES ('outra instalacao');")
            .unwrap();
    }
    assert!(std::fs::metadata(&other_path).unwrap().len() > 0);
    std::fs::copy(&other_path, &env.paths.db_file).unwrap();

    assert!(open_encrypted(&env.paths.db_file, &original_dek).is_err());
    let err = login(&env, "admin", ADMIN_PW).unwrap_err();
    assert_eq!(err.code, codes::DB);
    assert!(!env.storage.db_is_open(), "banco não pode ficar aberto após falha de chave");
}

#[test]
fn settings_updates_are_validated_and_persisted() {
    let env = new_env();
    do_setup(&env);
    login_admin(&env);
    let err = env
        .core
        .update_local_settings(UpdateLocalSettingsInput { auto_lock_minutes: Some(0), backup_on_exit: None, backup_rotation: None })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = env
        .core
        .update_local_settings(UpdateLocalSettingsInput { auto_lock_minutes: None, backup_on_exit: None, backup_rotation: Some(500) })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let dto = env
        .core
        .update_local_settings(UpdateLocalSettingsInput { auto_lock_minutes: Some(15), backup_on_exit: Some(true), backup_rotation: Some(7) })
        .unwrap();
    assert_eq!(dto.auto_lock_minutes, 15);
    assert!(dto.backup_on_exit);
    assert_eq!(dto.backup_rotation, 7);
    let raw = std::fs::read_to_string(&env.paths.settings_file).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed["auto_lock_minutes"], 15);
    assert_eq!(parsed["backup_on_exit"], true);
    // settings.json é preferência local não sensível: não contém segredos.
    assert!(!raw.contains(ADMIN_PW));
    let status = env.core.bootstrap_status().unwrap();
    assert_eq!(status.settings.auto_lock_minutes, 15);
}
