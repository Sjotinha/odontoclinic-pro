//! Implementação SQLCipher + sistema de arquivos da porta `StoragePort`.

use chrono::{DateTime, Utc};
use crate::backup::{
    build_container_v2, parse_container_with_assets, read_manifest_from_file,
    sha256_hex as sha256_file_bytes, BackupAsset, BackupAssetEntry, BackupManifest, BACKUP_EXTENSION,
    BACKUP_FORMAT_V2,
};
use crate::db::{
    full_check, map_db_err, open_encrypted, quick_check, run_migrations, cipher_version as db_cipher_version,
};
use crate::paths::PortablePaths;
use odontoclinic_application::ports::{
    AnamnesisRecord, AppointmentDetailRow, AppointmentHistoryRecord, AppointmentRecord, AuditRecord, BackupRecord,
    BootstrapData, BrandingAssetRecord, BudgetApprovalTx, BudgetEventRecord, BudgetItemRecord, BudgetItemRow, BudgetPlanRecord,
    BudgetRecord, CashMovementRecord, CashSessionRecord, ChairRecord, ClinicCfoRecord, ClinicRecord, ClinicalDiagnosisRecord,
    DocumentArtOverrideRecord, DocumentArtProfileRecord,
    CfoAnnexRecord, CommissionPayoutRecord, DashboardCounts,
    DentistCommissionRecord, DentistRecord, DocumentTemplateRecord, EvolutionRecord, ExpenseRecord,
    FinanceDashboardCounts, InventoryItemRecord, InventoryMovementRecord, InventoryMovementRow, IssuedDocumentRecord,
    IssuedDocumentSummaryRecord, MedicationRecord, OdontogramDescriptiveRecord, OdontogramEntryRecord, OdontogramFreezeRecord,
    OdontogramLinkRow, PatientAlertRecord, PatientCfoExtraRecord, PatientRecord, PhysicalExamRecord,
    PatientRow, PaymentAllocationRecord, PaymentAllocationRow, PaymentMethodRecord, PaymentRecord, PaymentRow,
    PaymentTx, PriceTableItemRecord, PriceTableRecord, ProcedureRecord, ReceivableRecord, RestoreReport,
    ScheduleBlockRecord, StoragePort, UserRecord, WhatsappTemplateRecord,
};
use odontoclinic_domain::audit::AuditEvent;
use odontoclinic_domain::role::Role;
use odontoclinic_shared::dto::APP_VERSION;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{now_utc, parse_iso_utc, to_iso_utc};
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

type Dek = zeroize::Zeroizing<[u8; 32]>;

pub struct SqliteStorage {
    paths: PortablePaths,
    conn: Mutex<Option<Connection>>,
    dek: Mutex<Option<Dek>>,
}

impl SqliteStorage {
    pub fn new(paths: PortablePaths) -> Self {
        Self { paths, conn: Mutex::new(None), dek: Mutex::new(None) }
    }

    pub fn paths(&self) -> &PortablePaths {
        &self.paths
    }

    pub(crate) fn with_conn<T>(&self, f: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self.conn.lock();
        let conn = guard.as_mut().ok_or_else(|| AppError::session_required("Banco de dados fechado. Faça login novamente."))?;
        f(conn)
    }

    fn sidecar(path: &Path, suffix: &str) -> PathBuf {
        PathBuf::from(format!("{}{}", path.to_string_lossy(), suffix))
    }

    fn remove_db_and_sidecars(&self) {
        for p in [
            self.paths.db_file.clone(),
            Self::sidecar(&self.paths.db_file, "-journal"),
            Self::sidecar(&self.paths.db_file, "-wal"),
            Self::sidecar(&self.paths.db_file, "-shm"),
        ] {
            if p.exists() {
                let _ = fs::remove_file(&p);
            }
        }
    }

    fn cleanup_temp_backup_files(&self, stem: &str) {
        let dir = &self.paths.backups_dir;
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(&format!(".tmp-{stem}")) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::io("Caminho de arquivo inválido"))?;
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .ok_or_else(|| AppError::io("Nome de arquivo inválido"))?
        .to_string_lossy()
        .to_string();
    let tmp = parent.join(format!(".{file_name}.tmp-{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    {
        let mut f = File::create(&tmp).map_err(|e| AppError::io(format!("Falha ao criar arquivo temporário: {e}")))?;
        f.write_all(bytes).map_err(|e| AppError::io(format!("Falha ao gravar arquivo: {e}")))?;
        f.sync_all().map_err(|e| AppError::io(format!("Falha ao sincronizar arquivo: {e}")))?;
    }
    if let Err(first) = fs::rename(&tmp, path) {
        // No Windows o rename pode falhar se o destino existir em alguns cenários; tentamos substituir.
        if path.exists() {
            fs::remove_file(path).map_err(|e| AppError::io(format!("Falha ao substituir arquivo ({first}; {e})")))?;
            fs::rename(&tmp, path).map_err(|e| AppError::io(format!("Falha ao renomear arquivo: {e}")))?;
        } else {
            let _ = fs::remove_file(&tmp);
            return Err(AppError::io(format!("Falha ao renomear arquivo: {first}")));
        }
    }
    Ok(())
}

fn read_optional(path: &Path) -> AppResult<Option<String>> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AppError::io(format!("Falha ao ler '{}': {e}", path.file_name().unwrap_or_default().to_string_lossy()))),
    }
}

fn fold_ascii(ch: char) -> char {
    match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        other => other,
    }
}

fn clean_reason(reason: &str) -> String {
    let mut out = String::new();
    for ch in reason.trim().to_lowercase().chars().map(fold_ascii) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 24 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() { "backup".to_string() } else { trimmed }
}

