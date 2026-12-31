//! Implementação SQLCipher do estoque e kardex (Fase 6).

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use chrono::{DateTime, Utc};
use odontoclinic_application::ports::{InventoryItemRecord, InventoryMovementRecord, InventoryMovementRow};
use odontoclinic_shared::error::AppResult;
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

const ITEM_COLUMNS: &str = "id, name, sku, category, unit, current_qty, min_qty, unit_cost_cents, supplier, batch, \
    expires_at, notes, active, created_at, updated_at";

fn map_item(row: &Row<'_>) -> rusqlite::Result<InventoryItemRecord> {
    Ok(InventoryItemRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        name: row.get(1)?,
        sku: row.get(2)?,
        category: row.get(3)?,
        unit: row.get(4)?,
        current_qty: row.get(5)?,
        min_qty: row.get(6)?,
        unit_cost_cents: row.get(7)?,
        supplier: row.get(8)?,
        batch: row.get(9)?,
        expires_at: row.get(10)?,
        notes: row.get(11)?,
        active: row.get::<_, i64>(12)? != 0,
        created_at: parse_dt(&row.get::<_, String>(13)?),
        updated_at: parse_dt(&row.get::<_, String>(14)?),
    })
}

impl SqliteStorage {
    pub(crate) fn list_inventory_items(&self, include_inactive: bool) -> AppResult<Vec<InventoryItemRecord>> {
        self.with_conn(|conn| {
            let sql = if include_inactive {
                format!("SELECT {ITEM_COLUMNS} FROM inventory_items ORDER BY name COLLATE NOCASE, id")
            } else {
                format!("SELECT {ITEM_COLUMNS} FROM inventory_items WHERE active = 1 ORDER BY name COLLATE NOCASE, id")
            };
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map([], map_item)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn find_inventory_item_by_id(&self, id: Uuid) -> AppResult<Option<InventoryItemRecord>> {
        self.with_conn(|conn| {
            let sql = format!("SELECT {ITEM_COLUMNS} FROM inventory_items WHERE id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_item)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_inventory_item(&self, item: &InventoryItemRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO inventory_items (id, name, sku, category, unit, current_qty, min_qty, unit_cost_cents, \
                 supplier, batch, expires_at, notes, active, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    item.id.to_string(),
                    item.name,
                    item.sku,
                    item.category,
                    item.unit,
                    item.current_qty,
                    item.min_qty,
                    item.unit_cost_cents,
                    item.supplier,
                    item.batch,
                    item.expires_at,
                    item.notes,
                    if item.active { 1 } else { 0 },
                    to_iso_utc(item.created_at),
                    to_iso_utc(item.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_inventory_item(&self, item: &InventoryItemRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE inventory_items SET name = ?1, sku = ?2, category = ?3, unit = ?4, current_qty = ?5, \
                 min_qty = ?6, unit_cost_cents = ?7, supplier = ?8, batch = ?9, expires_at = ?10, notes = ?11, \
                 active = ?12, updated_at = ?13 WHERE id = ?14",
                params![
                    item.name,
                    item.sku,
                    item.category,
                    item.unit,
                    item.current_qty,
                    item.min_qty,
                    item.unit_cost_cents,
                    item.supplier,
                    item.batch,
                    item.expires_at,
                    item.notes,
                    if item.active { 1 } else { 0 },
                    to_iso_utc(item.updated_at),
                    item.id.to_string(),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn apply_inventory_movement(
        &self,
        item: &InventoryItemRecord,
        movement: &InventoryMovementRecord,
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let dbtx = conn.transaction().map_err(map_db_err)?;
            dbtx.execute(
                "UPDATE inventory_items SET current_qty = ?1, unit_cost_cents = ?2, updated_at = ?3 WHERE id = ?4",
                params![
                    item.current_qty,
                    item.unit_cost_cents,
                    to_iso_utc(item.updated_at),
                    item.id.to_string(),
                ],
            )
            .map_err(map_db_err)?;
            dbtx.execute(
                "INSERT INTO inventory_movements (id, item_id, type, qty, unit_cost_cents, reason, reference, \
                 created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    movement.id.to_string(),
                    movement.item_id.to_string(),
                    movement.movement_type,
                    movement.qty,
                    movement.unit_cost_cents,
                    movement.reason,
                    movement.reference,
                    movement.created_by.map(|u| u.to_string()),
                    to_iso_utc(movement.created_at),
                ],
            )
            .map_err(map_db_err)?;
            dbtx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_inventory_movements(&self, item_id: Uuid) -> AppResult<Vec<InventoryMovementRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT m.id, m.item_id, i.name, m.type, m.qty, m.unit_cost_cents, m.reason, m.reference, \
                     m.created_by, u.display_name, m.created_at FROM inventory_movements m \
                     JOIN inventory_items i ON i.id = m.item_id LEFT JOIN users u ON u.id = m.created_by \
                     WHERE m.item_id = ?1 ORDER BY m.created_at DESC, m.id DESC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![item_id.to_string()], |row| {
                    Ok(InventoryMovementRow {
                        record: InventoryMovementRecord {
                            id: uuid_or_nil(&row.get::<_, String>(0)?),
                            item_id: uuid_or_nil(&row.get::<_, String>(1)?),
                            movement_type: row.get(3)?,
                            qty: row.get(4)?,
                            unit_cost_cents: row.get(5)?,
                            reason: row.get(6)?,
                            reference: row.get(7)?,
                            created_by: opt_uuid(row.get(8)?),
                            created_at: parse_dt(&row.get::<_, String>(10)?),
                        },
                        item_name: row.get(2)?,
                        created_by_name: row.get(9)?,
                    })
                })
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }
}
