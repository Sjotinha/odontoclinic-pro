//! Implementação SQLCipher dos modelos de documento, documentos emitidos (imutáveis),
//! modelos de WhatsApp e gravação de cópias de PDF em `data/documents/` (Fase 5).

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use chrono::{DateTime, Utc};
use odontoclinic_application::ports::{
    DocumentTemplateRecord, IssuedDocumentRecord, IssuedDocumentSummaryRecord, WhatsappTemplateRecord,
};
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{parse_iso_utc, to_iso_utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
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

fn parse_dt(raw: &str) -> DateTime<Utc> {
    parse_iso_utc(raw).unwrap_or_else(|_| odontoclinic_shared::time::now_utc())
}

fn parse_opt_dt(raw: Option<String>) -> Option<DateTime<Utc>> {
    raw.filter(|s| !s.trim().is_empty())
        .and_then(|s| parse_iso_utc(&s).ok())
}

// ---------------------------------------------------------------------------
// Modelos de documento
// ---------------------------------------------------------------------------

const DOCUMENT_TEMPLATE_COLUMNS: &str = "id, category, title, specialty, body_template, requires_signature, \
    is_default, active, created_at, updated_at";

fn map_document_template(row: &Row<'_>) -> rusqlite::Result<DocumentTemplateRecord> {
    Ok(DocumentTemplateRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        category: row.get(1)?,
        title: row.get(2)?,
        specialty: row.get(3)?,
        body_template: row.get(4)?,
        requires_signature: row.get::<_, i64>(5)? != 0,
        is_default: row.get::<_, i64>(6)? != 0,
        active: row.get::<_, i64>(7)? != 0,
        created_at: parse_dt(&row.get::<_, String>(8)?),
        updated_at: parse_dt(&row.get::<_, String>(9)?),
    })
}

impl SqliteStorage {
    pub(crate) fn list_document_templates(
        &self,
        category: Option<&str>,
        include_inactive: bool,
    ) -> AppResult<Vec<DocumentTemplateRecord>> {
        self.with_conn(|conn| {
            let mut sql = format!(
                "SELECT {DOCUMENT_TEMPLATE_COLUMNS} FROM document_templates WHERE 1 = 1"
            );
            if category.is_some() {
                sql.push_str(" AND category = ?1");
            }
            if !include_inactive {
                sql.push_str(" AND active = 1");
            }
            sql.push_str(" ORDER BY category, is_default DESC, title COLLATE NOCASE");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = match category {
                Some(cat) => stmt
                    .query_map(params![cat], map_document_template)
                    .map_err(map_db_err)?
                    .collect::<rusqlite::Result<Vec<_>>>()
                    .map_err(map_db_err)?,
                None => stmt
                    .query_map([], map_document_template)
                    .map_err(map_db_err)?
                    .collect::<rusqlite::Result<Vec<_>>>()
                    .map_err(map_db_err)?,
            };
            Ok(rows)
        })
    }

