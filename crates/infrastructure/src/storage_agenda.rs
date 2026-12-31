//! Implementação SQLCipher da agenda interativa (Fase 3): agendamentos, histórico
//! append-only e bloqueios de agenda.

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use odontoclinic_application::ports::{
    AppointmentDetailRow, AppointmentHistoryRecord, AppointmentRecord, ScheduleBlockRecord,
};
use odontoclinic_shared::dto::APPOINTMENT_MAX_DURATION_MIN;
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

fn parse_dt(raw: &str) -> chrono::DateTime<chrono::Utc> {
    parse_iso_utc(raw).unwrap_or_else(|_| odontoclinic_shared::time::now_utc())
}

// ---------------------------------------------------------------------------
// Agendamentos
// ---------------------------------------------------------------------------

const APPOINTMENT_SELECT: &str = "SELECT a.id, a.patient_id, a.dentist_id, a.chair_id, a.procedure_id, a.procedure_label, \
    a.start_at, a.duration_min, a.status, a.notes, a.fit_in, a.cancel_reason, a.created_by, a.created_at, a.updated_at, \
    COALESCE(NULLIF(TRIM(p.nome_social), ''), p.nome_completo) AS patient_name, p.whatsapp, p.telefone, \
    (SELECT count(*) FROM patient_alerts al WHERE al.patient_id = p.id AND al.ativo = 1), \
    (SELECT count(*) FROM patient_alerts al WHERE al.patient_id = p.id AND al.ativo = 1 AND al.severidade = 'CRITICO'), \
    d.nome, d.agenda_color, c.name, c.color \
    FROM appointments a \
    JOIN patients p ON p.id = a.patient_id \
    JOIN dentists d ON d.id = a.dentist_id \
    LEFT JOIN chairs c ON c.id = a.chair_id";

const APPOINTMENT_RECORD_COLS: &str = "id, patient_id, dentist_id, chair_id, procedure_id, procedure_label, start_at, duration_min, status, notes, fit_in, cancel_reason, created_by, created_at, updated_at";

fn map_appointment_record(row: &Row<'_>) -> rusqlite::Result<AppointmentRecord> {
    let id: String = row.get(0)?;
    let patient_id: String = row.get(1)?;
    let dentist_id: String = row.get(2)?;
    let chair_id: Option<String> = row.get(3)?;
    let procedure_id: Option<String> = row.get(4)?;
    let start_at: String = row.get(6)?;
    let created_by: Option<String> = row.get(12)?;
    let created_at: String = row.get(13)?;
    let updated_at: String = row.get(14)?;
    Ok(AppointmentRecord {
        id: uuid_or_nil(&id),
        patient_id: uuid_or_nil(&patient_id),
        dentist_id: uuid_or_nil(&dentist_id),
        chair_id: opt_uuid(chair_id),
        procedure_id: opt_uuid(procedure_id),
        procedure_label: row.get(5)?,
        start_at: parse_dt(&start_at),
        duration_min: row.get(7)?,
        status: row.get(8)?,
        notes: row.get(9)?,
        fit_in: row.get::<_, i64>(10)? != 0,
        cancel_reason: row.get(11)?,
        created_by: opt_uuid(created_by),
        created_at: parse_dt(&created_at),
        updated_at: parse_dt(&updated_at),
    })
}

fn map_appointment_detail(row: &Row<'_>) -> rusqlite::Result<AppointmentDetailRow> {
    let record = AppointmentRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        dentist_id: uuid_or_nil(&row.get::<_, String>(2)?),
        chair_id: opt_uuid(row.get(3)?),
        procedure_id: opt_uuid(row.get(4)?),
        procedure_label: row.get(5)?,
        start_at: parse_dt(&row.get::<_, String>(6)?),
        duration_min: row.get(7)?,
        status: row.get(8)?,
        notes: row.get(9)?,
        fit_in: row.get::<_, i64>(10)? != 0,
        cancel_reason: row.get(11)?,
        created_by: opt_uuid(row.get(12)?),
        created_at: parse_dt(&row.get::<_, String>(13)?),
        updated_at: parse_dt(&row.get::<_, String>(14)?),
    };
    Ok(AppointmentDetailRow {
        record,
        patient_name: row.get(15)?,
        patient_whatsapp: row.get(16)?,
        patient_phone: row.get(17)?,
        patient_alert_count: row.get(18)?,
        patient_critical_alerts: row.get(19)?,
        dentist_name: row.get(20)?,
        dentist_color: row.get(21)?,
        chair_name: row.get(22)?,
        chair_color: row.get(23)?,
    })
}

