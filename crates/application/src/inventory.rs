//! Casos de uso de estoque e kardex (Fase 6): itens, movimentações imutáveis
//! (entrada, saída, ajuste e perda/vencimento), saldo, custo médio e alertas.

use crate::clinico_util::{opt_text, parse_uuid, required_text};
use crate::core::AppCore;
use crate::ports::{InventoryItemRecord, InventoryMovementRecord, InventoryMovementRow};
use chrono::NaiveDate;
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::money::mul_div_round_half_away;
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::text::fold_search_text;
use odontoclinic_shared::time::{to_display_tz, to_iso_utc};
use serde_json::json;
use uuid::Uuid;

const MAX_QTY: i64 = 1_000_000_000;
const LOW_STOCK_WARNING_DAYS: i64 = 30;

fn parse_item_date(raw: &str, label: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let date = NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .map_err(|_| AppError::validation(format!("{label} inválida (use AAAA-MM-DD)")))?;
    Ok(Some(date.format("%Y-%m-%d").to_string()))
}

fn item_to_dto(item: &InventoryItemRecord, today: NaiveDate) -> InventoryItemDto {
    let expires = item
        .expires_at
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let days_to_expire = expires.map(|d| (d - today).num_days());
    let is_expired = days_to_expire.map(|d| d < 0).unwrap_or(false);
    let is_expiring_soon = days_to_expire
        .map(|d| (0..=LOW_STOCK_WARNING_DAYS).contains(&d))
        .unwrap_or(false);
    InventoryItemDto {
        id: item.id.to_string(),
        name: item.name.clone(),
        sku: item.sku.clone(),
        category: item.category.clone(),
        unit: item.unit.clone(),
        current_qty: item.current_qty,
        min_qty: item.min_qty,
        unit_cost_cents: item.unit_cost_cents,
        total_value_cents: item.current_qty.saturating_mul(item.unit_cost_cents),
        supplier: item.supplier.clone(),
        batch: item.batch.clone(),
        expires_at: item.expires_at.clone(),
        notes: item.notes.clone(),
        active: item.active,
        is_low: item.active && item.current_qty <= item.min_qty,
        is_expired,
        is_expiring_soon,
        days_to_expire,
        created_at: to_iso_utc(item.created_at),
        updated_at: to_iso_utc(item.updated_at),
    }
}

fn movement_to_dto(row: InventoryMovementRow) -> InventoryMovementDto {
    InventoryMovementDto {
        id: row.record.id.to_string(),
        item_id: row.record.item_id.to_string(),
        item_name: row.item_name,
        movement_type: row.record.movement_type,
        qty: row.record.qty,
        unit_cost_cents: row.record.unit_cost_cents,
        reason: row.record.reason,
        reference: row.record.reference,
        created_by_name: row.created_by_name,
        created_at: to_iso_utc(row.record.created_at),
    }
}

impl AppCore {
    fn inventory_today(&self) -> NaiveDate {
        to_display_tz(self.now()).date_naive()
    }

