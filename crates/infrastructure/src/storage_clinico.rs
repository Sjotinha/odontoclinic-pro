//! Implementação SQLCipher do prontuário (Fase 4): anamnese, odontograma, orçamentos
//! (planos, itens, eventos e aprovação transacional) e evolução clínica.

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use chrono::{DateTime, Utc};
use odontoclinic_application::ports::{
    AnamnesisRecord, BudgetApprovalTx, BudgetEventRecord, BudgetItemRecord, BudgetItemRow, BudgetPlanRecord,
    BudgetRecord, EvolutionRecord, OdontogramDescriptiveRecord, OdontogramEntryRecord, OdontogramFreezeRecord,
    OdontogramLinkRow, PatientAlertRecord,
};
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{parse_iso_utc, to_display_tz, to_iso_utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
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
    raw.filter(|s| !s.trim().is_empty()).and_then(|s| parse_iso_utc(&s).ok())
}

// ---------------------------------------------------------------------------
// Anamnese
// ---------------------------------------------------------------------------

const ANAMNESIS_SELECT: &str = "SELECT a.id, a.patient_id, a.dentist_id, d.nome, a.answers_json, a.blood_pressure, \
    a.chief_complaint, a.observations, a.signed_mode, a.signature_data, a.content_sha256, a.signed_at, \
    a.snapshot_json, a.created_at, a.mode, a.blocks_json, a.inventory_json, a.declaration_json, \
    a.signature_meta_json, a.prefilled_by_patient, a.heart_rate_bpm FROM anamnesis_records a LEFT JOIN dentists d ON d.id = a.dentist_id";

fn map_anamnesis(row: &Row<'_>) -> rusqlite::Result<AnamnesisRecord> {
    Ok(AnamnesisRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        dentist_id: opt_uuid(row.get(2)?),
        dentist_name: row.get(3)?,
        answers_json: row.get(4)?,
        blood_pressure: row.get(5)?,
        chief_complaint: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
        observations: row.get(7)?,
        signed_mode: row.get(8)?,
        signature_data: row.get(9)?,
        content_sha256: row.get(10)?,
        signed_at: parse_opt_dt(row.get(11)?),
        snapshot_json: row.get(12)?,
        created_at: parse_dt(&row.get::<_, String>(13)?),
        mode: row.get::<_, Option<String>>(14)?.unwrap_or_else(|| "COMPLETE".to_string()),
        blocks_json: row.get::<_, Option<String>>(15)?.unwrap_or_else(|| "{}".to_string()),
        inventory_json: row.get::<_, Option<String>>(16)?.unwrap_or_else(|| "{}".to_string()),
        declaration_json: row.get::<_, Option<String>>(17)?.unwrap_or_else(|| "{}".to_string()),
        signature_meta_json: row.get::<_, Option<String>>(18)?.unwrap_or_else(|| "{}".to_string()),
        prefilled_by_patient: row.get::<_, Option<i64>>(19)?.unwrap_or(0) != 0,
        heart_rate_bpm: row.get(20)?,
    })
}

fn insert_alert_tx(conn: &Connection, a: &PatientAlertRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO patient_alerts (id, patient_id, tipo, descricao, severidade, ativo, source, created_by, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            a.id.to_string(),
            a.patient_id.to_string(),
            a.tipo,
            a.descricao,
            a.severidade,
            a.ativo as i64,
            a.source,
            a.created_by.map(|u| u.to_string()),
            to_iso_utc(a.created_at),
            to_iso_utc(a.updated_at),
        ],
    )
    .map_err(map_db_err)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Odontograma
// ---------------------------------------------------------------------------

const ODONTOGRAM_SELECT: &str = "SELECT oe.id, oe.patient_id, oe.dentition, oe.scope, oe.tooth_code, oe.region_code, \
    oe.surface, oe.condition, oe.notes, oe.source_budget_item_id, oe.recorded_by, u.display_name, oe.recorded_at, \
    oe.is_current, oe.superseded_by_id, oe.phase, oe.layer, oe.target_part, oe.material, oe.implant_state, \
    oe.origin, oe.metadata_json, oe.source_evolution_id, oe.entry_kind, oe.amends_entry_id, oe.reason \
    FROM odontogram_entries oe LEFT JOIN users u ON u.id = oe.recorded_by";

fn insert_odontogram_row(conn: &Connection, entry: &OdontogramEntryRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO odontogram_entries (id, patient_id, dentition, scope, tooth_code, region_code, surface, \
         condition, notes, source_budget_item_id, recorded_by, recorded_at, is_current, superseded_by_id, \
         phase, layer, target_part, material, implant_state, origin, metadata_json, source_evolution_id, \
         entry_kind, amends_entry_id, reason) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, NULL, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
        params![
            entry.id.to_string(),
            entry.patient_id.to_string(),
            entry.dentition,
            entry.scope,
            entry.tooth_code,
            entry.region_code,
            entry.surface,
            entry.condition,
            entry.notes,
            entry.source_budget_item_id.map(|u| u.to_string()),
            entry.recorded_by.map(|u| u.to_string()),
            to_iso_utc(entry.recorded_at),
            entry.is_current as i64,
            entry.phase,
            entry.layer,
            entry.target_part,
            entry.material,
            entry.implant_state,
            entry.origin,
            entry.metadata_json,
            entry.source_evolution_id.map(|u| u.to_string()),
            entry.entry_kind,
            entry.amends_entry_id.map(|u| u.to_string()),
            entry.reason,
        ],
    )
    .map_err(map_db_err)?;
    Ok(())
}