fn map_history(row: &Row<'_>) -> rusqlite::Result<AppointmentHistoryRecord> {
    let id: String = row.get(0)?;
    let appointment_id: String = row.get(1)?;
    let changed_by: Option<String> = row.get(6)?;
    let created_at: String = row.get(8)?;
    Ok(AppointmentHistoryRecord {
        id: uuid_or_nil(&id),
        appointment_id: uuid_or_nil(&appointment_id),
        action: row.get(2)?,
        from_status: row.get(3)?,
        to_status: row.get(4)?,
        summary: row.get(5)?,
        changed_by: opt_uuid(changed_by),
        changed_by_name: row.get(7)?,
        created_at: parse_dt(&created_at),
    })
}

fn map_block(row: &Row<'_>) -> rusqlite::Result<ScheduleBlockRecord> {
    let id: String = row.get(0)?;
    let dentist_id: Option<String> = row.get(1)?;
    let chair_id: Option<String> = row.get(2)?;
    let start_at: String = row.get(4)?;
    let end_at: String = row.get(5)?;
    let recurrence: Option<String> = row.get(6)?;
    let created_by: Option<String> = row.get(8)?;
    let created_at: String = row.get(9)?;
    let updated_at: Option<String> = row.get(10)?;
    let created_dt = parse_dt(&created_at);
    let updated_dt = match updated_at {
        Some(raw) if !raw.trim().is_empty() => parse_dt(&raw),
        _ => created_dt,
    };
    Ok(ScheduleBlockRecord {
        id: uuid_or_nil(&id),
        dentist_id: opt_uuid(dentist_id),
        chair_id: opt_uuid(chair_id),
        title: row.get(3)?,
        start_at: parse_dt(&start_at),
        end_at: parse_dt(&end_at),
        recurrence: match recurrence {
            Some(r) if !r.trim().is_empty() => r,
            _ => "NONE".to_string(),
        },
        notes: row.get(7)?,
        created_by: opt_uuid(created_by),
        created_at: created_dt,
        updated_at: updated_dt,
    })
}

const BLOCK_SELECT: &str = "SELECT id, dentist_id, chair_id, title, start_at, end_at, recurrence, notes, created_by, created_at, updated_at FROM schedule_blocks";