    pub fn list_inventory_items(&self, filter: InventoryFilter) -> AppResult<Vec<InventoryItemDto>> {
        let actor = self.require_permission(Permission::InventoryView)?;
        let include_inactive = filter.include_inactive && actor.role.can(Permission::InventoryManage);
        let today = self.inventory_today();
        let query = fold_search_text(filter.search.trim());
        let items = self.storage.list_inventory_items(include_inactive)?;
        let mut out: Vec<InventoryItemDto> = items
            .iter()
            .map(|item| item_to_dto(item, today))
            .filter(|dto| {
                if filter.only_low && !dto.is_low {
                    return false;
                }
                if filter.only_expired && !dto.is_expired {
                    return false;
                }
                if !query.is_empty() {
                    let hay = fold_search_text(&format!(
                        "{} {} {} {} {} {}",
                        dto.name,
                        dto.sku.clone().unwrap_or_default(),
                        dto.category,
                        dto.supplier.clone().unwrap_or_default(),
                        dto.batch.clone().unwrap_or_default(),
                        dto.notes.clone().unwrap_or_default()
                    ));
                    if !hay.contains(&query) {
                        return false;
                    }
                }
                true
            })
            .collect();
        out.sort_by(|a, b| {
            b.active
                .cmp(&a.active)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    pub fn save_inventory_item(&self, input: InventoryItemInput) -> AppResult<InventoryItemDto> {
        let actor = self.require_permission(Permission::InventoryManage)?;
        let now = self.now();
        let name = required_text(&input.name, "Nome do item", 120)?;
        let sku = opt_text(&input.sku, "SKU/código", 60)?;
        let category = required_text(&input.category, "Categoria", 60)?;
        let unit = required_text(&input.unit, "Unidade", 20)?;
        if !(0..=MAX_QTY).contains(&input.min_qty) {
            return Err(AppError::validation("Quantidade mínima deve estar entre 0 e 1.000.000.000"));
        }
        if !(0..=FINANCE_MAX_AMOUNT_CENTS).contains(&input.unit_cost_cents) {
            return Err(AppError::validation("Custo unitário inválido"));
        }
        let supplier = opt_text(&input.supplier, "Fornecedor", 120)?;
        let batch = opt_text(&input.batch, "Lote", 60)?;
        let expires_at = parse_item_date(&input.expires_at, "Validade")?;
        let notes = opt_text(&input.notes, "Observações", 500)?;

        let existing = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let id = parse_uuid(raw, "Item de estoque")?;
                let found = self
                    .storage
                    .find_inventory_item_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Item de estoque não encontrado"))?;
                Some(found)
            }
            None => None,
        };

        let record = match &existing {
            Some(old) => InventoryItemRecord {
                id: old.id,
                name,
                sku,
                category,
                unit,
                current_qty: old.current_qty,
                min_qty: input.min_qty,
                unit_cost_cents: input.unit_cost_cents,
                supplier,
                batch,
                expires_at,
                notes,
                active: old.active,
                created_at: old.created_at,
                updated_at: now,
            },
            None => InventoryItemRecord {
                id: Uuid::new_v4(),
                name,
                sku,
                category,
                unit,
                current_qty: 0,
                min_qty: input.min_qty,
                unit_cost_cents: input.unit_cost_cents,
                supplier,
                batch,
                expires_at,
                notes,
                active: true,
                created_at: now,
                updated_at: now,
            },
        };

        if existing.is_some() {
            self.storage.update_inventory_item(&record)?;
        } else {
            self.storage.insert_inventory_item(&record)?;
        }

        let audit = self.make_audit(
            Some(&actor),
            if existing.is_some() { AuditAction::Update } else { AuditAction::Create },
            "inventory_item",
            Some(record.id.to_string()),
            format!(
                "Item de estoque {}",
                if existing.is_some() { "atualizado" } else { "criado" }
            ),
        );
        self.storage.append_audit(&audit)?;

        Ok(item_to_dto(&record, self.inventory_today()))
    }

    pub fn create_inventory_movement(&self, input: InventoryMovementInput) -> AppResult<InventoryMovementDto> {
        let actor = self.require_permission(Permission::InventoryManage)?;
        let now = self.now();
        let item_id = parse_uuid(&input.item_id, "Item de estoque")?;
        let mut item = self
            .storage
            .find_inventory_item_by_id(item_id)?
            .ok_or_else(|| AppError::not_found("Item de estoque não encontrado"))?;
        if !item.active {
            return Err(AppError::validation("Item de estoque inativo não pode receber movimentações"));
        }
        let movement_type = input.movement_type.trim().to_uppercase();
        if !INVENTORY_MOVEMENT_TYPES.contains(&movement_type.as_str()) {
            return Err(AppError::validation(
                "Tipo de movimentação inválido (use IN, OUT, ADJUST ou EXPIRED)",
            ));
        }
        if let Some(cost) = input.unit_cost_cents {
            if !(0..=FINANCE_MAX_AMOUNT_CENTS).contains(&cost) {
                return Err(AppError::validation("Custo unitário inválido"));
            }
        }
        let reason = opt_text(&input.reason, "Motivo", 300)?;
        let reference = opt_text(&input.reference, "Referência", 120)?;

        let (signed_qty, new_qty, new_cost) = match movement_type.as_str() {
            "IN" => {
                if !(1..=MAX_QTY).contains(&input.qty) {
                    return Err(AppError::validation("Quantidade de entrada deve ser maior que zero"));
                }
                let new_qty = item
                    .current_qty
                    .checked_add(input.qty)
                    .filter(|v| *v <= MAX_QTY)
                    .ok_or_else(|| AppError::validation("Saldo de estoque excede o limite permitido"))?;
                let new_cost = match input.unit_cost_cents {
                    Some(cost) => {
                        if item.current_qty <= 0 {
                            cost
                        } else {
                            let total_qty = item.current_qty + input.qty;
                            let weighted = (item.current_qty as i128) * (item.unit_cost_cents as i128)
                                + (input.qty as i128) * (cost as i128);
                            mul_div_round_half_away(weighted, 1, total_qty as i128)
                        }
                    }
                    None => item.unit_cost_cents,
                };
                (input.qty, new_qty, new_cost)
            }
            "OUT" | "EXPIRED" => {
                if !(1..=MAX_QTY).contains(&input.qty) {
                    return Err(AppError::validation("Quantidade deve ser maior que zero"));
                }
                if input.qty > item.current_qty {
                    return Err(AppError::conflict(format!(
                        "Estoque insuficiente: saldo atual é {} {}",
                        item.current_qty, item.unit
                    )));
                }
                (-input.qty, item.current_qty - input.qty, item.unit_cost_cents)
            }
            "ADJUST" => {
                if input.qty == 0 || input.qty.abs() > MAX_QTY {
                    return Err(AppError::validation("Ajuste deve ser um delta diferente de zero"));
                }
                let new_qty = item
                    .current_qty
                    .checked_add(input.qty)
                    .ok_or_else(|| AppError::validation("Saldo de estoque fora do limite"))?;
                if new_qty < 0 {
                    return Err(AppError::validation("Ajuste não pode deixar o saldo negativo"));
                }
                if new_qty > MAX_QTY {
                    return Err(AppError::validation("Saldo de estoque excede o limite permitido"));
                }
                (input.qty, new_qty, item.unit_cost_cents)
            }
            _ => unreachable!(),
        };

        item.current_qty = new_qty;
        item.unit_cost_cents = new_cost;
        item.updated_at = now;

        let movement = InventoryMovementRecord {
            id: Uuid::new_v4(),
            item_id: item.id,
            movement_type: movement_type.clone(),
            qty: signed_qty,
            unit_cost_cents: input.unit_cost_cents,
            reason,
            reference,
            created_by: Some(actor.id),
            created_at: now,
        };
        self.storage.apply_inventory_movement(&item, &movement)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "inventory_movement",
            Some(movement.id.to_string()),
            format!(
                "Movimentação de estoque {} ({} {})",
                inventory_movement_type_label(&movement_type),
                signed_qty,
                item.unit
            ),
        );
        audit.after_json = Some(
            json!({
                "item_id": item.id.to_string(),
                "type": movement_type,
                "qty": signed_qty,
                "balance_after": item.current_qty,
                "unit_cost_cents": item.unit_cost_cents,
                "unit_cost_movement_cents": movement.unit_cost_cents,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(movement_to_dto(InventoryMovementRow {
            record: movement,
            item_name: Some(item.name),
            created_by_name: Some(actor.display_name),
        }))
    }

    pub fn list_inventory_movements(&self, item_id: &str) -> AppResult<Vec<InventoryMovementDto>> {
        self.require_permission(Permission::InventoryView)?;
        let id = parse_uuid(item_id, "Item de estoque")?;
        self.storage
            .find_inventory_item_by_id(id)?
            .ok_or_else(|| AppError::not_found("Item de estoque não encontrado"))?;
        let rows = self.storage.list_inventory_movements(id)?;
        Ok(rows.into_iter().map(movement_to_dto).collect())
    }
}
