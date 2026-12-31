//! Persistência das artes/papelarias de PDF, overscritas por tipo de documento e
//! assets de logo em `data/assets/branding/` (Lote 9).

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use odontoclinic_application::ports::{
    BrandingAssetRecord, DocumentArtOverrideRecord, DocumentArtProfileRecord,
};
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{parse_iso_utc, to_iso_utc};
use rusqlite::{params, OptionalExtension, Row};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use uuid::Uuid;

fn uuid_or_nil(raw: &str) -> Uuid {
    Uuid::parse_str(raw).unwrap_or_else(|_| Uuid::nil())
}

fn opt_uuid(raw: Option<String>) -> Option<Uuid> {
    raw.and_then(|s| Uuid::parse_str(&s).ok())
}

fn parse_dt(raw: &str) -> chrono::DateTime<chrono::Utc> {
    parse_iso_utc(raw).unwrap_or_else(|_| odontoclinic_shared::time::now_utc())
}

fn map_profile(row: &Row<'_>) -> rusqlite::Result<DocumentArtProfileRecord> {
    Ok(DocumentArtProfileRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        name: row.get(1)?,
        theme_json: row.get(2)?,
        active: row.get::<_, i64>(3)? != 0,
        updated_by: opt_uuid(row.get(4)?),
        created_at: parse_dt(&row.get::<_, String>(5)?),
        updated_at: parse_dt(&row.get::<_, String>(6)?),
    })
}

fn map_override(row: &Row<'_>) -> rusqlite::Result<DocumentArtOverrideRecord> {
    Ok(DocumentArtOverrideRecord {
        doc_type: row.get(0)?,
        override_json: row.get(1)?,
        updated_by: opt_uuid(row.get(2)?),
        updated_at: parse_dt(&row.get::<_, String>(3)?),
    })
}

fn map_asset(row: &Row<'_>) -> rusqlite::Result<BrandingAssetRecord> {
    Ok(BrandingAssetRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        file_name: row.get(1)?,
        relative_path: row.get(2)?,
        mime_type: row.get(3)?,
        width: row.get::<_, i64>(4)?.max(0) as u32,
        height: row.get::<_, i64>(5)?.max(0) as u32,
        sha256: row.get(6)?,
        size_bytes: row.get(7)?,
        created_at: parse_dt(&row.get::<_, String>(8)?),
    })
}

fn validate_asset_relative_path(relative_path: &str) -> AppResult<()> {
    if relative_path.is_empty()
        || relative_path.len() > 120
        || relative_path.contains('/')
        || relative_path.contains('\\')
        || relative_path.contains(':')
        || relative_path.contains("..")
        || !relative_path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(AppError::validation("Caminho de asset de marca inválido"));
    }
    Ok(())
}

fn write_branding_file(dir: &Path, file_name: &str, bytes: &[u8]) -> AppResult<()> {
    validate_asset_relative_path(file_name)?;
    fs::create_dir_all(dir).map_err(|e| AppError::io(format!("Falha ao preparar pasta de branding: {e}")))?;
    let path = dir.join(file_name);
    let tmp = dir.join(format!(".{file_name}.tmp-{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    {
        let mut f = File::create(&tmp).map_err(|e| AppError::io(format!("Falha ao criar arquivo de branding: {e}")))?;
        f.write_all(bytes).map_err(|e| AppError::io(format!("Falha ao gravar arquivo de branding: {e}")))?;
        f.sync_all().map_err(|e| AppError::io(format!("Falha ao sincronizar arquivo de branding: {e}")))?;
    }
    if let Err(first) = fs::rename(&tmp, &path) {
        if path.exists() {
            fs::remove_file(&path).map_err(|e| AppError::io(format!("Falha ao substituir branding ({first}; {e})")))?;
            fs::rename(&tmp, &path).map_err(|e| AppError::io(format!("Falha ao renomear branding: {e}")))?;
        } else {
            let _ = fs::remove_file(&tmp);
            return Err(AppError::io(format!("Falha ao renomear branding: {first}")));
        }
    }
    Ok(())
}

impl SqliteStorage {
    pub(crate) fn load_active_art_profile(&self) -> AppResult<Option<DocumentArtProfileRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, name, theme_json, active, updated_by, created_at, updated_at \
                 FROM document_art_profiles WHERE active = 1 LIMIT 1",
                [],
                map_profile,
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn save_art_profile(&self, profile: &DocumentArtProfileRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            tx.execute(
                "UPDATE document_art_profiles SET active = 0, updated_at = ?1 WHERE active = 1 AND id <> ?2",
                params![to_iso_utc(profile.updated_at), profile.id.to_string()],
            )
            .map_err(map_db_err)?;
            tx.execute(
                "INSERT INTO document_art_profiles (id, name, theme_json, active, updated_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6) \
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, theme_json = excluded.theme_json, \
                 active = 1, updated_by = excluded.updated_by, updated_at = excluded.updated_at",
                params![
                    profile.id.to_string(),
                    profile.name,
                    profile.theme_json,
                    profile.updated_by.map(|u| u.to_string()),
                    to_iso_utc(profile.created_at),
                    to_iso_utc(profile.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_art_overrides(&self) -> AppResult<Vec<DocumentArtOverrideRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT doc_type, override_json, updated_by, updated_at FROM document_type_art_overrides ORDER BY doc_type")
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map([], map_override)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn save_art_override(&self, record: &DocumentArtOverrideRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO document_type_art_overrides (doc_type, override_json, updated_by, updated_at) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(doc_type) DO UPDATE SET override_json = excluded.override_json, \
                 updated_by = excluded.updated_by, updated_at = excluded.updated_at",
                params![
                    record.doc_type,
                    record.override_json,
                    record.updated_by.map(|u| u.to_string()),
                    to_iso_utc(record.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn delete_art_override(&self, doc_type: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "DELETE FROM document_type_art_overrides WHERE doc_type = ?1",
                params![doc_type],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_branding_assets(&self) -> AppResult<Vec<BrandingAssetRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, file_name, relative_path, mime_type, width, height, sha256, size_bytes, created_at \
                     FROM branding_assets ORDER BY created_at DESC, id DESC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map([], map_asset)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn find_branding_asset_by_id(&self, id: Uuid) -> AppResult<Option<BrandingAssetRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, file_name, relative_path, mime_type, width, height, sha256, size_bytes, created_at \
                 FROM branding_assets WHERE id = ?1",
                params![id.to_string()],
                map_asset,
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_branding_asset(
        &self,
        record: &BrandingAssetRecord,
        bytes: &[u8],
    ) -> AppResult<()> {
        validate_asset_relative_path(&record.relative_path)?;
        write_branding_file(&self.paths().branding_dir, &record.relative_path, bytes)?;
        let result = self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO branding_assets (id, file_name, relative_path, mime_type, width, height, sha256, size_bytes, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    record.id.to_string(),
                    record.file_name,
                    record.relative_path,
                    record.mime_type,
                    record.width as i64,
                    record.height as i64,
                    record.sha256,
                    record.size_bytes,
                    to_iso_utc(record.created_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        });
        if result.is_err() {
            let _ = fs::remove_file(self.paths().branding_dir.join(&record.relative_path));
        }
        result
    }

    pub(crate) fn read_branding_asset(&self, relative_path: &str) -> AppResult<Vec<u8>> {
        validate_asset_relative_path(relative_path)?;
        let path = self.paths().branding_dir.join(relative_path);
        fs::read(&path).map_err(|e| AppError::io(format!("Falha ao ler o arquivo de logo: {e}")))
    }
}