fn map_odontogram(row: &Row<'_>) -> rusqlite::Result<OdontogramEntryRecord> {
    Ok(OdontogramEntryRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        dentition: row.get(2)?,
        scope: row.get(3)?,
        tooth_code: row.get(4)?,
        region_code: row.get(5)?,
        surface: row.get(6)?,
        condition: row.get(7)?,
        notes: row.get(8)?,
        source_budget_item_id: opt_uuid(row.get(9)?),
        recorded_by: opt_uuid(row.get(10)?),
        recorded_by_name: row.get(11)?,
        recorded_at: parse_dt(&row.get::<_, String>(12)?),
        is_current: row.get::<_, i64>(13)? != 0,
        superseded_by_id: opt_uuid(row.get(14)?),
        phase: row.get::<_, Option<String>>(15)?.unwrap_or_else(|| "INITIAL".to_string()),
        layer: row.get::<_, Option<String>>(16)?.unwrap_or_else(|| "PRESENCE".to_string()),
        target_part: row.get::<_, Option<String>>(17)?.unwrap_or_else(|| "WHOLE".to_string()),
        material: row.get(18)?,
        implant_state: row.get(19)?,
        origin: row.get::<_, Option<String>>(20)?.unwrap_or_else(|| "CLINIC".to_string()),
        metadata_json: row.get::<_, Option<String>>(21)?.unwrap_or_else(|| "{}".to_string()),
        source_evolution_id: opt_uuid(row.get(22)?),
        entry_kind: row.get::<_, Option<String>>(23)?.unwrap_or_else(|| "BASE".to_string()),
        amends_entry_id: opt_uuid(row.get(24)?),
        reason: row.get(25)?,
    })
}

// ---------------------------------------------------------------------------
// Orçamentos
// ---------------------------------------------------------------------------

const BUDGET_SELECT: &str = "SELECT b.id, b.patient_id, COALESCE(NULLIF(TRIM(p.nome_social), ''), p.nome_completo) AS patient_name, b.dentist_id, d.nome, b.price_table_id, pt.name, \
    b.title, b.code_seq, b.code, b.status, b.global_discount_type, b.global_discount_value, b.notes, b.valid_until, \
    b.approved_plan_id, b.approved_total_cents, b.approved_items_count, b.decision_notes, b.approved_by, \
    au.display_name, b.approved_at, b.sent_at, b.created_by, b.created_at, b.updated_at \
    FROM budgets b JOIN patients p ON p.id = b.patient_id JOIN dentists d ON d.id = b.dentist_id \
    JOIN price_tables pt ON pt.id = b.price_table_id LEFT JOIN users au ON au.id = b.approved_by";

fn map_budget(row: &Row<'_>) -> rusqlite::Result<BudgetRecord> {
    Ok(BudgetRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        patient_name: row.get(2)?,
        dentist_id: uuid_or_nil(&row.get::<_, String>(3)?),
        dentist_name: row.get(4)?,
        price_table_id: uuid_or_nil(&row.get::<_, String>(5)?),
        price_table_name: row.get(6)?,
        title: row.get(7)?,
        code_seq: row.get(8)?,
        code: row.get(9)?,
        status: row.get(10)?,
        global_discount_type: row.get(11)?,
        global_discount_value: row.get(12)?,
        notes: row.get(13)?,
        valid_until: row.get(14)?,
        approved_plan_id: opt_uuid(row.get(15)?),
        approved_total_cents: row.get(16)?,
        approved_items_count: row.get(17)?,
        decision_notes: row.get(18)?,
        approved_by: opt_uuid(row.get(19)?),
        approved_by_name: row.get(20)?,
        approved_at: parse_opt_dt(row.get(21)?),
        sent_at: parse_opt_dt(row.get(22)?),
        created_by: opt_uuid(row.get(23)?),
        created_at: parse_dt(&row.get::<_, String>(24)?),
        updated_at: parse_dt(&row.get::<_, String>(25)?),
    })
}

const PLAN_SELECT: &str = "SELECT id, budget_id, name, is_selected, subtotal_cents, discount_type, discount_value, \
    discount_cents, total_cents, installment_count, sort_order, created_at FROM budget_plans";

fn map_plan(row: &Row<'_>) -> rusqlite::Result<BudgetPlanRecord> {
    Ok(BudgetPlanRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        budget_id: uuid_or_nil(&row.get::<_, String>(1)?),
        name: row.get(2)?,
        is_selected: row.get::<_, i64>(3)? != 0,
        subtotal_cents: row.get(4)?,
        discount_type: row.get(5)?,
        discount_value: row.get(6)?,
        discount_cents: row.get(7)?,
        total_cents: row.get(8)?,
        installment_count: row.get(9)?,
        sort_order: row.get(10)?,
        created_at: parse_dt(&row.get::<_, String>(11)?),
    })
}

const ITEM_SELECT: &str = "SELECT bi.id, bi.plan_id, bi.procedure_id, bi.procedure_name_snapshot, bi.tooth_scope, \
    bi.tooth_code, bi.surfaces_json, bi.unit_price_cents_snapshot, bi.discount_cents, bi.lab_cost_cents_snapshot, \
    bi.dentist_id, bi.execution_status, bi.approval_status, bi.completed_at, bi.odontogram_entry_id, bi.sort_order, \
    bi.notes, bi.approval_updated_at, bi.created_at, bp.budget_id, pr.code, pr.category, d.nome, oe.condition \
    FROM budget_items bi JOIN budget_plans bp ON bp.id = bi.plan_id \
    LEFT JOIN procedures pr ON pr.id = bi.procedure_id LEFT JOIN dentists d ON d.id = bi.dentist_id \
    LEFT JOIN odontogram_entries oe ON oe.id = bi.odontogram_entry_id";

