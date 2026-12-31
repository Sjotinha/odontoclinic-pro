//! Implementação SQLCipher dos dados da Fase 8: configuração CFO da clínica,
//! dados complementares do paciente, exame físico, diagnósticos, anexos CFO e
//! consulta de auditoria de acesso (LGPD).

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use chrono::{DateTime, Utc};
use odontoclinic_application::ports::{
    AuditRecord, ClinicCfoRecord, ClinicalDiagnosisRecord, CfoAnnexRecord, PatientCfoExtraRecord, PhysicalExamRecord,
};
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{parse_iso_utc, to_iso_utc};
use rusqlite::{params, OptionalExtension, Row};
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

fn opt_text(raw: Option<String>) -> Option<String> {
    raw.filter(|s| !s.trim().is_empty())
}

impl SqliteStorage {
    pub(crate) fn load_clinic_cfo(&self) -> AppResult<ClinicCfoRecord> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT entity_type, professional_name, professional_cro_numero, professional_cro_uf, \
                     epao_cro_registration, cnes, rt_name, rt_cro_numero, rt_cro_uf, cfo_json \
                     FROM clinic_settings LIMIT 1",
                    [],
                    |r| {
                        Ok(ClinicCfoRecord {
                            entity_type: r.get::<_, Option<String>>(0)?.unwrap_or_else(|| "PJ".to_string()),
                            professional_name: r.get(1)?,
                            professional_cro_numero: r.get(2)?,
                            professional_cro_uf: r.get(3)?,
                            epao_cro_registration: r.get(4)?,
                            cnes: r.get(5)?,
                            rt_name: r.get(6)?,
                            rt_cro_numero: r.get(7)?,
                            rt_cro_uf: r.get(8)?,
                            cfo_json: r.get::<_, Option<String>>(9)?.unwrap_or_else(|| "{}".to_string()),
                        })
                    },
                )
                .optional()
                .map_err(map_db_err)?;
            Ok(row.unwrap_or(ClinicCfoRecord {
                entity_type: "PJ".into(),
                professional_name: None,
                professional_cro_numero: None,
                professional_cro_uf: None,
                epao_cro_registration: None,
                cnes: None,
                rt_name: None,
                rt_cro_numero: None,
                rt_cro_uf: None,
                cfo_json: "{}".into(),
            }))
        })
    }

    pub(crate) fn save_clinic_cfo(&self, record: &ClinicCfoRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE clinic_settings SET entity_type = ?1, professional_name = ?2, \
                 professional_cro_numero = ?3, professional_cro_uf = ?4, epao_cro_registration = ?5, \
                 cnes = ?6, rt_name = ?7, rt_cro_numero = ?8, rt_cro_uf = ?9, cfo_json = ?10",
                params![
                    record.entity_type,
                    record.professional_name,
                    record.professional_cro_numero,
                    record.professional_cro_uf,
                    record.epao_cro_registration,
                    record.cnes,
                    record.rt_name,
                    record.rt_cro_numero,
                    record.rt_cro_uf,
                    record.cfo_json,
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn load_patient_cfo_extra(&self, patient_id: Uuid) -> AppResult<Option<PatientCfoExtraRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT nome_social, cfo_json FROM patients WHERE id = ?1",
                params![patient_id.to_string()],
                |r| {
                    Ok(PatientCfoExtraRecord {
                        nome_social: r.get(0)?,
                        cfo_json: r.get::<_, Option<String>>(1)?.unwrap_or_else(|| "{}".to_string()),
                    })
                },
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn save_patient_cfo_extra(
        &self,
        patient_id: Uuid,
        record: &PatientCfoExtraRecord,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE patients SET nome_social = ?1, cfo_json = ?2, updated_at = ?3 WHERE id = ?4",
                    params![
                        opt_text(record.nome_social.clone()),
                        record.cfo_json,
                        to_iso_utc(at),
                        patient_id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed == 0 {
                return Err(AppError::not_found("Paciente não encontrado"));
            }
            Ok(())
        })
    }

    // ---- Exame físico ----

    const EXAM_SELECT: &'static str = "SELECT pe.id, pe.patient_id, pe.dentist_id, d.nome, pe.exam_date, pe.biotype, \
        pe.heart_rate_bpm, pe.blood_pressure, pe.ambulation, pe.emotional_state, pe.facial_symmetry, pe.lymph_nodes, \
        pe.extraoral, pe.intraoral, pe.occlusion_angle, pe.anterior_guidance, pe.laterality, pe.occlusal_interferences, \
        pe.dtm, pe.diagnosis, pe.notes, pe.cfo_json, pe.created_by, pe.created_at, pe.updated_at \
        FROM physical_exams pe LEFT JOIN dentists d ON d.id = pe.dentist_id";

    fn map_exam(row: &Row<'_>) -> rusqlite::Result<PhysicalExamRecord> {
        Ok(PhysicalExamRecord {
            id: uuid_or_nil(&row.get::<_, String>(0)?),
            patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
            dentist_id: opt_uuid(row.get(2)?),
            dentist_name: row.get(3)?,
            exam_date: parse_dt(&row.get::<_, String>(4)?),
            biotype: row.get(5)?,
            heart_rate_bpm: row.get(6)?,
            blood_pressure: row.get(7)?,
            ambulation: row.get(8)?,
            emotional_state: row.get(9)?,
            facial_symmetry: row.get(10)?,
            lymph_nodes: row.get(11)?,
            extraoral: row.get(12)?,
            intraoral: row.get(13)?,
            occlusion_angle: row.get(14)?,
            anterior_guidance: row.get(15)?,
            laterality: row.get(16)?,
            occlusal_interferences: row.get(17)?,
            dtm: row.get(18)?,
            diagnosis: row.get::<_, Option<String>>(19)?.unwrap_or_default(),
            notes: row.get(20)?,
            cfo_json: row.get::<_, Option<String>>(21)?.unwrap_or_else(|| "{}".to_string()),
            created_by: opt_uuid(row.get(22)?),
            created_at: parse_dt(&row.get::<_, String>(23)?),
            updated_at: parse_dt(&row.get::<_, String>(24)?),
        })
    }

    pub(crate) fn insert_physical_exam(&self, e: &PhysicalExamRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO physical_exams (id, patient_id, dentist_id, exam_date, biotype, heart_rate_bpm, \
                 blood_pressure, ambulation, emotional_state, facial_symmetry, lymph_nodes, extraoral, intraoral, \
                 occlusion_angle, anterior_guidance, laterality, occlusal_interferences, dtm, diagnosis, notes, \
                 cfo_json, created_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
                params![
                    e.id.to_string(),
                    e.patient_id.to_string(),
                    e.dentist_id.map(|u| u.to_string()),
                    to_iso_utc(e.exam_date),
                    e.biotype,
                    e.heart_rate_bpm,
                    e.blood_pressure,
                    e.ambulation,
                    e.emotional_state,
                    e.facial_symmetry,
                    e.lymph_nodes,
                    e.extraoral,
                    e.intraoral,
                    e.occlusion_angle,
                    e.anterior_guidance,
                    e.laterality,
                    e.occlusal_interferences,
                    e.dtm,
                    e.diagnosis,
                    e.notes,
                    e.cfo_json,
                    e.created_by.map(|u| u.to_string()),
                    to_iso_utc(e.created_at),
                    to_iso_utc(e.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_physical_exam(&self, e: &PhysicalExamRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE physical_exams SET dentist_id = ?1, exam_date = ?2, biotype = ?3, heart_rate_bpm = ?4, \
                     blood_pressure = ?5, ambulation = ?6, emotional_state = ?7, facial_symmetry = ?8, lymph_nodes = ?9, \
                     extraoral = ?10, intraoral = ?11, occlusion_angle = ?12, anterior_guidance = ?13, laterality = ?14, \
                     occlusal_interferences = ?15, dtm = ?16, diagnosis = ?17, notes = ?18, cfo_json = ?19, updated_at = ?20 \
                     WHERE id = ?21",
                    params![
                        e.dentist_id.map(|u| u.to_string()),
                        to_iso_utc(e.exam_date),
                        e.biotype,
                        e.heart_rate_bpm,
                        e.blood_pressure,
                        e.ambulation,
                        e.emotional_state,
                        e.facial_symmetry,
                        e.lymph_nodes,
                        e.extraoral,
                        e.intraoral,
                        e.occlusion_angle,
                        e.anterior_guidance,
                        e.laterality,
                        e.occlusal_interferences,
                        e.dtm,
                        e.diagnosis,
                        e.notes,
                        e.cfo_json,
                        to_iso_utc(e.updated_at),
                        e.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed == 0 {
                return Err(AppError::not_found("Exame físico não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn find_physical_exam_by_id(&self, id: Uuid) -> AppResult<Option<PhysicalExamRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{} WHERE pe.id = ?1", Self::EXAM_SELECT);
            conn.query_row(&sql, params![id.to_string()], Self::map_exam)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn list_physical_exams_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<PhysicalExamRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{} WHERE pe.patient_id = ?1 ORDER BY pe.exam_date DESC, pe.created_at DESC", Self::EXAM_SELECT);
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], Self::map_exam)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    // ---- Diagnósticos clínicos ----

    pub(crate) fn insert_clinical_diagnosis(&self, d: &ClinicalDiagnosisRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO clinical_diagnoses (id, patient_id, physical_exam_id, dentist_id, description, cid, \
                 suspected_lesion, referral_required, created_by, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    d.id.to_string(),
                    d.patient_id.to_string(),
                    d.physical_exam_id.map(|u| u.to_string()),
                    d.dentist_id.map(|u| u.to_string()),
                    d.description,
                    d.cid,
                    d.suspected_lesion as i64,
                    d.referral_required as i64,
                    d.created_by.map(|u| u.to_string()),
                    to_iso_utc(d.created_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_clinical_diagnoses_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<ClinicalDiagnosisRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT cd.id, cd.patient_id, cd.physical_exam_id, cd.dentist_id, cd.description, cd.cid, \
                     cd.suspected_lesion, cd.referral_required, cd.created_by, u.display_name, cd.created_at \
                     FROM clinical_diagnoses cd LEFT JOIN users u ON u.id = cd.created_by \
                     WHERE cd.patient_id = ?1 ORDER BY cd.created_at DESC, cd.rowid DESC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], |row| {
                    Ok(ClinicalDiagnosisRecord {
                        id: uuid_or_nil(&row.get::<_, String>(0)?),
                        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
                        physical_exam_id: opt_uuid(row.get(2)?),
                        dentist_id: opt_uuid(row.get(3)?),
                        description: row.get(4)?,
                        cid: row.get(5)?,
                        suspected_lesion: row.get::<_, i64>(6)? != 0,
                        referral_required: row.get::<_, i64>(7)? != 0,
                        created_by: opt_uuid(row.get(8)?),
                        created_by_name: row.get(9)?,
                        created_at: parse_dt(&row.get::<_, String>(10)?),
                    })
                })
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    // ---- Anexos CFO ----

    const ANNEX_SELECT: &'static str = "SELECT a.id, a.patient_id, COALESCE(NULLIF(TRIM(p.nome_social), ''), p.nome_completo) AS patient_name, a.dentist_id, d.nome, a.annex_type, \
        a.title, a.status, a.payload_json, a.issued_document_id, a.created_by, u.display_name, a.created_at, a.updated_at \
        FROM cfo_annex_records a JOIN patients p ON p.id = a.patient_id \
        LEFT JOIN dentists d ON d.id = a.dentist_id LEFT JOIN users u ON u.id = a.created_by";

    fn map_annex(row: &Row<'_>) -> rusqlite::Result<CfoAnnexRecord> {
        Ok(CfoAnnexRecord {
            id: uuid_or_nil(&row.get::<_, String>(0)?),
            patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
            patient_name: row.get(2)?,
            dentist_id: opt_uuid(row.get(3)?),
            dentist_name: row.get(4)?,
            annex_type: row.get(5)?,
            title: row.get(6)?,
            status: row.get(7)?,
            payload_json: row.get::<_, Option<String>>(8)?.unwrap_or_else(|| "{}".to_string()),
            issued_document_id: opt_uuid(row.get(9)?),
            created_by: opt_uuid(row.get(10)?),
            created_by_name: row.get(11)?,
            created_at: parse_dt(&row.get::<_, String>(12)?),
            updated_at: parse_dt(&row.get::<_, String>(13)?),
        })
    }

    pub(crate) fn insert_cfo_annex(&self, a: &CfoAnnexRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO cfo_annex_records (id, patient_id, dentist_id, annex_type, title, status, payload_json, \
                 issued_document_id, created_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    a.id.to_string(),
                    a.patient_id.to_string(),
                    a.dentist_id.map(|u| u.to_string()),
                    a.annex_type,
                    a.title,
                    a.status,
                    a.payload_json,
                    a.issued_document_id.map(|u| u.to_string()),
                    a.created_by.map(|u| u.to_string()),
                    to_iso_utc(a.created_at),
                    to_iso_utc(a.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_cfo_annex(&self, a: &CfoAnnexRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE cfo_annex_records SET dentist_id = ?1, title = ?2, status = ?3, payload_json = ?4, \
                     issued_document_id = ?5, updated_at = ?6 WHERE id = ?7",
                    params![
                        a.dentist_id.map(|u| u.to_string()),
                        a.title,
                        a.status,
                        a.payload_json,
                        a.issued_document_id.map(|u| u.to_string()),
                        to_iso_utc(a.updated_at),
                        a.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed == 0 {
                return Err(AppError::not_found("Anexo CFO não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn find_cfo_annex_by_id(&self, id: Uuid) -> AppResult<Option<CfoAnnexRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{} WHERE a.id = ?1", Self::ANNEX_SELECT);
            conn.query_row(&sql, params![id.to_string()], Self::map_annex)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn list_cfo_annexes_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<CfoAnnexRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{} WHERE a.patient_id = ?1 ORDER BY a.created_at DESC, a.rowid DESC", Self::ANNEX_SELECT);
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], Self::map_annex)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    // ---- Auditoria de acesso (LGPD) ----

    pub(crate) fn list_audit_by_entity(&self, entity: &str, entity_id: &str, limit: u32) -> AppResult<Vec<AuditRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, timestamp_utc, user_id, user_role, action, entity, entity_id, summary, before_json, after_json \
                     FROM audit_logs WHERE entity = ?1 AND entity_id = ?2 \
                     ORDER BY timestamp_utc DESC, rowid DESC LIMIT ?3",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![entity, entity_id, limit as i64], |row| {
                    Ok(AuditRecord {
                        id: uuid_or_nil(&row.get::<_, String>(0)?),
                        timestamp_utc: parse_dt(&row.get::<_, String>(1)?),
                        user_id: opt_uuid(row.get(2)?),
                        user_role: row.get(3)?,
                        action: row.get(4)?,
                        entity: row.get(5)?,
                        entity_id: row.get(6)?,
                        summary: row.get(7)?,
                        before_json: row.get(8)?,
                        after_json: row.get(9)?,
                    })
                })
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn latest_patient_record_at(&self, patient_id: Uuid) -> AppResult<Option<DateTime<Utc>>> {
        self.with_conn(|conn| {
            let pid = patient_id.to_string();
            let raw: Option<String> = conn
                .query_row(
                    "SELECT MAX(ts) FROM ( \
                       SELECT MAX(created_at) AS ts FROM anamnesis_records WHERE patient_id = ?1 \
                       UNION ALL SELECT MAX(recorded_at) FROM odontogram_entries WHERE patient_id = ?1 \
                       UNION ALL SELECT MAX(created_at) FROM clinical_evolutions WHERE patient_id = ?1 \
                       UNION ALL SELECT MAX(issued_at) FROM issued_documents WHERE patient_id = ?1 \
                       UNION ALL SELECT MAX(created_at) FROM physical_exams WHERE patient_id = ?1 \
                       UNION ALL SELECT MAX(created_at) FROM cfo_annex_records WHERE patient_id = ?1 \
                       UNION ALL SELECT updated_at FROM patients WHERE id = ?1)",
                    params![pid],
                    |r| r.get(0),
                )
                .map_err(map_db_err)?;
            Ok(parse_opt_dt(raw))
        })
    }
}

#[allow(dead_code)]
fn _keep_opt_text_linked() -> Option<String> {
    opt_text(Some("x".into()))
}