    pub(crate) fn find_document_template_by_id(
        &self,
        id: Uuid,
    ) -> AppResult<Option<DocumentTemplateRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "SELECT {DOCUMENT_TEMPLATE_COLUMNS} FROM document_templates WHERE id = ?1"
            );
            conn.query_row(&sql, params![id.to_string()], map_document_template)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_document_template(
        &self,
        template: &DocumentTemplateRecord,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                &format!(
                    "INSERT INTO document_templates ({DOCUMENT_TEMPLATE_COLUMNS}) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
                ),
                params![
                    template.id.to_string(),
                    template.category,
                    template.title,
                    template.specialty,
                    template.body_template,
                    template.requires_signature as i64,
                    template.is_default as i64,
                    template.active as i64,
                    to_iso_utc(template.created_at),
                    to_iso_utc(template.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_document_template(
        &self,
        template: &DocumentTemplateRecord,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE document_templates SET category = ?2, title = ?3, specialty = ?4, \
                     body_template = ?5, requires_signature = ?6, is_default = ?7, active = ?8, \
                     updated_at = ?9 WHERE id = ?1",
                    params![
                        template.id.to_string(),
                        template.category,
                        template.title,
                        template.specialty,
                        template.body_template,
                        template.requires_signature as i64,
                        template.is_default as i64,
                        template.active as i64,
                        to_iso_utc(template.updated_at),
                    ],
                )
                .map_err(map_db_err)?;
            if changed == 0 {
                return Err(AppError::not_found("Modelo de documento não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn unset_default_document_templates(
        &self,
        category: &str,
        keep_id: Uuid,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE document_templates SET is_default = 0, updated_at = ?3 \
                 WHERE category = ?1 AND id <> ?2 AND is_default = 1",
                params![category, keep_id.to_string(), to_iso_utc(at)],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    // -----------------------------------------------------------------------
    // Documentos emitidos (append-only por trigger)
    // -----------------------------------------------------------------------

    pub(crate) fn insert_issued_document(&self, doc: &IssuedDocumentRecord) -> AppResult<()> {
        self.with_conn(|conn| insert_issued_document_tx(conn, doc))
    }

    pub(crate) fn list_issued_documents(
        &self,
        patient_id: Option<Uuid>,
        category: Option<&str>,
    ) -> AppResult<Vec<IssuedDocumentSummaryRecord>> {
        self.with_conn(|conn| {
            let mut sql = String::from(
                "SELECT d.id, d.patient_id, COALESCE(NULLIF(TRIM(p.nome_social), ''), p.nome_completo) AS patient_name, d.dentist_id, de.nome, d.appointment_id, \
                 d.template_id, d.category, d.title, d.metadata_json, d.pdf_sha256, d.signed_mode, \
                 d.content_sha256, d.signed_at, d.issued_at, d.issued_by, u.display_name, length(d.pdf_blob) \
                 FROM issued_documents d \
                 JOIN patients p ON p.id = d.patient_id \
                 LEFT JOIN dentists de ON de.id = d.dentist_id \
                 LEFT JOIN users u ON u.id = d.issued_by WHERE 1 = 1",
            );
            let mut values: Vec<String> = Vec::new();
            if let Some(pid) = patient_id {
                values.push(pid.to_string());
                sql.push_str(&format!(" AND d.patient_id = ?{}", values.len()));
            }
            if let Some(cat) = category {
                values.push(cat.to_string());
                sql.push_str(&format!(" AND d.category = ?{}", values.len()));
            }
            sql.push_str(" ORDER BY d.issued_at DESC, d.id DESC");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let mapped = stmt
                .query_map(rusqlite::params_from_iter(values.iter()), map_issued_summary)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(mapped)
        })
    }

    pub(crate) fn find_issued_document_by_id(
        &self,
        id: Uuid,
    ) -> AppResult<Option<IssuedDocumentRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT d.id, d.patient_id, COALESCE(NULLIF(TRIM(p.nome_social), ''), p.nome_completo) AS patient_name, d.dentist_id, de.nome, d.appointment_id, \
                 d.template_id, d.category, d.title, d.rendered_content_snapshot, d.metadata_json, \
                 d.pdf_blob, d.pdf_sha256, d.signed_mode, d.signature_image, d.content_sha256, \
                 d.signed_at, d.issued_at, d.issued_by, u.display_name, \
                 d.theme_snapshot_json, d.logo_asset_sha256 \
                 FROM issued_documents d \
                 JOIN patients p ON p.id = d.patient_id \
                 LEFT JOIN dentists de ON de.id = d.dentist_id \
                 LEFT JOIN users u ON u.id = d.issued_by WHERE d.id = ?1",
                params![id.to_string()],
                map_issued_document,
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    /// Grava bytes do PDF em `data/documents/<file_name>` de forma atômica.
    pub(crate) fn save_document_copy(&self, file_name: &str, bytes: &[u8]) -> AppResult<String> {
        validate_document_file_name(file_name)?;
        let paths = self.paths();
        let dir = &paths.documents_dir;
        fs::create_dir_all(dir)
            .map_err(|e| AppError::io(format!("Falha ao preparar a pasta de documentos: {e}")))?;
        let path = dir.join(file_name);
        atomic_write_document(&path, bytes)?;
        Ok(paths.display(&path))
    }

    // -----------------------------------------------------------------------
    // Modelos de WhatsApp
    // -----------------------------------------------------------------------

    pub(crate) fn list_whatsapp_templates(
        &self,
        include_inactive: bool,
    ) -> AppResult<Vec<WhatsappTemplateRecord>> {
        self.with_conn(|conn| {
            let sql = if include_inactive {
                "SELECT id, category, title, body_template, active, sort_order, created_at, updated_at \
                 FROM whatsapp_templates ORDER BY sort_order, category, title COLLATE NOCASE"
            } else {
                "SELECT id, category, title, body_template, active, sort_order, created_at, updated_at \
                 FROM whatsapp_templates WHERE active = 1 ORDER BY sort_order, category, title COLLATE NOCASE"
            };
            let mut stmt = conn.prepare(sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map([], map_whatsapp_template)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn find_whatsapp_template_by_id(
        &self,
        id: Uuid,
    ) -> AppResult<Option<WhatsappTemplateRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, category, title, body_template, active, sort_order, created_at, updated_at \
                 FROM whatsapp_templates WHERE id = ?1",
                params![id.to_string()],
                map_whatsapp_template,
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_whatsapp_template(&self, t: &WhatsappTemplateRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO whatsapp_templates (id, category, title, body_template, active, sort_order, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    t.id.to_string(),
                    t.category,
                    t.title,
                    t.body_template,
                    t.active as i64,
                    t.sort_order,
                    to_iso_utc(t.created_at),
                    to_iso_utc(t.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_whatsapp_template(&self, t: &WhatsappTemplateRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE whatsapp_templates SET category = ?2, title = ?3, body_template = ?4, \
                     active = ?5, sort_order = ?6, updated_at = ?7 WHERE id = ?1",
                    params![
                        t.id.to_string(),
                        t.category,
                        t.title,
                        t.body_template,
                        t.active as i64,
                        t.sort_order,
                        to_iso_utc(t.updated_at),
                    ],
                )
                .map_err(map_db_err)?;
            if changed == 0 {
                return Err(AppError::not_found("Modelo de WhatsApp não encontrado"));
            }
            Ok(())
        })
    }
}

fn insert_issued_document_tx(conn: &Connection, doc: &IssuedDocumentRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO issued_documents (id, patient_id, dentist_id, appointment_id, template_id, category, \
         title, rendered_content_snapshot, metadata_json, pdf_blob, pdf_sha256, signed_mode, signature_image, \
         content_sha256, signed_at, issued_at, issued_by, theme_snapshot_json, logo_asset_sha256) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        params![
            doc.id.to_string(),
            doc.patient_id.to_string(),
            doc.dentist_id.map(|u| u.to_string()),
            doc.appointment_id.map(|u| u.to_string()),
            doc.template_id.map(|u| u.to_string()),
            doc.category,
            doc.title,
            doc.rendered_content_snapshot,
            doc.metadata_json,
            doc.pdf_blob,
            doc.pdf_sha256,
            doc.signed_mode,
            doc.signature_image,
            doc.content_sha256,
            doc.signed_at.map(to_iso_utc),
            to_iso_utc(doc.issued_at),
            doc.issued_by.map(|u| u.to_string()),
            doc.theme_snapshot_json,
            doc.logo_asset_sha256,
        ],
    )
    .map_err(map_db_err)?;
    Ok(())
}

fn map_issued_summary(row: &Row<'_>) -> rusqlite::Result<IssuedDocumentSummaryRecord> {
    Ok(IssuedDocumentSummaryRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        patient_name: row.get(2)?,
        dentist_id: opt_uuid(row.get(3)?),
        dentist_name: row.get(4)?,
        appointment_id: opt_uuid(row.get(5)?),
        template_id: opt_uuid(row.get(6)?),
        category: row.get(7)?,
        title: row.get(8)?,
        metadata_json: row.get(9)?,
        pdf_sha256: row.get(10)?,
        signed_mode: row.get(11)?,
        content_sha256: row.get(12)?,
        signed_at: parse_opt_dt(row.get(13)?),
        issued_at: parse_dt(&row.get::<_, String>(14)?),
        issued_by: opt_uuid(row.get(15)?),
        issued_by_name: row.get(16)?,
        size_bytes: row.get(17)?,
    })
}

fn map_issued_document(row: &Row<'_>) -> rusqlite::Result<IssuedDocumentRecord> {
    Ok(IssuedDocumentRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        patient_name: row.get(2)?,
        dentist_id: opt_uuid(row.get(3)?),
        dentist_name: row.get(4)?,
        appointment_id: opt_uuid(row.get(5)?),
        template_id: opt_uuid(row.get(6)?),
        category: row.get(7)?,
        title: row.get(8)?,
        rendered_content_snapshot: row.get(9)?,
        metadata_json: row.get(10)?,
        pdf_blob: row.get(11)?,
        pdf_sha256: row.get(12)?,
        signed_mode: row.get(13)?,
        signature_image: row.get(14)?,
        content_sha256: row.get(15)?,
        signed_at: parse_opt_dt(row.get(16)?),
        issued_at: parse_dt(&row.get::<_, String>(17)?),
        issued_by: opt_uuid(row.get(18)?),
        issued_by_name: row.get(19)?,
        theme_snapshot_json: row.get(20)?,
        logo_asset_sha256: row.get(21)?,
    })
}

fn map_whatsapp_template(row: &Row<'_>) -> rusqlite::Result<WhatsappTemplateRecord> {
    Ok(WhatsappTemplateRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        category: row.get(1)?,
        title: row.get(2)?,
        body_template: row.get(3)?,
        active: row.get::<_, i64>(4)? != 0,
        sort_order: row.get(5)?,
        created_at: parse_dt(&row.get::<_, String>(6)?),
        updated_at: parse_dt(&row.get::<_, String>(7)?),
    })
}

fn validate_document_file_name(name: &str) -> AppResult<()> {
    if name.is_empty()
        || name.len() > 200
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || !name.ends_with(".pdf")
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(AppError::validation("Nome de arquivo de documento inválido"));
    }
    Ok(())
}

fn atomic_write_document(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::io("Caminho de arquivo inválido"))?;
    let file_name = path
        .file_name()
        .ok_or_else(|| AppError::io("Nome de arquivo inválido"))?
        .to_string_lossy()
        .to_string();
    let tmp = parent.join(format!(".{file_name}.tmp-{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    {
        let mut f = File::create(&tmp)
            .map_err(|e| AppError::io(format!("Falha ao criar arquivo temporário: {e}")))?;
        f.write_all(bytes)
            .map_err(|e| AppError::io(format!("Falha ao gravar arquivo: {e}")))?;
        f.sync_all()
            .map_err(|e| AppError::io(format!("Falha ao sincronizar arquivo: {e}")))?;
    }
    if let Err(first) = fs::rename(&tmp, path) {
        if path.exists() {
            fs::remove_file(path)
                .map_err(|e| AppError::io(format!("Falha ao substituir arquivo ({first}; {e})")))?;
            fs::rename(&tmp, path)
                .map_err(|e| AppError::io(format!("Falha ao renomear arquivo: {e}")))?;
        } else {
            let _ = fs::remove_file(&tmp);
            return Err(AppError::io(format!("Falha ao renomear arquivo: {first}")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_document_file_names() {
        assert!(validate_document_file_name("receituario-maria-20261230-abc12345.pdf").is_ok());
        assert!(validate_document_file_name("../fora.pdf").is_err());
        assert!(validate_document_file_name("pasta/arquivo.pdf").is_err());
        assert!(validate_document_file_name("arquivo.txt").is_err());
        assert!(validate_document_file_name("a.pdf.exe").is_err());
    }
}