fn map_item_row(row: &Row<'_>) -> rusqlite::Result<BudgetItemRow> {
    Ok(BudgetItemRow {
        record: BudgetItemRecord {
            id: uuid_or_nil(&row.get::<_, String>(0)?),
            plan_id: uuid_or_nil(&row.get::<_, String>(1)?),
            procedure_id: opt_uuid(row.get(2)?),
            procedure_name_snapshot: row.get(3)?,
            tooth_scope: row.get(4)?,
            tooth_code: row.get(5)?,
            surfaces_json: row.get(6)?,
            unit_price_cents_snapshot: row.get(7)?,
            discount_cents: row.get(8)?,
            lab_cost_cents_snapshot: row.get(9)?,
            dentist_id: uuid_or_nil(&row.get::<_, String>(10)?),
            execution_status: row.get(11)?,
            approval_status: row.get(12)?,
            completed_at: parse_opt_dt(row.get(13)?),
            odontogram_entry_id: opt_uuid(row.get(14)?),
            sort_order: row.get(15)?,
            notes: row.get(16)?,
            approval_updated_at: parse_opt_dt(row.get(17)?),
            created_at: parse_dt(&row.get::<_, String>(18)?),
        },
        budget_id: uuid_or_nil(&row.get::<_, String>(19)?),
        procedure_code: row.get(20)?,
        category: row.get(21)?,
        dentist_name: row.get(22)?,
        odontogram_condition: row.get(23)?,
    })
}

fn map_event(row: &Row<'_>) -> rusqlite::Result<BudgetEventRecord> {
    Ok(BudgetEventRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        budget_id: uuid_or_nil(&row.get::<_, String>(1)?),
        action: row.get(2)?,
        summary: row.get(3)?,
        user_id: opt_uuid(row.get(4)?),
        user_name: row.get(5)?,
        created_at: parse_dt(&row.get::<_, String>(6)?),
    })
}

fn insert_event_tx(conn: &Connection, event: &BudgetEventRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO budget_events (id, budget_id, action, summary, user_id, user_name, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            event.id.to_string(),
            event.budget_id.to_string(),
            event.action,
            event.summary,
            event.user_id.map(|u| u.to_string()),
            event.user_name,
            to_iso_utc(event.created_at),
        ],
    )
    .map_err(map_db_err)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Evolução clínica
// ---------------------------------------------------------------------------

const EVOLUTION_SELECT: &str = "SELECT e.id, e.patient_id, e.dentist_id, d.nome, e.appointment_id, e.tooth_scope, \
    e.description, e.materials_used, e.parent_evolution_id, e.locked_after_at, e.created_by, e.created_by_name, \
    e.created_at, e.updated_at, e.tooth_region, e.procedures_performed, e.intercurrences, e.guidance, \
    e.exams_requested, e.justified_absence, e.unjustified_absence, e.patient_signature_mode, \
    e.patient_signature_data, e.patient_signer_type, e.assistant_visto, e.retification_reason, e.materials_json \
    FROM clinical_evolutions e LEFT JOIN dentists d ON d.id = e.dentist_id";

fn map_evolution(row: &Row<'_>) -> rusqlite::Result<EvolutionRecord> {
    Ok(EvolutionRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        dentist_id: uuid_or_nil(&row.get::<_, String>(2)?),
        dentist_name: row.get(3)?,
        appointment_id: opt_uuid(row.get(4)?),
        tooth_scope: row.get(5)?,
        description: row.get(6)?,
        materials_used: row.get(7)?,
        parent_evolution_id: opt_uuid(row.get(8)?),
        locked_after_at: parse_dt(&row.get::<_, String>(9)?),
        created_by: opt_uuid(row.get(10)?),
        created_by_name: row.get::<_, Option<String>>(11)?.unwrap_or_default(),
        created_at: parse_dt(&row.get::<_, String>(12)?),
        updated_at: parse_dt(&row.get::<_, String>(13)?),
        tooth_region: row.get(14)?,
        procedures_performed: row.get(15)?,
        intercurrences: row.get(16)?,
        guidance: row.get(17)?,
        exams_requested: row.get(18)?,
        justified_absence: row.get::<_, Option<i64>>(19)?.unwrap_or(0) != 0,
        unjustified_absence: row.get::<_, Option<i64>>(20)?.unwrap_or(0) != 0,
        patient_signature_mode: row.get::<_, Option<String>>(21)?.unwrap_or_else(|| "NONE".to_string()),
        patient_signature_data: row.get(22)?,
        patient_signer_type: row.get::<_, Option<String>>(23)?.unwrap_or_else(|| "PATIENT".to_string()),
        assistant_visto: row.get(24)?,
        retification_reason: row.get(25)?,
        materials_json: row.get(26)?,
    })
}

fn map_evolution_write_err(e: rusqlite::Error) -> AppError {
    let text = e.to_string().to_lowercase();
    if text.contains("travado") || text.contains("imut") || text.contains("adendo") || text.contains("24h") {
        return AppError::conflict("Registro de evolução bloqueado; registre um adendo");
    }
    map_db_err(e)
}

// ---------------------------------------------------------------------------
// Métodos inerentes (chamados pelo encaminhamento de StoragePort em storage.rs)
// ---------------------------------------------------------------------------

impl SqliteStorage {
    // ---- Anamnese ----