impl SqliteStorage {
    pub(crate) fn list_appointments_overlapping(
        &self,
        from_utc: &str,
        to_utc: &str,
    ) -> AppResult<Vec<AppointmentDetailRow>> {
        let from_dt = parse_iso_utc(from_utc)?;
        // Um agendamento pode começar antes do início do período e ainda sobrepor a janela.
        let earliest = to_iso_utc(from_dt - chrono::Duration::minutes(APPOINTMENT_MAX_DURATION_MIN));
        self.with_conn(|conn| {
            let sql = format!(
                "{APPOINTMENT_SELECT} WHERE a.start_at < ?1 AND a.start_at >= ?2 ORDER BY a.start_at ASC, a.created_at ASC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![to_utc, earliest], map_appointment_detail)
                .map_err(map_db_err)?;
            let mut out = Vec::new();
            for row in rows {
                let detail = row.map_err(map_db_err)?;
                let end = detail.record.start_at
                    + chrono::Duration::minutes(detail.record.duration_min);
                if end > from_dt {
                    out.push(detail);
                }
            }
            Ok(out)
        })
    }

    pub(crate) fn find_appointment_by_id(&self, id: Uuid) -> AppResult<Option<AppointmentRecord>> {
        self.with_conn(|conn| {
            let sql = format!("SELECT {APPOINTMENT_RECORD_COLS} FROM appointments WHERE id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_appointment_record)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn find_appointment_detail_by_id(
        &self,
        id: Uuid,
    ) -> AppResult<Option<AppointmentDetailRow>> {
        self.with_conn(|conn| {
            let sql = format!("{APPOINTMENT_SELECT} WHERE a.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_appointment_detail)
                .optional()
                .map_err(map_db_err)
        })
    }

    /// Faltas consecutivas: conta os `FALTOU` mais recentes até encontrar um `CONCLUIDO`.
    /// Cancelados e agendamentos futuros não interrompem nem somam a sequência.
    pub(crate) fn patient_missed_streak(&self, patient_id: Uuid) -> AppResult<i64> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT status FROM appointments WHERE patient_id = ?1 AND status IN ('FALTOU', 'CONCLUIDO') \
                     ORDER BY start_at DESC, created_at DESC LIMIT 50",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], |row| row.get::<_, String>(0))
                .map_err(map_db_err)?;
            let mut streak = 0i64;
            for status in rows {
                let status = status.map_err(map_db_err)?;
                if status == "FALTOU" {
                    streak += 1;
                } else {
                    break;
                }
            }
            Ok(streak)
        })
    }

    pub(crate) fn save_appointment(
        &self,
        a: &AppointmentRecord,
        history: &AppointmentHistoryRecord,
        is_new: bool,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            if is_new {
                tx.execute(
                    "INSERT INTO appointments (id, patient_id, dentist_id, chair_id, procedure_id, procedure_label, start_at, duration_min, status, notes, fit_in, cancel_reason, created_by, created_at, updated_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                    params![
                        a.id.to_string(),
                        a.patient_id.to_string(),
                        a.dentist_id.to_string(),
                        a.chair_id.map(|u| u.to_string()),
                        a.procedure_id.map(|u| u.to_string()),
                        a.procedure_label,
                        to_iso_utc(a.start_at),
                        a.duration_min,
                        a.status,
                        a.notes,
                        a.fit_in as i64,
                        a.cancel_reason,
                        a.created_by.map(|u| u.to_string()),
                        to_iso_utc(a.created_at),
                        to_iso_utc(a.updated_at),
                    ],
                )
                .map_err(map_db_err)?;
            } else {
                let changed = tx
                    .execute(
                        "UPDATE appointments SET patient_id = ?1, dentist_id = ?2, chair_id = ?3, procedure_id = ?4, procedure_label = ?5, start_at = ?6, duration_min = ?7, status = ?8, notes = ?9, fit_in = ?10, cancel_reason = ?11, updated_at = ?12 WHERE id = ?13",
                        params![
                            a.patient_id.to_string(),
                            a.dentist_id.to_string(),
                            a.chair_id.map(|u| u.to_string()),
                            a.procedure_id.map(|u| u.to_string()),
                            a.procedure_label,
                            to_iso_utc(a.start_at),
                            a.duration_min,
                            a.status,
                            a.notes,
                            a.fit_in as i64,
                            a.cancel_reason,
                            to_iso_utc(a.updated_at),
                            a.id.to_string(),
                        ],
                    )
                    .map_err(map_db_err)?;
                if changed != 1 {
                    return Err(AppError::not_found("Agendamento não encontrado"));
                }
            }
            tx.execute(
                "INSERT INTO appointment_history (id, appointment_id, action, from_status, to_status, summary, changed_by, changed_by_name, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    history.id.to_string(),
                    history.appointment_id.to_string(),
                    history.action,
                    history.from_status,
                    history.to_status,
                    history.summary,
                    history.changed_by.map(|u| u.to_string()),
                    history.changed_by_name,
                    to_iso_utc(history.created_at),
                ],
            )
            .map_err(map_db_err)?;
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_appointment_history(
        &self,
        appointment_id: Uuid,
    ) -> AppResult<Vec<AppointmentHistoryRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, appointment_id, action, from_status, to_status, summary, changed_by, changed_by_name, created_at \
                     FROM appointment_history WHERE appointment_id = ?1 ORDER BY created_at DESC, rowid DESC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![appointment_id.to_string()], map_history)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn list_schedule_blocks_overlapping(
        &self,
        from_utc: &str,
        to_utc: &str,
    ) -> AppResult<Vec<ScheduleBlockRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{BLOCK_SELECT} WHERE end_at > ?1 AND start_at < ?2 ORDER BY start_at ASC, created_at ASC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![from_utc, to_utc], map_block)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_schedule_block_by_id(
        &self,
        id: Uuid,
    ) -> AppResult<Option<ScheduleBlockRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{BLOCK_SELECT} WHERE id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_block)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_schedule_block(&self, b: &ScheduleBlockRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO schedule_blocks (id, dentist_id, chair_id, title, start_at, end_at, recurrence, notes, created_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    b.id.to_string(),
                    b.dentist_id.map(|u| u.to_string()),
                    b.chair_id.map(|u| u.to_string()),
                    b.title,
                    to_iso_utc(b.start_at),
                    to_iso_utc(b.end_at),
                    b.recurrence,
                    b.notes,
                    b.created_by.map(|u| u.to_string()),
                    to_iso_utc(b.created_at),
                    to_iso_utc(b.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_schedule_block(&self, b: &ScheduleBlockRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE schedule_blocks SET dentist_id = ?1, chair_id = ?2, title = ?3, start_at = ?4, end_at = ?5, recurrence = ?6, notes = ?7, updated_at = ?8 WHERE id = ?9",
                    params![
                        b.dentist_id.map(|u| u.to_string()),
                        b.chair_id.map(|u| u.to_string()),
                        b.title,
                        to_iso_utc(b.start_at),
                        to_iso_utc(b.end_at),
                        b.recurrence,
                        b.notes,
                        to_iso_utc(b.updated_at),
                        b.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Bloqueio não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn delete_schedule_block(&self, id: Uuid) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "DELETE FROM schedule_blocks WHERE id = ?1",
                    params![id.to_string()],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Bloqueio não encontrado"));
            }
            Ok(())
        })
    }
}