fn validate_backup_file_name(name: &str) -> AppResult<()> {
    if name.is_empty()
        || name.len() > 200
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        || !name.ends_with(&format!(".{BACKUP_EXTENSION}"))
    {
        return Err(AppError::backup_invalid("Nome de arquivo de backup inválido"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Linhas de usuário / auditoria
// ---------------------------------------------------------------------------

type RawUser = (String, String, String, String, String, Option<String>, i64, String, String);

fn user_select_sql() -> &'static str {
    "SELECT id, username, password_hash, display_name, role, dentist_id, active, created_at, updated_at FROM users"
}

fn map_raw_user(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawUser> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
    ))
}

fn raw_to_user(raw: RawUser) -> AppResult<UserRecord> {
    let (id, username, password_hash, display_name, role, dentist_id, active, created_at, updated_at) = raw;
    Ok(UserRecord {
        id: Uuid::parse_str(&id).map_err(|_| AppError::db("UUID de usuário inválido no banco"))?,
        username,
        password_hash,
        display_name,
        role: Role::parse(&role)?,
        dentist_id: match dentist_id {
            Some(d) => Some(Uuid::parse_str(&d).map_err(|_| AppError::db("UUID de dentista inválido no banco"))?),
            None => None,
        },
        active: active != 0,
        created_at: parse_iso_utc(&created_at)?,
        updated_at: parse_iso_utc(&updated_at)?,
    })
}

fn insert_audit_tx(tx: &Transaction<'_>, event: &AuditEvent) -> AppResult<()> {
    tx.execute(
        "INSERT INTO audit_logs (id, timestamp_utc, user_id, user_role, action, entity, entity_id, summary, before_json, after_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            event.id.to_string(),
            to_iso_utc(event.timestamp_utc),
            event.user_id.map(|u| u.to_string()),
            event.user_role,
            event.action.as_str(),
            event.entity,
            event.entity_id,
            event.summary,
            event.before_json,
            event.after_json,
        ],
    )
    .map_err(map_db_err)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// StoragePort
// ---------------------------------------------------------------------------

impl StoragePort for SqliteStorage {
    fn portable_root(&self) -> String {
        self.paths.root_display()
    }
    fn data_dir(&self) -> String {
        self.paths.display(&self.paths.data_dir)
    }
    fn logs_dir(&self) -> String {
        self.paths.display(&self.paths.logs_dir)
    }
    fn backup_dir(&self) -> String {
        self.paths.display(&self.paths.backups_dir)
    }
    fn db_path(&self) -> String {
        self.paths.display(&self.paths.db_file)
    }
    fn lock_file_path(&self) -> String {
        self.paths.display(&self.paths.lock_file)
    }

    fn read_vault(&self) -> AppResult<Option<String>> {
        read_optional(&self.paths.vault_file)
    }

    fn write_vault(&self, contents: &str) -> AppResult<()> {
        atomic_write(&self.paths.vault_file, contents.as_bytes())
    }

    fn read_settings(&self) -> AppResult<Option<String>> {
        read_optional(&self.paths.settings_file)
    }

    fn write_settings(&self, contents: &str) -> AppResult<()> {
        atomic_write(&self.paths.settings_file, contents.as_bytes())
    }

    fn db_file_exists(&self) -> bool {
        self.paths.db_file.is_file()
    }

    fn db_is_open(&self) -> bool {
        self.conn.lock().is_some()
    }

    fn create_database(&self, dek: &[u8; 32], bootstrap: &BootstrapData) -> AppResult<()> {
        self.paths.ensure_dirs()?;
        if self.paths.db_file.exists() {
            return Err(AppError::already_initialized("Já existe um banco de dados nesta pasta"));
        }
        let path = self.paths.db_file.clone();
        let now_iso = to_iso_utc(bootstrap.setup_audit.timestamp_utc);
        let result = (|| -> AppResult<()> {
            let mut conn = open_encrypted(&path, dek)?;
            run_migrations(&mut conn)?;
            {
                let tx = conn.transaction().map_err(map_db_err)?;
                tx.execute(
                    "INSERT INTO clinic_settings (id, razao_social, nome_fantasia, demo_seed_enabled, created_at, updated_at)
                     VALUES (1, ?1, ?2, ?3, ?4, ?4)",
                    params![bootstrap.clinic_name, bootstrap.clinic_name, if bootstrap.demo_seed_enabled { 1 } else { 0 }, now_iso],
                )
                .map_err(map_db_err)?;
                let admin = &bootstrap.admin;
                tx.execute(
                    "INSERT INTO users (id, username, password_hash, display_name, role, dentist_id, active, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        admin.id.to_string(),
                        admin.username,
                        admin.password_hash,
                        admin.display_name,
                        admin.role.as_str(),
                        admin.dentist_id.map(|d| d.to_string()),
                        if admin.active { 1 } else { 0 },
                        to_iso_utc(admin.created_at),
                        to_iso_utc(admin.updated_at),
                    ],
                )
                .map_err(map_db_err)?;
                insert_audit_tx(&tx, &bootstrap.setup_audit)?;
                tx.commit().map_err(map_db_err)?;
            }
            quick_check(&conn)?;
            Ok(())
        })();
        if result.is_err() {
            // Garante que nenhum arquivo parcial fique para trás (o conn já foi descartado no escopo).
            self.remove_db_and_sidecars();
        }
        result
    }

    fn remove_database_files(&self) -> AppResult<()> {
        self.remove_db_and_sidecars();
        Ok(())
    }

    fn open_database(&self, dek: &[u8; 32]) -> AppResult<()> {
        self.close_database();
        if !self.paths.db_file.is_file() {
            return Err(AppError::db("Banco de dados não encontrado na pasta data/"));
        }
        let mut conn = open_encrypted(&self.paths.db_file, dek)?;
        quick_check(&conn)?;
        // Bancos criados por versões anteriores recebem as migrações pendentes ao serem abertos.
        run_migrations(&mut conn)?;
        *self.dek.lock() = Some(zeroize::Zeroizing::new(*dek));
        *self.conn.lock() = Some(conn);
        Ok(())
    }

    fn close_database(&self) {
        let conn = self.conn.lock().take();
        drop(conn);
        let dek = self.dek.lock().take();
        drop(dek);
    }

    fn full_integrity_check(&self) -> AppResult<()> {
        self.with_conn(|conn| full_check(conn))
    }

    fn cipher_version(&self) -> AppResult<Option<String>> {
        self.with_conn(|conn| db_cipher_version(conn))
    }

    fn clinic_name(&self) -> AppResult<Option<String>> {
        self.with_conn(|conn| {
            conn.query_row("SELECT nome_fantasia FROM clinic_settings WHERE id = 1", [], |r| r.get::<_, String>(0))
                .optional()
                .map_err(map_db_err)
        })
    }

    fn find_user_by_username(&self, username: &str) -> AppResult<Option<UserRecord>> {
        let raw = self.with_conn(|conn| {
            conn.query_row(
                &format!("{} WHERE username = ?1 COLLATE NOCASE", user_select_sql()),
                params![username.trim()],
                map_raw_user,
            )
            .optional()
            .map_err(map_db_err)
        })?;
        raw.map(raw_to_user).transpose()
    }

    fn find_user_by_id(&self, id: Uuid) -> AppResult<Option<UserRecord>> {
        let raw = self.with_conn(|conn| {
            conn.query_row(
                &format!("{} WHERE id = ?1", user_select_sql()),
                params![id.to_string()],
                map_raw_user,
            )
            .optional()
            .map_err(map_db_err)
        })?;
        raw.map(raw_to_user).transpose()
    }

    fn update_password_hash(&self, user_id: Uuid, password_hash: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE users SET password_hash = ?1, updated_at = ?2 WHERE id = ?3",
                    params![password_hash, to_iso_utc(now_utc()), user_id.to_string()],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Usuário não encontrado"));
            }
            Ok(())
        })
    }

    fn update_username(&self, user_id: Uuid, username: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE users SET username = ?1, updated_at = ?2 WHERE id = ?3",
                    params![username, to_iso_utc(now_utc()), user_id.to_string()],
                )
                .map_err(|e| match &e {
                    rusqlite::Error::SqliteFailure(err, _) if err.code == rusqlite::ErrorCode::ConstraintViolation => {
                        AppError::conflict("Nome de usuário já está em uso")
                    }
                    _ => map_db_err(e),
                })?;
            if changed != 1 {
                return Err(AppError::not_found("Usuário não encontrado"));
            }
            Ok(())
        })
    }

    fn append_audit(&self, event: &AuditEvent) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO audit_logs (id, timestamp_utc, user_id, user_role, action, entity, entity_id, summary, before_json, after_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    event.id.to_string(),
                    to_iso_utc(event.timestamp_utc),
                    event.user_id.map(|u| u.to_string()),
                    event.user_role,
                    event.action.as_str(),
                    event.entity,
                    event.entity_id,
                    event.summary,
                    event.before_json,
                    event.after_json,
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    fn list_audit(&self, limit: u32) -> AppResult<Vec<AuditRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, timestamp_utc, user_id, user_role, action, entity, entity_id, summary, before_json, after_json
                     FROM audit_logs ORDER BY timestamp_utc DESC, rowid DESC LIMIT ?1",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![limit as i64], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, String>(7)?,
                        row.get::<_, Option<String>>(8)?,
                        row.get::<_, Option<String>>(9)?,
                    ))
                })
                .map_err(map_db_err)?;
            let mut out = Vec::new();
            for row in rows {
                let (id, ts, user_id, user_role, action, entity, entity_id, summary, before_json, after_json) =
                    row.map_err(map_db_err)?;
                out.push(AuditRecord {
                    id: Uuid::parse_str(&id).map_err(|_| AppError::db("UUID de auditoria inválido"))?,
                    timestamp_utc: parse_iso_utc(&ts)?,
                    user_id: match user_id {
                        Some(u) => Some(Uuid::parse_str(&u).map_err(|_| AppError::db("UUID de usuário inválido na auditoria"))?),
                        None => None,
                    },
                    user_role,
                    action,
                    entity,
                    entity_id,
                    summary,
                    before_json,
                    after_json,
                });
            }
            Ok(out)
        })
    }

    fn create_backup(&self, reason: &str, retain: u32) -> AppResult<BackupRecord> {
        self.paths.ensure_dirs()?;
        let now = now_utc();
        let stamp = now.format("%Y%m%d-%H%M%S").to_string();
        let reason_clean = clean_reason(reason);

        // Nome único (se dois backups couberem no mesmo segundo).
        let mut file_name = format!("backup-{stamp}-{reason_clean}.{BACKUP_EXTENSION}");
        let mut suffix = 2;
        while self.paths.backups_dir.join(&file_name).exists() {
            file_name = format!("backup-{stamp}-{reason_clean}-{suffix}.{BACKUP_EXTENSION}");
            suffix += 1;
        }
        let stem = file_name.trim_end_matches(&format!(".{BACKUP_EXTENSION}")).to_string();

        let result = (|| -> AppResult<BackupRecord> {
            let conn_guard = self.conn.lock();
            let src = conn_guard
                .as_ref()
                .ok_or_else(|| AppError::session_required("Banco de dados fechado. Faça login novamente."))?;
            let dek_guard = self.dek.lock();
            let dek = dek_guard
                .as_ref()
                .ok_or_else(|| AppError::session_required("Chave de criptografia indisponível. Faça login novamente."))?;

            let tmp_db = self.paths.backups_dir.join(format!(".tmp-{stem}.db"));
            let _ = fs::remove_file(&tmp_db);

            // Backup online pela API nativa do SQLite/SQLCipher (nunca copia arquivo em uso).
            {
                let mut dst = open_encrypted(&tmp_db, dek)?;
                let backup = rusqlite::backup::Backup::new(src, &mut dst).map_err(map_db_err)?;
                backup.run_to_completion(100, Duration::from_millis(0), None).map_err(map_db_err)?;
                drop(backup);
            }

            // Valida a cópia: abre com a mesma DEK, integrity_check completo e checa dados da clínica.
            let (clinic_name, db_bytes) = {
                let copy_conn = open_encrypted(&tmp_db, dek)
                    .map_err(|_| AppError::backup_invalid("A cópia de backup não pôde ser aberta para validação"))?;
                full_check(&copy_conn).map_err(|_| AppError::backup_invalid("A cópia de backup falhou na verificação de integridade"))?;
                let clinic: Option<String> = copy_conn
                    .query_row("SELECT nome_fantasia FROM clinic_settings WHERE id = 1", [], |r| r.get(0))
                    .optional()
                    .map_err(map_db_err)?;
                drop(copy_conn);
                let bytes = fs::read(&tmp_db).map_err(|e| AppError::io(format!("Falha ao ler backup temporário: {e}")))?;
                (clinic, bytes)
            };
            let _ = fs::remove_file(&tmp_db);

            // Assets de branding (`data/assets/branding/`) embutidos no container v2.
            let mut asset_entries: Vec<BackupAssetEntry> = Vec::new();
            let mut asset_files: Vec<(String, String, Vec<u8>)> = Vec::new();
            if let Ok(entries) = fs::read_dir(&self.paths.branding_dir) {
                let mut names: Vec<String> = entries
                    .flatten()
                    .filter(|e| e.path().is_file())
                    .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                    .filter(|name| {
                        !name.starts_with('.')
                            && !name.contains("..")
                            && name
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
                    })
                    .collect();
                names.sort();
                for name in names {
                    let lower = name.to_lowercase();
                    let mime = if lower.ends_with(".png") {
                        "image/png"
                    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
                        "image/jpeg"
                    } else if lower.ends_with(".webp") {
                        "image/webp"
                    } else if lower.ends_with(".svg") {
                        "image/svg+xml"
                    } else {
                        continue;
                    };
                    let bytes = fs::read(self.paths.branding_dir.join(&name))
                        .map_err(|e| AppError::io(format!("Falha ao ler asset de branding: {e}")))?;
                    if bytes.is_empty() || asset_entries.len() >= 256 {
                        continue;
                    }
                    asset_entries.push(BackupAssetEntry {
                        relative_path: name.clone(),
                        mime_type: mime.to_string(),
                        size_bytes: bytes.len() as u64,
                        sha256: sha256_file_bytes(&bytes),
                    });
                    asset_files.push((name, mime.to_string(), bytes));
                }
            }
            let manifest = BackupManifest {
                format: BACKUP_FORMAT_V2,
                created_at: to_iso_utc(now),
                reason: reason_clean.clone(),
                app_version: APP_VERSION.to_string(),
                db_sha256: sha256_file_bytes(&db_bytes),
                db_size_bytes: db_bytes.len() as u64,
                clinic_name,
                assets: asset_entries,
            };
            let asset_refs: Vec<BackupAsset<'_>> = asset_files
                .iter()
                .map(|(path, mime, bytes)| BackupAsset {
                    relative_path: path.as_str(),
                    mime_type: mime.as_str(),
                    bytes: bytes.as_slice(),
                })
                .collect();
            let container = build_container_v2(&manifest, &db_bytes, &asset_refs)?;
            let final_path = self.paths.backups_dir.join(&file_name);
            atomic_write(&final_path, &container)?;
            // Revalida o container gravado (manifesto + checksums do banco e assets).
            let _ = parse_container_with_assets(
                &fs::read(&final_path).map_err(|e| AppError::io(format!("Falha ao reler backup: {e}")))?,
            )?;

            Ok(BackupRecord {
                file_name,
                created_at: manifest.created_at,
                size_bytes: container.len() as u64,
                reason: manifest.reason,
                clinic_name: manifest.clinic_name,
                db_sha256: manifest.db_sha256,
            })
        })();

        if result.is_err() {
            self.cleanup_temp_backup_files(&stem);
        }
        let record = result?;

        // Rotação: mantém os N mais recentes. O backup recém-criado é sempre tratado como o mais
        // recente, mesmo quando dois backups são criados no mesmo segundo (timestamp igual).
        let keep = retain.max(1) as usize;
        if let Ok(records) = self.list_backups() {
            let mut kept = 1usize;
            for old in records.into_iter().filter(|b| b.file_name != record.file_name) {
                if kept < keep {
                    kept += 1;
                } else {
                    let _ = fs::remove_file(self.paths.backups_dir.join(&old.file_name));
                }
            }
        }
        Ok(record)
    }

    fn list_backups(&self) -> AppResult<Vec<BackupRecord>> {
        if !self.paths.backups_dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.paths.backups_dir).map_err(|e| AppError::io(format!("Falha ao listar backups: {e}")))?.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(&format!(".{BACKUP_EXTENSION}")) || name.starts_with('.') {
                continue;
            }
            match read_manifest_from_file(&path) {
                Ok(m) => {
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push(BackupRecord {
                        file_name: name,
                        created_at: m.created_at,
                        size_bytes: size,
                        reason: m.reason,
                        clinic_name: m.clinic_name,
                        db_sha256: m.db_sha256,
                    });
                }
                Err(_) => {
                    tracing::warn!(code = "BACKUP_FILE_IGNORED", reason = "manifesto_invalido");
                }
            }
        }
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.file_name.cmp(&a.file_name)));
        Ok(out)
    }

    fn restore_backup(&self, file_name: &str) -> AppResult<RestoreReport> {
        validate_backup_file_name(file_name)?;
        let backup_path = self.paths.backups_dir.join(file_name);
        if !backup_path.is_file() {
            return Err(AppError::not_found("Arquivo de backup não encontrado"));
        }
        let bytes = fs::read(&backup_path).map_err(|e| AppError::io(format!("Falha ao ler backup: {e}")))?;
        let (manifest, db_bytes, branding_assets) = parse_container_with_assets(&bytes)?;

        let dek: Dek = {
            let guard = self.dek.lock();
            guard
                .as_ref()
                .cloned()
                .ok_or_else(|| AppError::session_required("Banco de dados fechado. Faça login novamente."))?
        };
        if !self.db_is_open() {
            return Err(AppError::session_required("Banco de dados fechado. Faça login novamente."));
        }

        // 1) Extrai e valida o banco do backup antes de qualquer alteração.
        let tmp_restore = self.paths.data_dir.join(format!(".restore-tmp-{}.db", std::process::id()));
        let _ = fs::remove_file(&tmp_restore);
        let validation = (|| -> AppResult<()> {
            let mut f = File::create(&tmp_restore).map_err(|e| AppError::io(format!("Falha ao preparar restauração: {e}")))?;
            f.write_all(db_bytes).map_err(|e| AppError::io(format!("Falha ao gravar restauração: {e}")))?;
            f.sync_all().map_err(|e| AppError::io(format!("Falha ao sincronizar restauração: {e}")))?;
            drop(f);
            let conn = open_encrypted(&tmp_restore, &dek)
                .map_err(|_| AppError::backup_invalid("O banco do backup não pôde ser aberto com a chave atual"))?;
            full_check(&conn).map_err(|_| AppError::backup_invalid("O banco do backup está corrompido (falha de integridade)"))?;
            let clinic: Option<String> = conn
                .query_row("SELECT nome_fantasia FROM clinic_settings WHERE id = 1", [], |r| r.get(0))
                .optional()
                .map_err(|_| AppError::backup_invalid("O backup não contém um banco do OdontoClinic Pro"))?;
            if clinic.is_none() {
                return Err(AppError::backup_invalid("O backup não contém um banco do OdontoClinic Pro"));
            }
            Ok(())
        })();
        if let Err(e) = validation {
            let _ = fs::remove_file(&tmp_restore);
            return Err(e);
        }

        // 2) Captura os hashes de senha atuais: o cofre (vault.json) não é alterado na
        //    restauração, então os hashes precisam continuar coerentes com os slots atuais.
        let current_hashes: Vec<(String, String)> = {
            let guard = self.conn.lock();
            let conn = guard.as_ref().ok_or_else(|| AppError::session_required("Banco de dados fechado. Faça login novamente."))?;
            let mut stmt = conn.prepare("SELECT id, password_hash FROM users").map_err(map_db_err)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)?
        };

        // 3) Backup de segurança do estado atual (nunca sobrescreve sem cópia).
        let pre_backup = self.create_backup("pre-restauracao", 1000)?;

        // 4) Fecha a conexão atual, remove journal antigo e substitui atomicamente.
        let old_conn = self.conn.lock().take();
        drop(old_conn);
        for suffix in ["-journal", "-wal", "-shm"] {
            let sidecar = Self::sidecar(&self.paths.db_file, suffix);
            if sidecar.exists() {
                let _ = fs::remove_file(&sidecar);
            }
        }
        if let Err(first) = fs::rename(&tmp_restore, &self.paths.db_file) {
            if self.paths.db_file.exists() {
                fs::remove_file(&self.paths.db_file)
                    .map_err(|e| AppError::io(format!("Falha ao substituir banco ({first}; {e})")))?;
            }
            fs::rename(&tmp_restore, &self.paths.db_file)
                .map_err(|e| AppError::io(format!("Falha ao restaurar banco: {e}")))?;
        }

        // 4b) Restaura os arquivos de branding do container (v2); em backups v1 a lista é vazia.
        if !branding_assets.is_empty() {
            fs::create_dir_all(&self.paths.branding_dir)
                .map_err(|e| AppError::io(format!("Falha ao preparar pasta de branding: {e}")))?;
            for (relative_path, content) in &branding_assets {
                atomic_write(&self.paths.branding_dir.join(relative_path), content)?;
            }
        }

        // 5) Reabre com a mesma DEK, roda quick_check e ressincroniza hashes de senha
        //    dos usuários que existem no banco restaurado (vault atual permanece válido).
        let reopen = (|| -> AppResult<Connection> {
            let mut conn = open_encrypted(&self.paths.db_file, &dek)?;
            quick_check(&conn)?;
            let tx = conn.transaction().map_err(map_db_err)?;
            for (user_id, hash) in &current_hashes {
                tx.execute(
                    "UPDATE users SET password_hash = ?1 WHERE id = ?2",
                    params![hash, user_id],
                )
                .map_err(map_db_err)?;
            }
            tx.commit().map_err(map_db_err)?;
            Ok(conn)
        })();
        *self.conn.lock() = Some(reopen?);

        tracing::info!(code = "RESTORE_DB_REPLACED");
        let _ = manifest.clinic_name; // manifesto já validado por parse_container
        Ok(RestoreReport {
            restored_from: file_name.to_string(),
            pre_restore_backup: Some(pre_backup.file_name),
            integrity_ok: true,
        })
    }

    // ---- Fase 2 (cadastros base): encaminha para os métodos inerentes em storage_cadastros.rs ----

    fn load_clinic(&self) -> AppResult<Option<ClinicRecord>> {
        SqliteStorage::load_clinic(self)
    }
    fn save_clinic(&self, clinic: &ClinicRecord) -> AppResult<()> {
        SqliteStorage::save_clinic(self, clinic)
    }
    fn list_dentists(&self) -> AppResult<Vec<DentistRecord>> {
        SqliteStorage::list_dentists(self)
    }
    fn find_dentist_by_id(&self, id: Uuid) -> AppResult<Option<DentistRecord>> {
        SqliteStorage::find_dentist_by_id(self, id)
    }
    fn insert_dentist(&self, dentist: &DentistRecord) -> AppResult<()> {
        SqliteStorage::insert_dentist(self, dentist)
    }
    fn update_dentist(&self, dentist: &DentistRecord) -> AppResult<()> {
        SqliteStorage::update_dentist(self, dentist)
    }
    fn list_chairs(&self) -> AppResult<Vec<ChairRecord>> {
        SqliteStorage::list_chairs(self)
    }
    fn find_chair_by_id(&self, id: Uuid) -> AppResult<Option<ChairRecord>> {
        SqliteStorage::find_chair_by_id(self, id)
    }
    fn insert_chair(&self, chair: &ChairRecord) -> AppResult<()> {
        SqliteStorage::insert_chair(self, chair)
    }
    fn update_chair(&self, chair: &ChairRecord) -> AppResult<()> {
        SqliteStorage::update_chair(self, chair)
    }
    fn list_all_users(&self) -> AppResult<Vec<UserRecord>> {
        SqliteStorage::list_all_users(self)
    }
    fn insert_user(&self, user: &UserRecord) -> AppResult<()> {
        SqliteStorage::insert_user(self, user)
    }
    fn update_user_admin(&self, user: &UserRecord) -> AppResult<()> {
        SqliteStorage::update_user_admin(self, user)
    }
    fn count_other_active_admins(&self, excluding: Uuid) -> AppResult<i64> {
        SqliteStorage::count_other_active_admins(self, excluding)
    }
    fn list_patients(&self, query: Option<&str>, status: &str) -> AppResult<Vec<PatientRow>> {
        SqliteStorage::list_patients(self, query, status)
    }
    fn count_patients(&self) -> AppResult<(i64, i64)> {
        SqliteStorage::count_patients(self)
    }
    fn find_patient_by_id(&self, id: Uuid) -> AppResult<Option<PatientRecord>> {
        SqliteStorage::find_patient_by_id(self, id)
    }
    fn patient_linked_to_dentist(&self, patient_id: Uuid, dentist_id: Uuid) -> AppResult<bool> {
        SqliteStorage::patient_linked_to_dentist(self, patient_id, dentist_id)
    }
    fn find_patient_by_cpf(&self, cpf: &str, exclude: Option<Uuid>) -> AppResult<Option<(Uuid, String)>> {
        SqliteStorage::find_patient_by_cpf(self, cpf, exclude)
    }
    fn find_patient_by_name_and_birth(
        &self,
        nome_completo: &str,
        data_nascimento: &str,
        exclude: Option<Uuid>,
    ) -> AppResult<Option<(Uuid, String)>> {
        SqliteStorage::find_patient_by_name_and_birth(self, nome_completo, data_nascimento, exclude)
    }
    fn insert_patient(&self, patient: &PatientRecord) -> AppResult<()> {
        SqliteStorage::insert_patient(self, patient)
    }
    fn update_patient(&self, patient: &PatientRecord) -> AppResult<()> {
        SqliteStorage::update_patient(self, patient)
    }
    fn set_patient_archived(&self, id: Uuid, archived: bool, at: chrono::DateTime<chrono::Utc>) -> AppResult<()> {
        SqliteStorage::set_patient_archived(self, id, archived, at)
    }
    fn list_patient_alerts(&self, patient_id: Uuid) -> AppResult<Vec<PatientAlertRecord>> {
        SqliteStorage::list_patient_alerts(self, patient_id)
    }
    fn find_patient_alert_by_id(&self, id: Uuid) -> AppResult<Option<PatientAlertRecord>> {
        SqliteStorage::find_patient_alert_by_id(self, id)
    }
    fn insert_patient_alert(&self, alert: &PatientAlertRecord) -> AppResult<()> {
        SqliteStorage::insert_patient_alert(self, alert)
    }
    fn update_patient_alert(&self, alert: &PatientAlertRecord) -> AppResult<()> {
        SqliteStorage::update_patient_alert(self, alert)
    }
    fn list_price_tables(&self) -> AppResult<Vec<PriceTableRecord>> {
        SqliteStorage::list_price_tables(self)
    }
    fn find_price_table_by_id(&self, id: Uuid) -> AppResult<Option<PriceTableRecord>> {
        SqliteStorage::find_price_table_by_id(self, id)
    }
    fn insert_price_table(&self, table: &PriceTableRecord) -> AppResult<()> {
        SqliteStorage::insert_price_table(self, table)
    }
    fn update_price_table(&self, table: &PriceTableRecord) -> AppResult<()> {
        SqliteStorage::update_price_table(self, table)
    }
    fn set_default_price_table(&self, id: Uuid, at: chrono::DateTime<chrono::Utc>) -> AppResult<()> {
        SqliteStorage::set_default_price_table(self, id, at)
    }
    fn list_price_table_items(&self, table_id: Uuid) -> AppResult<Vec<PriceTableItemRecord>> {
        SqliteStorage::list_price_table_items(self, table_id)
    }
    fn find_price_table_item(&self, table_id: Uuid, procedure_id: Uuid) -> AppResult<Option<PriceTableItemRecord>> {
        SqliteStorage::find_price_table_item(self, table_id, procedure_id)
    }
    fn find_price_item_by_id(&self, id: Uuid) -> AppResult<Option<PriceTableItemRecord>> {
        SqliteStorage::find_price_item_by_id(self, id)
    }
    fn insert_price_table_item(&self, item: &PriceTableItemRecord) -> AppResult<()> {
        SqliteStorage::insert_price_table_item(self, item)
    }
    fn update_price_table_item(&self, item: &PriceTableItemRecord) -> AppResult<()> {
        SqliteStorage::update_price_table_item(self, item)
    }
    fn delete_price_table_item(&self, id: Uuid) -> AppResult<()> {
        SqliteStorage::delete_price_table_item(self, id)
    }
    fn list_procedures(&self, include_inactive: bool) -> AppResult<Vec<ProcedureRecord>> {
        SqliteStorage::list_procedures(self, include_inactive)
    }
    fn find_procedure_by_id(&self, id: Uuid) -> AppResult<Option<ProcedureRecord>> {
        SqliteStorage::find_procedure_by_id(self, id)
    }
    fn find_procedure_by_name(&self, category: &str, name: &str, exclude: Option<Uuid>) -> AppResult<Option<Uuid>> {
        SqliteStorage::find_procedure_by_name(self, category, name, exclude)
    }
    fn insert_procedure(&self, procedure: &ProcedureRecord) -> AppResult<()> {
        SqliteStorage::insert_procedure(self, procedure)
    }
    fn update_procedure(&self, procedure: &ProcedureRecord) -> AppResult<()> {
        SqliteStorage::update_procedure(self, procedure)
    }
    fn dashboard_counts(&self, day_start_utc: &str, day_end_utc: &str) -> AppResult<DashboardCounts> {
        SqliteStorage::dashboard_counts(self, day_start_utc, day_end_utc)
    }

    // ---- Agenda (Fase 3) ----
    fn list_appointments_overlapping(&self, from_utc: &str, to_utc: &str) -> AppResult<Vec<AppointmentDetailRow>> {
        SqliteStorage::list_appointments_overlapping(self, from_utc, to_utc)
    }
    fn find_appointment_by_id(&self, id: Uuid) -> AppResult<Option<AppointmentRecord>> {
        SqliteStorage::find_appointment_by_id(self, id)
    }
    fn find_appointment_detail_by_id(&self, id: Uuid) -> AppResult<Option<AppointmentDetailRow>> {
        SqliteStorage::find_appointment_detail_by_id(self, id)
    }
    fn patient_missed_streak(&self, patient_id: Uuid) -> AppResult<i64> {
        SqliteStorage::patient_missed_streak(self, patient_id)
    }
    fn save_appointment(
        &self,
        appointment: &AppointmentRecord,
        history: &AppointmentHistoryRecord,
        is_new: bool,
    ) -> AppResult<()> {
        SqliteStorage::save_appointment(self, appointment, history, is_new)
    }
    fn list_appointment_history(&self, appointment_id: Uuid) -> AppResult<Vec<AppointmentHistoryRecord>> {
        SqliteStorage::list_appointment_history(self, appointment_id)
    }
    fn list_schedule_blocks_overlapping(&self, from_utc: &str, to_utc: &str) -> AppResult<Vec<ScheduleBlockRecord>> {
        SqliteStorage::list_schedule_blocks_overlapping(self, from_utc, to_utc)
    }
    fn find_schedule_block_by_id(&self, id: Uuid) -> AppResult<Option<ScheduleBlockRecord>> {
        SqliteStorage::find_schedule_block_by_id(self, id)
    }
    fn insert_schedule_block(&self, block: &ScheduleBlockRecord) -> AppResult<()> {
        SqliteStorage::insert_schedule_block(self, block)
    }
    fn update_schedule_block(&self, block: &ScheduleBlockRecord) -> AppResult<()> {
        SqliteStorage::update_schedule_block(self, block)
    }
    fn delete_schedule_block(&self, id: Uuid) -> AppResult<()> {
        SqliteStorage::delete_schedule_block(self, id)
    }

    // ---- Prontuário (Fase 4) ----

    fn insert_anamnesis_with_alerts(&self, record: &AnamnesisRecord, alerts: &[PatientAlertRecord]) -> AppResult<()> {
        SqliteStorage::insert_anamnesis_with_alerts(self, record, alerts)
    }
    fn list_anamnesis_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<AnamnesisRecord>> {
        SqliteStorage::list_anamnesis_by_patient(self, patient_id)
    }
    fn find_anamnesis_by_id(&self, id: Uuid) -> AppResult<Option<AnamnesisRecord>> {
        SqliteStorage::find_anamnesis_by_id(self, id)
    }
    fn list_odontogram_entries(&self, patient_id: Uuid) -> AppResult<Vec<OdontogramEntryRecord>> {
        SqliteStorage::list_odontogram_entries(self, patient_id)
    }
    fn list_odontogram_links(&self, patient_id: Uuid) -> AppResult<Vec<OdontogramLinkRow>> {
        SqliteStorage::list_odontogram_links(self, patient_id)
    }
    fn insert_odontogram_entry_superseding(&self, entry: &OdontogramEntryRecord) -> AppResult<()> {
        SqliteStorage::insert_odontogram_entry_superseding(self, entry)
    }
    fn insert_odontogram_entry_layered(&self, entry: &OdontogramEntryRecord) -> AppResult<()> {
        SqliteStorage::insert_odontogram_entry_layered(self, entry)
    }
    fn find_odontogram_entry_by_id(&self, id: Uuid) -> AppResult<Option<OdontogramEntryRecord>> {
        SqliteStorage::find_odontogram_entry_by_id(self, id)
    }
    fn find_odontogram_freeze(&self, patient_id: Uuid) -> AppResult<Option<OdontogramFreezeRecord>> {
        SqliteStorage::find_odontogram_freeze(self, patient_id)
    }
    fn insert_odontogram_freeze(&self, freeze: &OdontogramFreezeRecord) -> AppResult<()> {
        SqliteStorage::insert_odontogram_freeze(self, freeze)
    }
    fn find_odontogram_descriptive(&self, patient_id: Uuid) -> AppResult<Option<OdontogramDescriptiveRecord>> {
        SqliteStorage::find_odontogram_descriptive(self, patient_id)
    }
    fn upsert_odontogram_descriptive(&self, descriptive: &OdontogramDescriptiveRecord) -> AppResult<()> {
        SqliteStorage::upsert_odontogram_descriptive(self, descriptive)
    }
    fn link_budget_item_odontogram(&self, item_id: Uuid, entry_id: Uuid) -> AppResult<()> {
        SqliteStorage::link_budget_item_odontogram(self, item_id, entry_id)
    }
    fn list_budgets(&self, patient_id: Option<Uuid>, status: Option<&str>) -> AppResult<Vec<BudgetRecord>> {
        SqliteStorage::list_budgets(self, patient_id, status)
    }
    fn find_budget_by_id(&self, id: Uuid) -> AppResult<Option<BudgetRecord>> {
        SqliteStorage::find_budget_by_id(self, id)
    }
    fn insert_budget(&self, budget: &BudgetRecord) -> AppResult<(i64, String)> {
        SqliteStorage::insert_budget(self, budget)
    }
    fn update_budget_editable(&self, budget: &BudgetRecord) -> AppResult<()> {
        SqliteStorage::update_budget_editable(self, budget)
    }
    fn update_budget_status(&self, budget: &BudgetRecord, expected_status: &str) -> AppResult<()> {
        SqliteStorage::update_budget_status(self, budget, expected_status)
    }
    fn list_budget_plans(&self, budget_id: Uuid) -> AppResult<Vec<BudgetPlanRecord>> {
        SqliteStorage::list_budget_plans(self, budget_id)
    }
    fn find_budget_plan_by_id(&self, id: Uuid) -> AppResult<Option<BudgetPlanRecord>> {
        SqliteStorage::find_budget_plan_by_id(self, id)
    }
    fn insert_budget_plan(&self, plan: &BudgetPlanRecord) -> AppResult<()> {
        SqliteStorage::insert_budget_plan(self, plan)
    }
    fn update_budget_plan(&self, plan: &BudgetPlanRecord) -> AppResult<()> {
        SqliteStorage::update_budget_plan(self, plan)
    }
    fn delete_budget_plan(&self, id: Uuid) -> AppResult<()> {
        SqliteStorage::delete_budget_plan(self, id)
    }
    fn set_selected_budget_plan(&self, budget_id: Uuid, plan_id: Uuid, at: chrono::DateTime<chrono::Utc>) -> AppResult<()> {
        SqliteStorage::set_selected_budget_plan(self, budget_id, plan_id, at)
    }
    fn list_budget_items_by_plan(&self, plan_id: Uuid) -> AppResult<Vec<BudgetItemRow>> {
        SqliteStorage::list_budget_items_by_plan(self, plan_id)
    }
    fn list_budget_items_by_budget(&self, budget_id: Uuid) -> AppResult<Vec<BudgetItemRow>> {
        SqliteStorage::list_budget_items_by_budget(self, budget_id)
    }
    fn find_budget_item_detail(&self, id: Uuid) -> AppResult<Option<BudgetItemRow>> {
        SqliteStorage::find_budget_item_detail(self, id)
    }
    fn insert_budget_item(&self, item: &BudgetItemRecord) -> AppResult<()> {
        SqliteStorage::insert_budget_item(self, item)
    }
    fn update_budget_item(&self, item: &BudgetItemRecord) -> AppResult<()> {
        SqliteStorage::update_budget_item(self, item)
    }
    fn delete_budget_item(&self, id: Uuid) -> AppResult<()> {
        SqliteStorage::delete_budget_item(self, id)
    }
    fn update_budget_item_execution(
        &self,
        id: Uuid,
        execution_status: &str,
        completed_at: Option<chrono::DateTime<chrono::Utc>>,
        at: chrono::DateTime<chrono::Utc>,
        event: &BudgetEventRecord,
    ) -> AppResult<()> {
        SqliteStorage::update_budget_item_execution(self, id, execution_status, completed_at, at, event)
    }
    fn insert_budget_event(&self, event: &BudgetEventRecord) -> AppResult<()> {
        SqliteStorage::insert_budget_event(self, event)
    }
    fn list_budget_events(&self, budget_id: Uuid) -> AppResult<Vec<BudgetEventRecord>> {
        SqliteStorage::list_budget_events(self, budget_id)
    }
    fn approve_budget_tx(&self, tx: &BudgetApprovalTx) -> AppResult<()> {
        SqliteStorage::approve_budget_tx(self, tx)
    }
    fn insert_evolution(&self, evolution: &EvolutionRecord) -> AppResult<()> {
        SqliteStorage::insert_evolution(self, evolution)
    }
    fn update_evolution(&self, evolution: &EvolutionRecord) -> AppResult<()> {
        SqliteStorage::update_evolution(self, evolution)
    }
    fn find_evolution_by_id(&self, id: Uuid) -> AppResult<Option<EvolutionRecord>> {
        SqliteStorage::find_evolution_by_id(self, id)
    }
    fn list_evolutions_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<EvolutionRecord>> {
        SqliteStorage::list_evolutions_by_patient(self, patient_id)
    }

    // ---- Fase 8: CFO, anexos, LGPD e auditoria de acesso ----
    fn load_clinic_cfo(&self) -> AppResult<ClinicCfoRecord> {
        SqliteStorage::load_clinic_cfo(self)
    }
    fn save_clinic_cfo(&self, record: &ClinicCfoRecord) -> AppResult<()> {
        SqliteStorage::save_clinic_cfo(self, record)
    }
    fn load_patient_cfo_extra(&self, patient_id: Uuid) -> AppResult<Option<PatientCfoExtraRecord>> {
        SqliteStorage::load_patient_cfo_extra(self, patient_id)
    }
    fn save_patient_cfo_extra(&self, patient_id: Uuid, record: &PatientCfoExtraRecord, at: DateTime<Utc>) -> AppResult<()> {
        SqliteStorage::save_patient_cfo_extra(self, patient_id, record, at)
    }
    fn insert_physical_exam(&self, exam: &PhysicalExamRecord) -> AppResult<()> {
        SqliteStorage::insert_physical_exam(self, exam)
    }
    fn update_physical_exam(&self, exam: &PhysicalExamRecord) -> AppResult<()> {
        SqliteStorage::update_physical_exam(self, exam)
    }
    fn find_physical_exam_by_id(&self, id: Uuid) -> AppResult<Option<PhysicalExamRecord>> {
        SqliteStorage::find_physical_exam_by_id(self, id)
    }
    fn list_physical_exams_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<PhysicalExamRecord>> {
        SqliteStorage::list_physical_exams_by_patient(self, patient_id)
    }
    fn insert_clinical_diagnosis(&self, diagnosis: &ClinicalDiagnosisRecord) -> AppResult<()> {
        SqliteStorage::insert_clinical_diagnosis(self, diagnosis)
    }
    fn list_clinical_diagnoses_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<ClinicalDiagnosisRecord>> {
        SqliteStorage::list_clinical_diagnoses_by_patient(self, patient_id)
    }
    fn insert_cfo_annex(&self, annex: &CfoAnnexRecord) -> AppResult<()> {
        SqliteStorage::insert_cfo_annex(self, annex)
    }
    fn update_cfo_annex(&self, annex: &CfoAnnexRecord) -> AppResult<()> {
        SqliteStorage::update_cfo_annex(self, annex)
    }
    fn find_cfo_annex_by_id(&self, id: Uuid) -> AppResult<Option<CfoAnnexRecord>> {
        SqliteStorage::find_cfo_annex_by_id(self, id)
    }
    fn list_cfo_annexes_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<CfoAnnexRecord>> {
        SqliteStorage::list_cfo_annexes_by_patient(self, patient_id)
    }
    fn list_audit_by_entity(&self, entity: &str, entity_id: &str, limit: u32) -> AppResult<Vec<AuditRecord>> {
        SqliteStorage::list_audit_by_entity(self, entity, entity_id, limit)
    }
    fn latest_patient_record_at(&self, patient_id: Uuid) -> AppResult<Option<DateTime<Utc>>> {
        SqliteStorage::latest_patient_record_at(self, patient_id)
    }

    // ---- Documentos, assinaturas e WhatsApp (Fase 5) ----
    fn list_document_templates(&self, category: Option<&str>, include_inactive: bool) -> AppResult<Vec<DocumentTemplateRecord>> {
        SqliteStorage::list_document_templates(self, category, include_inactive)
    }
    fn find_document_template_by_id(&self, id: Uuid) -> AppResult<Option<DocumentTemplateRecord>> {
        SqliteStorage::find_document_template_by_id(self, id)
    }
    fn insert_document_template(&self, template: &DocumentTemplateRecord) -> AppResult<()> {
        SqliteStorage::insert_document_template(self, template)
    }
    fn update_document_template(&self, template: &DocumentTemplateRecord) -> AppResult<()> {
        SqliteStorage::update_document_template(self, template)
    }
    fn unset_default_document_templates(&self, category: &str, keep_id: Uuid, at: chrono::DateTime<chrono::Utc>) -> AppResult<()> {
        SqliteStorage::unset_default_document_templates(self, category, keep_id, at)
    }
    fn insert_issued_document(&self, document: &IssuedDocumentRecord) -> AppResult<()> {
        SqliteStorage::insert_issued_document(self, document)
    }
    fn list_issued_documents(&self, patient_id: Option<Uuid>, category: Option<&str>) -> AppResult<Vec<IssuedDocumentSummaryRecord>> {
        SqliteStorage::list_issued_documents(self, patient_id, category)
    }
    fn find_issued_document_by_id(&self, id: Uuid) -> AppResult<Option<IssuedDocumentRecord>> {
        SqliteStorage::find_issued_document_by_id(self, id)
    }
    fn list_whatsapp_templates(&self, include_inactive: bool) -> AppResult<Vec<WhatsappTemplateRecord>> {
        SqliteStorage::list_whatsapp_templates(self, include_inactive)
    }
    fn find_whatsapp_template_by_id(&self, id: Uuid) -> AppResult<Option<WhatsappTemplateRecord>> {
        SqliteStorage::find_whatsapp_template_by_id(self, id)
    }
    fn insert_whatsapp_template(&self, template: &WhatsappTemplateRecord) -> AppResult<()> {
        SqliteStorage::insert_whatsapp_template(self, template)
    }
    fn update_whatsapp_template(&self, template: &WhatsappTemplateRecord) -> AppResult<()> {
        SqliteStorage::update_whatsapp_template(self, template)
    }
    fn save_document_copy(&self, file_name: &str, bytes: &[u8]) -> AppResult<String> {
        SqliteStorage::save_document_copy(self, file_name, bytes)
    }

    // ---- Artes/papelarias de PDF e branding ----
    fn load_active_art_profile(&self) -> AppResult<Option<DocumentArtProfileRecord>> {
        SqliteStorage::load_active_art_profile(self)
    }
    fn save_art_profile(&self, profile: &DocumentArtProfileRecord) -> AppResult<()> {
        SqliteStorage::save_art_profile(self, profile)
    }
    fn list_art_overrides(&self) -> AppResult<Vec<DocumentArtOverrideRecord>> {
        SqliteStorage::list_art_overrides(self)
    }
    fn save_art_override(&self, record: &DocumentArtOverrideRecord) -> AppResult<()> {
        SqliteStorage::save_art_override(self, record)
    }
    fn delete_art_override(&self, doc_type: &str) -> AppResult<()> {
        SqliteStorage::delete_art_override(self, doc_type)
    }
    fn list_branding_assets(&self) -> AppResult<Vec<BrandingAssetRecord>> {
        SqliteStorage::list_branding_assets(self)
    }
    fn find_branding_asset_by_id(&self, id: Uuid) -> AppResult<Option<BrandingAssetRecord>> {
        SqliteStorage::find_branding_asset_by_id(self, id)
    }
    fn insert_branding_asset(&self, record: &BrandingAssetRecord, bytes: &[u8]) -> AppResult<()> {
        SqliteStorage::insert_branding_asset(self, record, bytes)
    }
    fn read_branding_asset(&self, relative_path: &str) -> AppResult<Vec<u8>> {
        SqliteStorage::read_branding_asset(self, relative_path)
    }

    // ---- Financeiro, comissões e caixa (Fase 6) ----
    fn list_payment_methods(&self) -> AppResult<Vec<PaymentMethodRecord>> {
        SqliteStorage::list_payment_methods(self)
    }
    fn list_receivables(&self, patient_id: Option<Uuid>, budget_id: Option<Uuid>) -> AppResult<Vec<ReceivableRecord>> {
        SqliteStorage::list_receivables(self, patient_id, budget_id)
    }
    fn find_receivable_by_id(&self, id: Uuid) -> AppResult<Option<ReceivableRecord>> {
        SqliteStorage::find_receivable_by_id(self, id)
    }
    fn insert_receivable(&self, receivable: &ReceivableRecord) -> AppResult<()> {
        SqliteStorage::insert_receivable(self, receivable)
    }
    fn update_receivable(&self, receivable: &ReceivableRecord) -> AppResult<()> {
        SqliteStorage::update_receivable(self, receivable)
    }
    fn insert_payment_tx(&self, tx: &PaymentTx) -> AppResult<String> {
        SqliteStorage::insert_payment_tx(self, tx)
    }
    fn find_payment_by_id(&self, id: Uuid) -> AppResult<Option<PaymentRecord>> {
        SqliteStorage::find_payment_by_id(self, id)
    }
    fn list_payments(
        &self,
        patient_id: Option<Uuid>,
        session_id: Option<Uuid>,
        from_utc: Option<&str>,
        to_utc: Option<&str>,
    ) -> AppResult<Vec<PaymentRow>> {
        SqliteStorage::list_payments(self, patient_id, session_id, from_utc, to_utc)
    }
    fn list_payment_allocations(&self, payment_id: Uuid) -> AppResult<Vec<PaymentAllocationRow>> {
        SqliteStorage::list_payment_allocations(self, payment_id)
    }
    fn list_all_allocations_for_payment(&self, payment_id: Uuid) -> AppResult<Vec<PaymentAllocationRecord>> {
        SqliteStorage::list_all_allocations_for_payment(self, payment_id)
    }
    fn list_cash_sessions(&self, limit: i64) -> AppResult<Vec<CashSessionRecord>> {
        SqliteStorage::list_cash_sessions(self, limit)
    }
    fn find_open_cash_session(&self) -> AppResult<Option<CashSessionRecord>> {
        SqliteStorage::find_open_cash_session(self)
    }
    fn find_cash_session_by_id(&self, id: Uuid) -> AppResult<Option<CashSessionRecord>> {
        SqliteStorage::find_cash_session_by_id(self, id)
    }
    fn insert_cash_session(&self, session: &CashSessionRecord) -> AppResult<()> {
        SqliteStorage::insert_cash_session(self, session)
    }
    fn update_cash_session(&self, session: &CashSessionRecord) -> AppResult<()> {
        SqliteStorage::update_cash_session(self, session)
    }
    fn list_cash_movements(&self, session_id: Uuid) -> AppResult<Vec<CashMovementRecord>> {
        SqliteStorage::list_cash_movements(self, session_id)
    }
    fn insert_cash_movement(&self, movement: &CashMovementRecord) -> AppResult<()> {
        SqliteStorage::insert_cash_movement(self, movement)
    }
    fn list_medications(&self, include_inactive: bool) -> AppResult<Vec<MedicationRecord>> {
        SqliteStorage::list_medications(self, include_inactive)
    }
    fn find_medication_by_id(&self, id: Uuid) -> AppResult<Option<MedicationRecord>> {
        SqliteStorage::find_medication_by_id(self, id)
    }
    fn insert_medication(&self, medication: &MedicationRecord) -> AppResult<()> {
        SqliteStorage::insert_medication(self, medication)
    }
    fn update_medication(&self, medication: &MedicationRecord) -> AppResult<()> {
        SqliteStorage::update_medication(self, medication)
    }
    fn list_expenses(&self, status: Option<&str>) -> AppResult<Vec<ExpenseRecord>> {
        SqliteStorage::list_expenses(self, status)
    }
    fn list_expenses_by_session(&self, session_id: Uuid) -> AppResult<Vec<ExpenseRecord>> {
        SqliteStorage::list_expenses_by_session(self, session_id)
    }
    fn list_expenses_paid_between(&self, from_utc: &str, to_utc: &str) -> AppResult<Vec<ExpenseRecord>> {
        SqliteStorage::list_expenses_paid_between(self, from_utc, to_utc)
    }
    fn find_expense_by_id(&self, id: Uuid) -> AppResult<Option<ExpenseRecord>> {
        SqliteStorage::find_expense_by_id(self, id)
    }
    fn insert_expense(&self, expense: &ExpenseRecord) -> AppResult<()> {
        SqliteStorage::insert_expense(self, expense)
    }
    fn update_expense(&self, expense: &ExpenseRecord) -> AppResult<()> {
        SqliteStorage::update_expense(self, expense)
    }
    fn list_commissions(&self, dentist_id: Option<Uuid>, status: Option<&str>) -> AppResult<Vec<DentistCommissionRecord>> {
        SqliteStorage::list_commissions(self, dentist_id, status)
    }
    fn insert_commissions(&self, commissions: &[DentistCommissionRecord]) -> AppResult<()> {
        SqliteStorage::insert_commissions(self, commissions)
    }
    fn list_commissions_by_payment(&self, payment_id: Uuid) -> AppResult<Vec<DentistCommissionRecord>> {
        SqliteStorage::list_commissions_by_payment(self, payment_id)
    }
    fn create_payout_tx(&self, payout: &CommissionPayoutRecord, commissions: &[DentistCommissionRecord]) -> AppResult<()> {
        SqliteStorage::create_payout_tx(self, payout, commissions)
    }
    fn list_commission_payouts(&self, dentist_id: Option<Uuid>) -> AppResult<Vec<CommissionPayoutRecord>> {
        SqliteStorage::list_commission_payouts(self, dentist_id)
    }
    fn finance_dashboard_counts(
        &self,
        today_local: &str,
        day_start_utc: &str,
        day_end_utc: &str,
    ) -> AppResult<FinanceDashboardCounts> {
        SqliteStorage::finance_dashboard_counts(self, today_local, day_start_utc, day_end_utc)
    }

    // ---- Estoque / kardex (Fase 6) ----
    fn list_inventory_items(&self, include_inactive: bool) -> AppResult<Vec<InventoryItemRecord>> {
        SqliteStorage::list_inventory_items(self, include_inactive)
    }
    fn find_inventory_item_by_id(&self, id: Uuid) -> AppResult<Option<InventoryItemRecord>> {
        SqliteStorage::find_inventory_item_by_id(self, id)
    }
    fn insert_inventory_item(&self, item: &InventoryItemRecord) -> AppResult<()> {
        SqliteStorage::insert_inventory_item(self, item)
    }
    fn update_inventory_item(&self, item: &InventoryItemRecord) -> AppResult<()> {
        SqliteStorage::update_inventory_item(self, item)
    }
    fn apply_inventory_movement(&self, item: &InventoryItemRecord, movement: &InventoryMovementRecord) -> AppResult<()> {
        SqliteStorage::apply_inventory_movement(self, item, movement)
    }
    fn list_inventory_movements(&self, item_id: Uuid) -> AppResult<Vec<InventoryMovementRow>> {
        SqliteStorage::list_inventory_movements(self, item_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_and_name_sanitization() {
        assert_eq!(clean_reason("Manual"), "manual");
        assert_eq!(clean_reason("Pré-remoção!!"), "pre-remocao");
        assert_eq!(clean_reason("   "), "backup");
        assert!(validate_backup_file_name("backup-20260101-120000-manual.ocbackup").is_ok());
        assert!(validate_backup_file_name("../fora.ocbackup").is_err());
        assert!(validate_backup_file_name("backup.txt").is_err());
        assert!(validate_backup_file_name("a/b.ocbackup").is_err());
    }
}