    pub(crate) fn insert_anamnesis_with_alerts(
        &self,
        record: &AnamnesisRecord,
        alerts: &[PatientAlertRecord],
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            tx.execute(
                "INSERT INTO anamnesis_records (id, patient_id, dentist_id, answers_json, blood_pressure, chief_complaint, \
                 observations, signed_mode, signature_data, content_sha256, signed_at, snapshot_json, created_at, \
                 mode, blocks_json, inventory_json, declaration_json, signature_meta_json, prefilled_by_patient, heart_rate_bpm) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                params![
                    record.id.to_string(),
                    record.patient_id.to_string(),
                    record.dentist_id.map(|u| u.to_string()),
                    record.answers_json,
                    record.blood_pressure,
                    record.chief_complaint,
                    record.observations,
                    record.signed_mode,
                    record.signature_data,
                    record.content_sha256,
                    record.signed_at.map(to_iso_utc),
                    record.snapshot_json,
                    to_iso_utc(record.created_at),
                    record.mode,
                    record.blocks_json,
                    record.inventory_json,
                    record.declaration_json,
                    record.signature_meta_json,
                    record.prefilled_by_patient as i64,
                    record.heart_rate_bpm,
                ],
            )
            .map_err(map_db_err)?;
            // Sincronização seletiva: mantém ativos os alertas gerados pela anamnese cuja
            // descrição/tipo continuam presentes na versão nova, desativa apenas os removidos
            // e insere somente os novos (evita trocar o id do alerta a cada salvamento).
            let now_iso = to_iso_utc(record.created_at);
            let mut existing_stmt = tx
                .prepare(
                    "SELECT id, tipo, descricao FROM patient_alerts \
                     WHERE patient_id = ?1 AND source = 'ANAMNESE' AND ativo = 1",
                )
                .map_err(map_db_err)?;
            let existing: Vec<(String, String, String)> = existing_stmt
                .query_map(params![record.patient_id.to_string()], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .map_err(map_db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_db_err)?;
            drop(existing_stmt);

            let mut kept: Vec<(String, String)> = Vec::new();
            let mut new_alerts: Vec<&PatientAlertRecord> = Vec::new();
            for alert in alerts {
                let key = (
                    alert.tipo.trim().to_string(),
                    alert.descricao.trim().to_string(),
                );
                if kept.contains(&key) {
                    continue;
                }
                let matched = existing
                    .iter()
                    .find(|(_, tipo, desc)| tipo.trim() == key.0 && desc.trim() == key.1);
                if let Some((existing_id, _, _)) = matched {
                    kept.push(key);
                    tx.execute(
                        "UPDATE patient_alerts SET severidade = ?1, updated_at = ?2 WHERE id = ?3",
                        params![alert.severidade.as_str(), now_iso.as_str(), existing_id.as_str()],
                    )
                    .map_err(map_db_err)?;
                } else {
                    new_alerts.push(alert);
                    kept.push(key);
                }
            }
            for (id, tipo, desc) in &existing {
                let still_present = alerts.iter().any(|a| {
                    a.tipo.trim() == tipo.trim() && a.descricao.trim() == desc.trim()
                });
                if !still_present {
                    tx.execute(
                        "UPDATE patient_alerts SET ativo = 0, updated_at = ?1 WHERE id = ?2",
                        params![now_iso.as_str(), id.as_str()],
                    )
                    .map_err(map_db_err)?;
                }
            }
            for alert in new_alerts {
                insert_alert_tx(&tx, alert)?;
            }
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_anamnesis_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<AnamnesisRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{ANAMNESIS_SELECT} WHERE a.patient_id = ?1 ORDER BY a.created_at DESC, a.rowid DESC");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], map_anamnesis)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_anamnesis_by_id(&self, id: Uuid) -> AppResult<Option<AnamnesisRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{ANAMNESIS_SELECT} WHERE a.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_anamnesis)
                .optional()
                .map_err(map_db_err)
        })
    }

    // ---- Odontograma ----

    pub(crate) fn list_odontogram_entries(&self, patient_id: Uuid) -> AppResult<Vec<OdontogramEntryRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{ODONTOGRAM_SELECT} WHERE oe.patient_id = ?1 \
                 ORDER BY COALESCE(oe.tooth_code, ''), COALESCE(oe.surface, 'WHOLE'), oe.recorded_at DESC, oe.rowid DESC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], map_odontogram)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn list_odontogram_links(&self, patient_id: Uuid) -> AppResult<Vec<OdontogramLinkRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT oe.id, bi.id, b.id, b.code, b.title, bp.name, bi.procedure_name_snapshot, bi.tooth_code, \
                     oe.surface, bi.approval_status, bi.execution_status \
                     FROM odontogram_entries oe \
                     JOIN budget_items bi ON (bi.odontogram_entry_id = oe.id OR bi.id = oe.source_budget_item_id) \
                     JOIN budget_plans bp ON bp.id = bi.plan_id JOIN budgets b ON b.id = bp.budget_id \
                     WHERE oe.patient_id = ?1 ORDER BY b.created_at DESC, bi.sort_order ASC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], |row| {
                    Ok(OdontogramLinkRow {
                        entry_id: uuid_or_nil(&row.get::<_, String>(0)?),
                        item_id: uuid_or_nil(&row.get::<_, String>(1)?),
                        budget_id: uuid_or_nil(&row.get::<_, String>(2)?),
                        budget_code: row.get(3)?,
                        budget_title: row.get(4)?,
                        plan_name: row.get(5)?,
                        procedure_name: row.get(6)?,
                        tooth_code: row.get(7)?,
                        surface: row.get(8)?,
                        approval_status: row.get(9)?,
                        execution_status: row.get(10)?,
                    })
                })
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn insert_odontogram_entry_superseding(&self, entry: &OdontogramEntryRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            let current: Vec<(String, String)> = {
                let mut stmt = tx
                    .prepare(
                        "SELECT id, condition FROM odontogram_entries \
                         WHERE patient_id = ?1 AND COALESCE(tooth_code, '') = ?2 \
                           AND phase = ?3 AND layer = ?4 AND target_part = ?5 AND is_current = 1",
                    )
                    .map_err(map_db_err)?;
                let rows = stmt
                    .query_map(
                        params![
                            entry.patient_id.to_string(),
                            entry.tooth_code.clone().unwrap_or_default(),
                            entry.phase,
                            entry.layer,
                            entry.target_part
                        ],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                    )
                    .map_err(map_db_err)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)?
            };
            if current.iter().any(|(_, condition)| condition == &entry.condition) {
                return Err(AppError::conflict(
                    "Já existe um registro atual com esta condição para este dente/face",
                ));
            }
            // Insere o novo registro antes de referenciá-lo em `superseded_by_id` (FK).
            insert_odontogram_row(&tx, entry)?;
            for (old_id, _) in &current {
                tx.execute(
                    "UPDATE odontogram_entries SET is_current = 0, superseded_by_id = ?1 WHERE id = ?2",
                    params![entry.id.to_string(), old_id],
                )
                .map_err(map_db_err)?;
            }
            if let Some(item_id) = entry.source_budget_item_id {
                tx.execute(
                    "UPDATE budget_items SET odontogram_entry_id = COALESCE(odontogram_entry_id, ?1) WHERE id = ?2",
                    params![entry.id.to_string(), item_id.to_string()],
                )
                .map_err(map_db_err)?;
            }
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    // ---- Orçamentos ----

    pub(crate) fn list_budgets(&self, patient_id: Option<Uuid>, status: Option<&str>) -> AppResult<Vec<BudgetRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{BUDGET_SELECT} WHERE (?1 IS NULL OR b.patient_id = ?1) AND (?2 IS NULL OR b.status = ?2) \
                 ORDER BY b.created_at DESC, b.rowid DESC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(
                    params![patient_id.map(|u| u.to_string()), status],
                    map_budget,
                )
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_budget_by_id(&self, id: Uuid) -> AppResult<Option<BudgetRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{BUDGET_SELECT} WHERE b.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_budget)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_budget(&self, budget: &BudgetRecord) -> AppResult<(i64, String)> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            let seq: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(code_seq), 0) + 1 FROM budgets WHERE patient_id = ?1",
                    params![budget.patient_id.to_string()],
                    |r| r.get(0),
                )
                .map_err(map_db_err)?;
            let year = to_display_tz(budget.created_at).format("%Y").to_string();
            let mut n: i64 = tx
                .query_row("SELECT count(*) + 1 FROM budgets", [], |r| r.get(0))
                .map_err(map_db_err)?;
            let code = loop {
                let candidate = format!("ORC-{year}-{n:04}");
                let exists: i64 = tx
                    .query_row(
                        "SELECT count(*) FROM budgets WHERE code = ?1",
                        params![candidate],
                        |r| r.get(0),
                    )
                    .map_err(map_db_err)?;
                if exists == 0 {
                    break candidate;
                }
                n += 1;
            };
            tx.execute(
                "INSERT INTO budgets (id, patient_id, dentist_id, price_table_id, title, code_seq, code, status, \
                 global_discount_type, global_discount_value, notes, valid_until, created_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    budget.id.to_string(),
                    budget.patient_id.to_string(),
                    budget.dentist_id.to_string(),
                    budget.price_table_id.to_string(),
                    budget.title,
                    seq,
                    code,
                    budget.status,
                    budget.global_discount_type,
                    budget.global_discount_value,
                    budget.notes,
                    budget.valid_until,
                    budget.created_by.map(|u| u.to_string()),
                    to_iso_utc(budget.created_at),
                    to_iso_utc(budget.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            tx.commit().map_err(map_db_err)?;
            Ok((seq, code))
        })
    }

    pub(crate) fn update_budget_editable(&self, budget: &BudgetRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE budgets SET dentist_id = ?1, title = ?2, global_discount_type = ?3, \
                     global_discount_value = ?4, notes = ?5, valid_until = ?6, updated_at = ?7 \
                     WHERE id = ?8 AND status = 'RASCUNHO'",
                    params![
                        budget.dentist_id.to_string(),
                        budget.title,
                        budget.global_discount_type,
                        budget.global_discount_value,
                        budget.notes,
                        budget.valid_until,
                        to_iso_utc(budget.updated_at),
                        budget.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento foi alterado ou não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn update_budget_status(&self, budget: &BudgetRecord, expected_status: &str) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE budgets SET status = ?1, decision_notes = ?2, sent_at = ?3, updated_at = ?4 \
                     WHERE id = ?5 AND status = ?6",
                    params![
                        budget.status,
                        budget.decision_notes,
                        budget.sent_at.map(to_iso_utc),
                        to_iso_utc(budget.updated_at),
                        budget.id.to_string(),
                        expected_status,
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O status do orçamento foi alterado por outra operação; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn list_budget_plans(&self, budget_id: Uuid) -> AppResult<Vec<BudgetPlanRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PLAN_SELECT} WHERE budget_id = ?1 ORDER BY sort_order ASC, created_at ASC, rowid ASC");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![budget_id.to_string()], map_plan)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_budget_plan_by_id(&self, id: Uuid) -> AppResult<Option<BudgetPlanRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PLAN_SELECT} WHERE id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_plan)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_budget_plan(&self, plan: &BudgetPlanRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                "INSERT INTO budget_plans (id, budget_id, name, is_selected, subtotal_cents, discount_type, discount_value, \
                 discount_cents, total_cents, installment_count, sort_order, created_at) \
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12 \
                 WHERE EXISTS (SELECT 1 FROM budgets WHERE id = ?2 AND status = 'RASCUNHO')",
                params![
                    plan.id.to_string(),
                    plan.budget_id.to_string(),
                    plan.name,
                    plan.is_selected as i64,
                    plan.subtotal_cents,
                    plan.discount_type,
                    plan.discount_value,
                    plan.discount_cents,
                    plan.total_cents,
                    plan.installment_count,
                    plan.sort_order,
                    to_iso_utc(plan.created_at),
                ],
            )
            .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn update_budget_plan(&self, plan: &BudgetPlanRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE budget_plans SET name = ?1, is_selected = ?2, subtotal_cents = ?3, discount_type = ?4, \
                     discount_value = ?5, discount_cents = ?6, total_cents = ?7, installment_count = ?8, \
                     sort_order = ?9 WHERE id = ?10 \
                     AND budget_id IN (SELECT id FROM budgets WHERE status = 'RASCUNHO')",
                    params![
                        plan.name,
                        plan.is_selected as i64,
                        plan.subtotal_cents,
                        plan.discount_type,
                        plan.discount_value,
                        plan.discount_cents,
                        plan.total_cents,
                        plan.installment_count,
                        plan.sort_order,
                        plan.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn delete_budget_plan(&self, id: Uuid) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "DELETE FROM budget_plans WHERE id = ?1 \
                     AND budget_id IN (SELECT id FROM budgets WHERE status = 'RASCUNHO')",
                    params![id.to_string()],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn set_selected_budget_plan(&self, budget_id: Uuid, plan_id: Uuid, at: DateTime<Utc>) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            let exists: i64 = tx
                .query_row(
                    "SELECT count(*) FROM budget_plans WHERE budget_id = ?1 AND id = ?2",
                    params![budget_id.to_string(), plan_id.to_string()],
                    |r| r.get(0),
                )
                .map_err(map_db_err)?;
            if exists == 0 {
                return Err(AppError::not_found("Plano do orçamento não encontrado"));
            }
            let budget_changed = tx
                .execute(
                    "UPDATE budgets SET updated_at = ?1 WHERE id = ?2 AND status = 'RASCUNHO'",
                    params![to_iso_utc(at), budget_id.to_string()],
                )
                .map_err(map_db_err)?;
            if budget_changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            tx.execute(
                "UPDATE budget_plans SET is_selected = CASE WHEN id = ?1 THEN 1 ELSE 0 END WHERE budget_id = ?2",
                params![plan_id.to_string(), budget_id.to_string()],
            )
            .map_err(map_db_err)?;
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_budget_items_by_plan(&self, plan_id: Uuid) -> AppResult<Vec<BudgetItemRow>> {
        self.with_conn(|conn| {
            let sql = format!("{ITEM_SELECT} WHERE bi.plan_id = ?1 ORDER BY bi.sort_order ASC, bi.created_at ASC, bi.rowid ASC");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![plan_id.to_string()], map_item_row)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn list_budget_items_by_budget(&self, budget_id: Uuid) -> AppResult<Vec<BudgetItemRow>> {
        self.with_conn(|conn| {
            let sql = format!("{ITEM_SELECT} WHERE bp.budget_id = ?1 ORDER BY bp.sort_order ASC, bi.sort_order ASC, bi.created_at ASC, bi.rowid ASC");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![budget_id.to_string()], map_item_row)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_budget_item_detail(&self, id: Uuid) -> AppResult<Option<BudgetItemRow>> {
        self.with_conn(|conn| {
            let sql = format!("{ITEM_SELECT} WHERE bi.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_item_row)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_budget_item(&self, item: &BudgetItemRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                "INSERT INTO budget_items (id, plan_id, procedure_id, procedure_name_snapshot, tooth_scope, tooth_code, \
                 surfaces_json, unit_price_cents_snapshot, discount_cents, lab_cost_cents_snapshot, dentist_id, \
                 execution_status, approval_status, completed_at, odontogram_entry_id, sort_order, notes, \
                 approval_updated_at, created_at) \
                 SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19 \
                 WHERE EXISTS (SELECT 1 FROM budget_plans bp JOIN budgets b ON b.id = bp.budget_id \
                               WHERE bp.id = ?2 AND b.status = 'RASCUNHO')",
                params![
                    item.id.to_string(),
                    item.plan_id.to_string(),
                    item.procedure_id.map(|u| u.to_string()),
                    item.procedure_name_snapshot,
                    item.tooth_scope,
                    item.tooth_code,
                    item.surfaces_json,
                    item.unit_price_cents_snapshot,
                    item.discount_cents,
                    item.lab_cost_cents_snapshot,
                    item.dentist_id.to_string(),
                    item.execution_status,
                    item.approval_status,
                    item.completed_at.map(to_iso_utc),
                    item.odontogram_entry_id.map(|u| u.to_string()),
                    item.sort_order,
                    item.notes,
                    item.approval_updated_at.map(to_iso_utc),
                    to_iso_utc(item.created_at),
                ],
            )
            .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn update_budget_item(&self, item: &BudgetItemRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE budget_items SET procedure_id = ?1, procedure_name_snapshot = ?2, tooth_scope = ?3, \
                     tooth_code = ?4, surfaces_json = ?5, unit_price_cents_snapshot = ?6, discount_cents = ?7, \
                     lab_cost_cents_snapshot = ?8, dentist_id = ?9, sort_order = ?10, notes = ?11 WHERE id = ?12 \
                     AND plan_id IN (SELECT bp.id FROM budget_plans bp JOIN budgets b ON b.id = bp.budget_id \
                                     WHERE b.status = 'RASCUNHO')",
                    params![
                        item.procedure_id.map(|u| u.to_string()),
                        item.procedure_name_snapshot,
                        item.tooth_scope,
                        item.tooth_code,
                        item.surfaces_json,
                        item.unit_price_cents_snapshot,
                        item.discount_cents,
                        item.lab_cost_cents_snapshot,
                        item.dentist_id.to_string(),
                        item.sort_order,
                        item.notes,
                        item.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn delete_budget_item(&self, id: Uuid) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "DELETE FROM budget_items WHERE id = ?1 \
                     AND plan_id IN (SELECT bp.id FROM budget_plans bp JOIN budgets b ON b.id = bp.budget_id \
                                     WHERE b.status = 'RASCUNHO')",
                    params![id.to_string()],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais em rascunho; recarregue e tente novamente",
                ));
            }
            Ok(())
        })
    }

    pub(crate) fn update_budget_item_execution(
        &self,
        id: Uuid,
        execution_status: &str,
        completed_at: Option<DateTime<Utc>>,
        at: DateTime<Utc>,
        event: &BudgetEventRecord,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            let changed = tx
                .execute(
                    "UPDATE budget_items SET execution_status = ?1, completed_at = ?2 WHERE id = ?3",
                    params![
                        execution_status,
                        completed_at.map(to_iso_utc),
                        id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Item do orçamento não encontrado"));
            }
            tx.execute(
                "UPDATE budgets SET updated_at = ?1 WHERE id = (SELECT bp.budget_id FROM budget_plans bp \
                 JOIN budget_items bi ON bi.plan_id = bp.id WHERE bi.id = ?2)",
                params![to_iso_utc(at), id.to_string()],
            )
            .map_err(map_db_err)?;
            insert_event_tx(&tx, event)?;
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn insert_budget_event(&self, event: &BudgetEventRecord) -> AppResult<()> {
        self.with_conn(|conn| insert_event_tx(conn, event))
    }

    pub(crate) fn list_budget_events(&self, budget_id: Uuid) -> AppResult<Vec<BudgetEventRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, budget_id, action, summary, user_id, user_name, created_at FROM budget_events \
                     WHERE budget_id = ?1 ORDER BY created_at ASC, rowid ASC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![budget_id.to_string()], map_event)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn approve_budget_tx(&self, approval: &BudgetApprovalTx) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            let changed = tx
                .execute(
                    "UPDATE budgets SET status = ?1, approved_plan_id = ?2, approved_total_cents = ?3, \
                     approved_items_count = ?4, decision_notes = ?5, approved_by = ?6, approved_at = ?7, \
                     updated_at = ?8 WHERE id = ?9 AND status = 'ENVIADO'",
                    params![
                        approval.status,
                        approval.approved_plan_id.to_string(),
                        approval.approved_total_cents,
                        approval.approved_items_count,
                        approval.decision_notes,
                        approval.approved_by.map(|u| u.to_string()),
                        to_iso_utc(approval.approved_at),
                        to_iso_utc(approval.updated_at),
                        approval.budget_id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::conflict(
                    "O orçamento não está mais aguardando aprovação (foi alterado por outra operação); recarregue e tente novamente",
                ));
            }
            tx.execute(
                "UPDATE budget_plans SET is_selected = CASE WHEN id = ?1 THEN 1 ELSE 0 END WHERE budget_id = ?2",
                params![approval.approved_plan_id.to_string(), approval.budget_id.to_string()],
            )
            .map_err(map_db_err)?;
            for (item_id, status) in &approval.items {
                let updated = tx
                    .execute(
                        "UPDATE budget_items SET approval_status = ?1, approval_updated_at = ?2 \
                         WHERE id = ?3 AND plan_id IN (SELECT id FROM budget_plans WHERE budget_id = ?4)",
                        params![
                            status,
                            to_iso_utc(approval.approved_at),
                            item_id.to_string(),
                            approval.budget_id.to_string(),
                        ],
                    )
                    .map_err(map_db_err)?;
                if updated != 1 {
                    return Err(AppError::conflict(
                        "Os itens do orçamento mudaram durante a aprovação; recarregue e tente novamente",
                    ));
                }
            }
            insert_event_tx(&tx, &approval.event)?;
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    // ---- Evolução clínica ----

    pub(crate) fn insert_evolution(&self, e: &EvolutionRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO clinical_evolutions (id, patient_id, dentist_id, appointment_id, tooth_scope, description, \
                 materials_used, parent_evolution_id, locked_after_at, created_by, created_by_name, created_at, updated_at, \
                 tooth_region, procedures_performed, intercurrences, guidance, exams_requested, justified_absence, \
                 unjustified_absence, patient_signature_mode, patient_signature_data, patient_signer_type, \
                 assistant_visto, retification_reason, materials_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)",
                params![
                    e.id.to_string(),
                    e.patient_id.to_string(),
                    e.dentist_id.to_string(),
                    e.appointment_id.map(|u| u.to_string()),
                    e.tooth_scope,
                    e.description,
                    e.materials_used,
                    e.parent_evolution_id.map(|u| u.to_string()),
                    to_iso_utc(e.locked_after_at),
                    e.created_by.map(|u| u.to_string()),
                    e.created_by_name,
                    to_iso_utc(e.created_at),
                    to_iso_utc(e.updated_at),
                    e.tooth_region,
                    e.procedures_performed,
                    e.intercurrences,
                    e.guidance,
                    e.exams_requested,
                    e.justified_absence as i64,
                    e.unjustified_absence as i64,
                    e.patient_signature_mode,
                    e.patient_signature_data,
                    e.patient_signer_type,
                    e.assistant_visto,
                    e.retification_reason,
                    e.materials_json,
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_evolution(&self, e: &EvolutionRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE clinical_evolutions SET tooth_scope = ?1, description = ?2, materials_used = ?3, \
                     updated_at = ?4, tooth_region = ?6, procedures_performed = ?7, intercurrences = ?8, \
                     guidance = ?9, exams_requested = ?10, assistant_visto = ?11, materials_json = ?12 WHERE id = ?5",
                    params![
                        e.tooth_scope,
                        e.description,
                        e.materials_used,
                        to_iso_utc(e.updated_at),
                        e.id.to_string(),
                        e.tooth_region,
                        e.procedures_performed,
                        e.intercurrences,
                        e.guidance,
                        e.exams_requested,
                        e.assistant_visto,
                        e.materials_json,
                    ],
                )
                .map_err(map_evolution_write_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Evolução clínica não encontrada"));
            }
            Ok(())
        })
    }

    pub(crate) fn find_evolution_by_id(&self, id: Uuid) -> AppResult<Option<EvolutionRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{EVOLUTION_SELECT} WHERE e.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_evolution)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn list_evolutions_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<EvolutionRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{EVOLUTION_SELECT} WHERE e.patient_id = ?1 ORDER BY e.created_at DESC, e.rowid DESC");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![patient_id.to_string()], map_evolution)
                .map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }
}

// ---------------------------------------------------------------------------
// Fase 8: odontograma em camadas, congelamento e descritivo
// ---------------------------------------------------------------------------

impl SqliteStorage {
    pub(crate) fn insert_odontogram_entry_layered(&self, entry: &OdontogramEntryRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            insert_odontogram_row(&tx, entry)?;
            if let Some(item_id) = entry.source_budget_item_id {
                tx.execute(
                    "UPDATE budget_items SET odontogram_entry_id = COALESCE(odontogram_entry_id, ?1) WHERE id = ?2",
                    params![entry.id.to_string(), item_id.to_string()],
                )
                .map_err(map_db_err)?;
            }
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn find_odontogram_entry_by_id(&self, id: Uuid) -> AppResult<Option<OdontogramEntryRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{ODONTOGRAM_SELECT} WHERE oe.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_odontogram)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn find_odontogram_freeze(&self, patient_id: Uuid) -> AppResult<Option<OdontogramFreezeRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT f.patient_id, f.frozen_at, f.frozen_by, u.display_name, f.content_sha256, f.snapshot_json \
                 FROM odontogram_freezes f LEFT JOIN users u ON u.id = f.frozen_by WHERE f.patient_id = ?1",
                params![patient_id.to_string()],
                |row| {
                    Ok(OdontogramFreezeRecord {
                        patient_id: uuid_or_nil(&row.get::<_, String>(0)?),
                        frozen_at: parse_dt(&row.get::<_, String>(1)?),
                        frozen_by: opt_uuid(row.get(2)?),
                        frozen_by_name: row.get(3)?,
                        content_sha256: row.get(4)?,
                        snapshot_json: row.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_odontogram_freeze(&self, freeze: &OdontogramFreezeRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO odontogram_freezes (patient_id, frozen_at, frozen_by, frozen_by_name, content_sha256, snapshot_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    freeze.patient_id.to_string(),
                    to_iso_utc(freeze.frozen_at),
                    freeze.frozen_by.map(|u| u.to_string()),
                    freeze.frozen_by_name,
                    freeze.content_sha256,
                    freeze.snapshot_json,
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn find_odontogram_descriptive(
        &self,
        patient_id: Uuid,
    ) -> AppResult<Option<OdontogramDescriptiveRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT d.patient_id, d.text, d.updated_by, u.display_name, d.updated_at \
                 FROM odontogram_descriptive d LEFT JOIN users u ON u.id = d.updated_by WHERE d.patient_id = ?1",
                params![patient_id.to_string()],
                |row| {
                    Ok(OdontogramDescriptiveRecord {
                        patient_id: uuid_or_nil(&row.get::<_, String>(0)?),
                        text: row.get(1)?,
                        updated_by: opt_uuid(row.get(2)?),
                        updated_by_name: row.get(3)?,
                        updated_at: parse_dt(&row.get::<_, String>(4)?),
                    })
                },
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn upsert_odontogram_descriptive(&self, d: &OdontogramDescriptiveRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO odontogram_descriptive (patient_id, text, updated_by, updated_at) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(patient_id) DO UPDATE SET text = excluded.text, \
                 updated_by = excluded.updated_by, updated_at = excluded.updated_at",
                params![
                    d.patient_id.to_string(),
                    d.text,
                    d.updated_by.map(|u| u.to_string()),
                    to_iso_utc(d.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn link_budget_item_odontogram(&self, item_id: Uuid, entry_id: Uuid) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE budget_items SET odontogram_entry_id = COALESCE(odontogram_entry_id, ?1) WHERE id = ?2",
                params![entry_id.to_string(), item_id.to_string()],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }
}
