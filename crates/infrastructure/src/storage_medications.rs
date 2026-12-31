//! Persistência do catálogo local de medicamentos (migração 0010).

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use odontoclinic_application::ports::MedicationRecord;
use odontoclinic_shared::error::AppResult;
use odontoclinic_shared::time::{parse_iso_utc, to_iso_utc};
use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

fn map_medication(row: &Row<'_>) -> rusqlite::Result<MedicationRecord> {
    let parse_dt = |raw: String| parse_iso_utc(&raw).unwrap_or_else(|_| odontoclinic_shared::time::now_utc());
    let id = Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_else(|_| Uuid::nil());
    Ok(MedicationRecord {
        id,
        name: row.get(1)?,
        active_ingredient: row.get(2)?,
        presentation: row.get(3)?,
        concentration: row.get(4)?,
        pharmaceutical_form: row.get(5)?,
        recipe_extenso: row.get(6)?,
        notes: row.get(7)?,
        active: row.get::<_, i64>(8)? != 0,
        created_at: parse_dt(row.get(9)?),
        updated_at: parse_dt(row.get(10)?),
    })
}

const SELECT: &str = "SELECT id, name, active_ingredient, presentation, concentration, pharmaceutical_form, \
    recipe_extenso, notes, active, created_at, updated_at FROM medications";

impl SqliteStorage {
    pub(crate) fn list_medications(&self, include_inactive: bool) -> AppResult<Vec<MedicationRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{SELECT} WHERE (?1 = 1 OR active = 1) ORDER BY name COLLATE NOCASE ASC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![if include_inactive { 1 } else { 0 }], map_medication)
                .map_err(map_db_err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_medication_by_id(&self, id: Uuid) -> AppResult<Option<MedicationRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{SELECT} WHERE id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_medication)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_medication(&self, m: &MedicationRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO medications (id, name, active_ingredient, presentation, concentration, \
                 pharmaceutical_form, recipe_extenso, notes, active, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    m.id.to_string(),
                    m.name,
                    m.active_ingredient,
                    m.presentation,
                    m.concentration,
                    m.pharmaceutical_form,
                    m.recipe_extenso,
                    m.notes,
                    if m.active { 1 } else { 0 },
                    to_iso_utc(m.created_at),
                    to_iso_utc(m.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_medication(&self, m: &MedicationRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE medications SET name = ?1, active_ingredient = ?2, presentation = ?3, \
                 concentration = ?4, pharmaceutical_form = ?5, recipe_extenso = ?6, notes = ?7, \
                 active = ?8, updated_at = ?9 WHERE id = ?10",
                params![
                    m.name,
                    m.active_ingredient,
                    m.presentation,
                    m.concentration,
                    m.pharmaceutical_form,
                    m.recipe_extenso,
                    m.notes,
                    if m.active { 1 } else { 0 },
                    to_iso_utc(m.updated_at),
                    m.id.to_string(),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }
}
