//! Casos de uso de orçamentos (Fase 4): planos alternativos, itens com snapshots de
//! nome/preço/custo laboratorial, descontos em centavos/pontos-base, totais calculados
//! no backend, envio, aprovação parcial/total transacional e histórico de eventos.

use crate::clinico_util::{
    compute_discount_cents, normalize_discount_kind, opt_text, opt_uuid, parse_uuid, required_text,
};
use crate::core::AppCore;
use crate::ports::{
    BudgetApprovalTx, BudgetEventRecord, BudgetItemRecord, BudgetItemRow, BudgetPlanRecord, BudgetRecord,
    UserRecord,
};
use chrono::{DateTime, NaiveDate, Utc};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::money::mul_div_round_half_away;
use odontoclinic_domain::role::Permission;
use odontoclinic_domain::tooth::ToothCode;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{to_display_tz, to_iso_utc};
use serde_json::json;
use std::collections::HashMap;
use uuid::Uuid;

const MAX_TITLE: usize = 120;
const MAX_NOTES: usize = 1000;
const MAX_PLAN_NAME: usize = 80;
const MAX_ITEM_NOTES: usize = 500;

struct PlanTotals {
    subtotal: i64,
    discount_cents: i64,
    total: i64,
    budget_discount: i64,
    final_total: i64,
    approved_total: i64,
    items_count: i64,
    approved_count: i64,
}

pub(crate) fn net_cents(rec: &BudgetItemRecord) -> i64 {
    rec.unit_price_cents_snapshot - rec.discount_cents
}

pub(crate) fn scale_proportional(final_total: i64, part: i64, whole: i64) -> i64 {
    if part <= 0 || whole <= 0 || final_total <= 0 {
        0
    } else {
        mul_div_round_half_away(final_total as i128, part as i128, whole as i128)
    }
}

fn compute_plan_totals(
    budget: &BudgetRecord,
    plan: &BudgetPlanRecord,
    rows: &[BudgetItemRow],
) -> AppResult<PlanTotals> {
    let mut subtotal: i64 = 0;
    let mut approved_net: i64 = 0;
    let mut approved_count: i64 = 0;
    for row in rows {
        let net = net_cents(&row.record);
        if net < 0 {
            return Err(AppError::validation("Item do orçamento com valor líquido negativo"));
        }
        subtotal = subtotal
            .checked_add(net)
            .ok_or_else(|| AppError::validation("Valores do orçamento excedem o limite permitido"))?;
        if row.record.approval_status == "APPROVED" {
            approved_net = approved_net
                .checked_add(net)
                .ok_or_else(|| AppError::validation("Valores do orçamento excedem o limite permitido"))?;
            approved_count += 1;
        }
    }
    let discount_cents = compute_discount_cents(subtotal, &plan.discount_type, plan.discount_value)?;
    let total = (subtotal - discount_cents).max(0);
    let budget_discount = compute_discount_cents(
        total,
        &budget.global_discount_type,
        budget.global_discount_value,
    )?;
    let final_total = (total - budget_discount).max(0);
    let approved_total = scale_proportional(final_total, approved_net, subtotal);
    Ok(PlanTotals {
        subtotal,
        discount_cents,
        total,
        budget_discount,
        final_total,
        approved_total,
        items_count: rows.len() as i64,
        approved_count,
    })
}

fn parse_optional_date(raw: &str, label: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let d = NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .map_err(|_| AppError::validation(format!("{label} inválida (use AAAA-MM-DD)")))?;
    Ok(Some(d.format("%Y-%m-%d").to_string()))
}

fn parse_optional_tooth(raw: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    Ok(Some(ToothCode::parse(t)?.to_string()))
}

fn parse_surfaces(raw: &[String]) -> AppResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for s in raw {
        let code = s.trim().to_uppercase();
        if code.is_empty() {
            continue;
        }
        if ODONTOGRAM_SURFACES.contains(&code.as_str()) {
            if !out.contains(&code) {
                out.push(code);
            }
            continue;
        }
        // Grupo de faces (ex.: "MOD" = M, O, D), validando que todos os caracteres
        // sejam faces canônicas antes de expandir.
        if code.chars().all(|c| ODONTOGRAM_SURFACES.contains(&c.to_string().as_str())) {
            for ch in code.chars() {
                let face = ch.to_string();
                if !out.contains(&face) {
                    out.push(face);
                }
            }
            continue;
        }
        return Err(AppError::validation(format!("Face dentária inválida: {s}")));
    }
    out.sort_by_key(|c| ODONTOGRAM_SURFACES.iter().position(|x| x == c).unwrap_or(usize::MAX));
    Ok(out)
}

fn build_tooth_scope(tooth: &Option<String>, surfaces: &[String]) -> Option<String> {
    tooth.as_ref().map(|t| {
        if surfaces.is_empty() {
            format!("Dente {t}")
        } else {
            format!("Dente {t} ({})", surfaces.join(", "))
        }
    })
}

fn item_to_dto(row: BudgetItemRow) -> BudgetItemDto {
    let r = row.record;
    let surfaces: Vec<String> = r
        .surfaces_json
        .as_deref()
        .and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok())
        .unwrap_or_default();
    let net = r.unit_price_cents_snapshot - r.discount_cents;
    BudgetItemDto {
        id: r.id.to_string(),
        plan_id: r.plan_id.to_string(),
        procedure_id: r.procedure_id.map(|u| u.to_string()),
        procedure_name: r.procedure_name_snapshot,
        procedure_code: row.procedure_code,
        category: row.category,
        tooth_scope: r.tooth_scope,
        tooth_code: r.tooth_code,
        surfaces,
        unit_price_cents: r.unit_price_cents_snapshot,
        discount_cents: r.discount_cents,
        net_cents: net,
        lab_cost_cents: r.lab_cost_cents_snapshot,
        dentist_id: r.dentist_id.to_string(),
        dentist_name: row.dentist_name,
        execution_status: r.execution_status,
        approval_status: r.approval_status,
        odontogram_entry_id: r.odontogram_entry_id.map(|u| u.to_string()),
        odontogram_condition: row.odontogram_condition,
        notes: r.notes,
        sort_order: r.sort_order,
        created_at: to_iso_utc(r.created_at),
    }
}

impl AppCore {
    fn today_local(&self) -> NaiveDate {
        to_display_tz(self.now()).date_naive()
    }

    fn record_budget_event(
        &self,
        actor: &UserRecord,
        budget_id: Uuid,
        action: &str,
        summary: String,
        at: DateTime<Utc>,
    ) -> AppResult<()> {
        let event = BudgetEventRecord {
            id: Uuid::new_v4(),
            budget_id,
            action: action.to_string(),
            summary,
            user_id: Some(actor.id),
            user_name: Some(actor.display_name.clone()),
            created_at: at,
        };
        self.storage.insert_budget_event(&event)
    }

    fn require_draft_budget(&self, budget_id: Uuid) -> AppResult<BudgetRecord> {
        let budget = self
            .storage
            .find_budget_by_id(budget_id)?
            .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
        if budget.status != "RASCUNHO" {
            return Err(AppError::validation(
                "Somente orçamentos em rascunho podem ser editados; reabra o orçamento enviado",
            ));
        }
        Ok(budget)
    }

    fn touch_budget(&self, budget: &mut BudgetRecord, now: DateTime<Utc>) -> AppResult<()> {
        budget.updated_at = now;
        self.storage.update_budget_editable(budget)
    }

    fn recalc_plan(&self, budget: &BudgetRecord, plan: &mut BudgetPlanRecord) -> AppResult<()> {
        let rows = self.storage.list_budget_items_by_plan(plan.id)?;
        let totals = compute_plan_totals(budget, plan, &rows)?;
        plan.subtotal_cents = totals.subtotal;
        plan.discount_cents = totals.discount_cents;
        plan.total_cents = totals.total;
        self.storage.update_budget_plan(plan)
    }

    fn build_budget_dto(&self, actor: &UserRecord, budget: BudgetRecord) -> AppResult<BudgetDto> {
        let plans = self.storage.list_budget_plans(budget.id)?;
        let rows = self.storage.list_budget_items_by_budget(budget.id)?;
        let events = self.storage.list_budget_events(budget.id)?;
        let mut items_by_plan: HashMap<Uuid, Vec<BudgetItemRow>> = HashMap::new();
        for row in rows {
            items_by_plan.entry(row.record.plan_id).or_default().push(row);
        }

        let mut plan_dtos: Vec<BudgetPlanDto> = Vec::with_capacity(plans.len());
        for plan in plans {
            let plan_rows = items_by_plan.remove(&plan.id).unwrap_or_default();
            let totals = compute_plan_totals(&budget, &plan, &plan_rows)?;
            // A primeira parcela absorve o resto da divisão; as demais (inclusive a última)
            // ficam com o valor base. Sem resto, todas as parcelas são iguais.
            let count = plan.installment_count.max(1);
            let base = totals.final_total / count;
            let remainder = totals.final_total % count;
            let installment_value = base + remainder;
            let last_installment = base;
            let items: Vec<BudgetItemDto> = plan_rows.into_iter().map(item_to_dto).collect();
            plan_dtos.push(BudgetPlanDto {
                id: plan.id.to_string(),
                budget_id: plan.budget_id.to_string(),
                name: plan.name,
                is_selected: plan.is_selected,
                subtotal_cents: totals.subtotal,
                discount_type: plan.discount_type,
                discount_value: plan.discount_value,
                discount_cents: totals.discount_cents,
                total_cents: totals.total,
                budget_discount_cents: totals.budget_discount,
                final_total_cents: totals.final_total,
                installment_count: plan.installment_count,
                installment_value_cents: installment_value,
                last_installment_cents: last_installment,
                items_count: totals.items_count,
                approved_items_count: totals.approved_count,
                approved_total_cents: totals.approved_total,
                sort_order: plan.sort_order,
                created_at: to_iso_utc(plan.created_at),
                items,
            });
        }

        let status = budget.status.clone();
        let can_manage_perm = actor.role.can(Permission::BudgetsManage);
        let can_approve_perm = actor.role.can(Permission::BudgetsApprove);
        let can_edit = can_manage_perm && status == "RASCUNHO";
        let is_approved = status == "APROVADO_TOTAL" || status == "APROVADO_PARCIAL";
        let has_any_items = plan_dtos.iter().any(|p| p.items_count > 0);
        let has_approved_item = plan_dtos
            .iter()
            .any(|p| p.items.iter().any(|i| i.approval_status == "APPROVED"));
        let history = events
            .into_iter()
            .map(|e| BudgetEventDto {
                id: e.id.to_string(),
                action: e.action,
                summary: e.summary,
                user_name: e.user_name,
                created_at: to_iso_utc(e.created_at),
            })
            .collect();

        Ok(BudgetDto {
            id: budget.id.to_string(),
            code: budget.code,
            patient_id: budget.patient_id.to_string(),
            patient_name: budget.patient_name,
            dentist_id: budget.dentist_id.to_string(),
            dentist_name: budget.dentist_name,
            price_table_id: budget.price_table_id.to_string(),
            price_table_name: budget.price_table_name,
            title: budget.title,
            status: status.clone(),
            global_discount_type: budget.global_discount_type,
            global_discount_value: budget.global_discount_value,
            notes: budget.notes,
            valid_until: budget.valid_until,
            approved_plan_id: budget.approved_plan_id.map(|u| u.to_string()),
            approved_total_cents: budget.approved_total_cents,
            approved_items_count: budget.approved_items_count,
            decision_notes: budget.decision_notes,
            approved_by_name: budget.approved_by_name,
            approved_at: budget.approved_at.map(to_iso_utc),
            created_at: to_iso_utc(budget.created_at),
            updated_at: to_iso_utc(budget.updated_at),
            plans: plan_dtos,
            history,
            can_edit,
            can_approve: can_approve_perm && status == "ENVIADO" && has_any_items,
            can_manage: can_manage_perm && can_edit,
            can_odontogram: actor.role.can(Permission::OdontogramManage) && is_approved && has_approved_item,
        })
    }

    fn budget_summary(&self, budget: BudgetRecord) -> AppResult<BudgetSummaryDto> {
        let plans = self.storage.list_budget_plans(budget.id)?;
        let rows = self.storage.list_budget_items_by_budget(budget.id)?;
        let mut items_by_plan: HashMap<Uuid, Vec<BudgetItemRow>> = HashMap::new();
        for row in rows {
            items_by_plan.entry(row.record.plan_id).or_default().push(row);
        }
        let selected = plans
            .iter()
            .find(|p| p.is_selected)
            .or_else(|| plans.first());
        let (items_count, total_cents) = match selected {
            Some(plan) => {
                let plan_rows = items_by_plan.remove(&plan.id).unwrap_or_default();
                let totals = compute_plan_totals(&budget, plan, &plan_rows)?;
                (totals.items_count, totals.final_total)
            }
            None => (0, 0),
        };
        let is_approved = budget.status == "APROVADO_TOTAL" || budget.status == "APROVADO_PARCIAL";
        let total_cents = if is_approved {
            budget.approved_total_cents
        } else {
            total_cents
        };
        Ok(BudgetSummaryDto {
            id: budget.id.to_string(),
            code: budget.code,
            patient_id: budget.patient_id.to_string(),
            patient_name: budget.patient_name,
            dentist_id: budget.dentist_id.to_string(),
            dentist_name: budget.dentist_name,
            title: budget.title,
            status: budget.status,
            valid_until: budget.valid_until,
            selected_plan_id: selected.map(|p| p.id.to_string()),
            items_count,
            total_cents,
            approved_total_cents: budget.approved_total_cents,
            approved_items_count: budget.approved_items_count,
            created_at: to_iso_utc(budget.created_at),
            updated_at: to_iso_utc(budget.updated_at),
            approved_at: budget.approved_at.map(to_iso_utc),
        })
    }

    fn get_budget_internal(&self, actor: &UserRecord, id: Uuid) -> AppResult<BudgetDto> {
        let budget = self
            .storage
            .find_budget_by_id(id)?
            .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
        self.build_budget_dto(actor, budget)
    }

    // -----------------------------------------------------------------------
    // Consultas
    // -----------------------------------------------------------------------

    pub fn list_budgets(&self, filter: BudgetFilter) -> AppResult<Vec<BudgetSummaryDto>> {
        self.require_permission(Permission::BudgetsView)?;
        let patient_id = opt_uuid(&filter.patient_id, "Paciente")?;
        let status = match filter.status.as_deref().map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()) {
            Some(s) => {
                if !BUDGET_STATUSES.contains(&s.as_str()) {
                    return Err(AppError::validation(format!("Status de orçamento inválido: {s}")));
                }
                Some(s)
            }
            None => None,
        };
        let records = self.storage.list_budgets(patient_id, status.as_deref())?;
        let mut out = Vec::with_capacity(records.len());
        for record in records {
            out.push(self.budget_summary(record)?);
        }
        Ok(out)
    }

    pub fn get_budget(&self, id: &str) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsView)?;
        let bid = parse_uuid(id, "Orçamento")?;
        self.get_budget_internal(&actor, bid)
    }

    // -----------------------------------------------------------------------
    // Cabeçalho
    // -----------------------------------------------------------------------

    pub fn save_budget(&self, input: BudgetInput) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let title = required_text(&input.title, "Título do orçamento", MAX_TITLE)?;
        let notes = opt_text(&input.notes, "Observações", MAX_NOTES)?;
        let valid_until = parse_optional_date(&input.valid_until, "Validade")?;
        let discount_type = normalize_discount_kind(&input.global_discount_type, input.global_discount_value)?;
        let discount_value = if discount_type.is_some() {
            input.global_discount_value
        } else {
            0
        };

        let editing_id = opt_uuid(&input.id, "Orçamento")?;
        if let Some(id) = editing_id {
            let mut budget = self.require_draft_budget(id)?;
            let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
            if patient_id != budget.patient_id {
                return Err(AppError::validation(
                    "O paciente do orçamento não pode ser alterado",
                ));
            }
            let dentist_id = parse_uuid(&input.dentist_id, "Dentista")?;
            let dentist = self
                .storage
                .find_dentist_by_id(dentist_id)?
                .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
            if dentist_id != budget.dentist_id && !dentist.active {
                return Err(AppError::validation("Dentista inativo"));
            }
            budget.dentist_id = dentist_id;
            budget.dentist_name = dentist.nome;
            budget.title = title;
            budget.notes = notes;
            budget.valid_until = valid_until;
            budget.global_discount_type = discount_type;
            budget.global_discount_value = discount_value;
            budget.updated_at = now;
            self.storage.update_budget_editable(&budget)?;

            self.record_budget_event(
                &actor,
                budget.id,
                "UPDATED",
                format!("Dados do orçamento {} atualizados", budget.code),
                now,
            )?;
            let mut audit = self.make_audit(
                Some(&actor),
                AuditAction::Update,
                "budget",
                Some(budget.id.to_string()),
                format!("Orçamento {} atualizado", budget.code),
            );
            audit.after_json = Some(
                json!({
                    "status": budget.status,
                    "dentist_id": budget.dentist_id.to_string(),
                    "global_discount_type": budget.global_discount_type,
                    "global_discount_value": budget.global_discount_value,
                })
                .to_string(),
            );
            self.storage.append_audit(&audit)?;
            return self.get_budget_internal(&actor, id);
        }

        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos orçamentos",
            ));
        }
        let dentist_id = parse_uuid(&input.dentist_id, "Dentista")?;
        let dentist = self
            .storage
            .find_dentist_by_id(dentist_id)?
            .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
        if !dentist.active {
            return Err(AppError::validation("Dentista inativo"));
        }
        let table_id = match patient.price_table_id {
            Some(id) => id,
            None => {
                let tables = self.storage.list_price_tables()?;
                tables
                    .iter()
                    .find(|t| t.is_default && t.active)
                    .or_else(|| tables.iter().find(|t| t.active))
                    .map(|t| t.id)
                    .ok_or_else(|| {
                        AppError::validation("Nenhuma tabela de preços ativa cadastrada na clínica")
                    })?
            }
        };
        let table = self
            .storage
            .find_price_table_by_id(table_id)?
            .ok_or_else(|| AppError::validation("Tabela de preços do paciente não encontrada"))?;

        let mut budget = BudgetRecord {
            id: Uuid::new_v4(),
            patient_id,
            patient_name: patient.display_name().to_string(),
            dentist_id,
            dentist_name: dentist.nome,
            price_table_id: table.id,
            price_table_name: table.name,
            title,
            code_seq: 0,
            code: String::new(),
            status: "RASCUNHO".into(),
            global_discount_type: discount_type,
            global_discount_value: discount_value,
            notes,
            valid_until,
            approved_plan_id: None,
            approved_total_cents: 0,
            approved_items_count: 0,
            decision_notes: None,
            approved_by: None,
            approved_by_name: None,
            approved_at: None,
            sent_at: None,
            created_by: Some(actor.id),
            created_at: now,
            updated_at: now,
        };
        let (seq, code) = self.storage.insert_budget(&budget)?;
        budget.code_seq = seq;
        budget.code = code;

        self.record_budget_event(
            &actor,
            budget.id,
            "CREATED",
            format!("Orçamento {} criado", budget.code),
            now,
        )?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "budget",
            Some(budget.id.to_string()),
            format!("Orçamento {} criado", budget.code),
        );
        audit.after_json = Some(
            json!({
                "status": "RASCUNHO",
                "dentist_id": budget.dentist_id.to_string(),
                "price_table_id": budget.price_table_id.to_string(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    // -----------------------------------------------------------------------
    // Planos
    // -----------------------------------------------------------------------

    pub fn save_budget_plan(&self, input: BudgetPlanInput) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let budget_id = parse_uuid(&input.budget_id, "Orçamento")?;
        let mut budget = self.require_draft_budget(budget_id)?;
        let name = required_text(&input.name, "Nome do plano", MAX_PLAN_NAME)?;
        let discount_type = normalize_discount_kind(&input.discount_type, input.discount_value)?;
        let discount_value = if discount_type.is_some() {
            input.discount_value
        } else {
            0
        };
        if !(1..=BUDGET_MAX_INSTALLMENTS).contains(&input.installment_count) {
            return Err(AppError::validation(format!(
                "Número de parcelas deve estar entre 1 e {BUDGET_MAX_INSTALLMENTS}"
            )));
        }

        let plan_id: Uuid;
        if let Some(id) = opt_uuid(&input.id, "Plano")? {
            let mut plan = self
                .storage
                .find_budget_plan_by_id(id)?
                .ok_or_else(|| AppError::not_found("Plano do orçamento não encontrado"))?;
            if plan.budget_id != budget.id {
                return Err(AppError::validation("Plano não pertence ao orçamento informado"));
            }
            plan.name = name;
            plan.discount_type = discount_type.clone();
            plan.discount_value = discount_value;
            plan.installment_count = input.installment_count;
            self.recalc_plan(&budget, &mut plan)?;
            plan_id = plan.id;
            self.record_budget_event(
                &actor,
                budget.id,
                "PLAN_UPDATED",
                format!("Plano '{}' atualizado no orçamento {}", plan.name, budget.code),
                now,
            )?;
        } else {
            let existing = self.storage.list_budget_plans(budget.id)?;
            let sort_order = existing.iter().map(|p| p.sort_order).max().unwrap_or(-1) + 1;
            let is_selected = existing.is_empty();
            let plan = BudgetPlanRecord {
                id: Uuid::new_v4(),
                budget_id: budget.id,
                name: name.clone(),
                is_selected,
                subtotal_cents: 0,
                discount_type: discount_type.clone(),
                discount_value,
                discount_cents: 0,
                total_cents: 0,
                installment_count: input.installment_count,
                sort_order,
                created_at: now,
            };
            plan_id = plan.id;
            self.storage.insert_budget_plan(&plan)?;
            self.record_budget_event(
                &actor,
                budget.id,
                "PLAN_ADDED",
                format!("Plano '{}' adicionado ao orçamento {}", name, budget.code),
                now,
            )?;
        }
        self.touch_budget(&mut budget, now)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "budget",
            Some(budget.id.to_string()),
            format!("Plano do orçamento {} salvo", budget.code),
        );
        audit.after_json = Some(
            json!({
                "plan_id": plan_id.to_string(),
                "discount_type": discount_type,
                "discount_value": discount_value,
                "installment_count": input.installment_count,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    pub fn remove_budget_plan(&self, budget_id: &str, plan_id: &str) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let bid = parse_uuid(budget_id, "Orçamento")?;
        let pid = parse_uuid(plan_id, "Plano")?;
        let mut budget = self.require_draft_budget(bid)?;
        let plan = self
            .storage
            .find_budget_plan_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Plano do orçamento não encontrado"))?;
        if plan.budget_id != budget.id {
            return Err(AppError::validation("Plano não pertence ao orçamento informado"));
        }
        let was_selected = plan.is_selected;
        let name = plan.name;
        self.storage.delete_budget_plan(plan.id)?;
        if was_selected {
            if let Some(next) = self.storage.list_budget_plans(budget.id)?.into_iter().next() {
                self.storage.set_selected_budget_plan(budget.id, next.id, now)?;
            }
        }
        self.record_budget_event(
            &actor,
            budget.id,
            "PLAN_REMOVED",
            format!("Plano '{name}' removido do orçamento {}", budget.code),
            now,
        )?;
        self.touch_budget(&mut budget, now)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "budget",
            Some(budget.id.to_string()),
            format!("Plano do orçamento {} removido", budget.code),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    pub fn select_budget_plan(&self, budget_id: &str, plan_id: &str) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let bid = parse_uuid(budget_id, "Orçamento")?;
        let pid = parse_uuid(plan_id, "Plano")?;
        let budget = self.require_draft_budget(bid)?;
        let plan = self
            .storage
            .find_budget_plan_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Plano do orçamento não encontrado"))?;
        if plan.budget_id != budget.id {
            return Err(AppError::validation("Plano não pertence ao orçamento informado"));
        }
        self.storage.set_selected_budget_plan(budget.id, plan.id, now)?;
        self.record_budget_event(
            &actor,
            budget.id,
            "PLAN_SELECTED",
            format!("Plano '{}' selecionado no orçamento {}", plan.name, budget.code),
            now,
        )?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "budget",
            Some(budget.id.to_string()),
            format!("Plano selecionado no orçamento {}", budget.code),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    // -----------------------------------------------------------------------
    // Itens
    // -----------------------------------------------------------------------

    pub fn save_budget_item(&self, input: BudgetItemInput) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let plan_id = parse_uuid(&input.plan_id, "Plano")?;
        let mut plan = self
            .storage
            .find_budget_plan_by_id(plan_id)?
            .ok_or_else(|| AppError::not_found("Plano do orçamento não encontrado"))?;
        let mut budget = self.require_draft_budget(plan.budget_id)?;
        if plan.budget_id != budget.id {
            return Err(AppError::validation("Plano não pertence ao orçamento informado"));
        }
        if self.storage.find_patient_by_id(budget.patient_id)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let table = self
            .storage
            .find_price_table_by_id(budget.price_table_id)?
            .ok_or_else(|| AppError::not_found("Tabela de preços do orçamento não encontrada"))?;

        let dentist_id = match opt_uuid(&input.dentist_id, "Dentista")? {
            Some(id) => {
                let d = self
                    .storage
                    .find_dentist_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
                if !d.active {
                    return Err(AppError::validation("Dentista inativo"));
                }
                id
            }
            None => budget.dentist_id,
        };
        let procedure_id = parse_uuid(&input.procedure_id, "Procedimento")?;
        let procedure = self
            .storage
            .find_procedure_by_id(procedure_id)?
            .ok_or_else(|| AppError::not_found("Procedimento não encontrado"))?;

        let existing = match opt_uuid(&input.id, "Item")? {
            Some(id) => {
                let row = self
                    .storage
                    .find_budget_item_detail(id)?
                    .ok_or_else(|| AppError::not_found("Item do orçamento não encontrado"))?;
                if row.record.plan_id != plan.id || row.budget_id != budget.id {
                    return Err(AppError::validation("Item não pertence ao plano informado"));
                }
                Some(row)
            }
            None => None,
        };
        let same_procedure = existing
            .as_ref()
            .map(|r| r.record.procedure_id == Some(procedure.id))
            .unwrap_or(false);
        if !procedure.active && !same_procedure {
            return Err(AppError::validation("Procedimento inativo"));
        }

        let table_price = self
            .storage
            .find_price_table_item(budget.price_table_id, procedure.id)?
            .filter(|ti| ti.active);
        let (unit_price_cents, lab_cost_cents) = match (input.unit_price_cents, &existing, same_procedure) {
            (Some(price), _, _) => {
                if price < 0 {
                    return Err(AppError::validation("Valor unitário não pode ser negativo"));
                }
                if price > BUDGET_MAX_PRICE_CENTS {
                    return Err(AppError::validation("Valor unitário acima do limite permitido"));
                }
                let lab = table_price.as_ref().and_then(|t| t.lab_cost_cents).unwrap_or(0);
                (price, lab)
            }
            (None, Some(row), true) => (
                row.record.unit_price_cents_snapshot,
                row.record.lab_cost_cents_snapshot,
            ),
            (None, _, _) => {
                let t = table_price.ok_or_else(|| {
                    AppError::validation(format!(
                        "Procedimento sem preço ativo na tabela '{}'; informe o valor unitário",
                        table.name
                    ))
                })?;
                if t.price_cents < 0 || t.price_cents > BUDGET_MAX_PRICE_CENTS {
                    return Err(AppError::validation("Preço do procedimento acima do limite permitido"));
                }
                (t.price_cents, t.lab_cost_cents.unwrap_or(0))
            }
        };
        if input.discount_cents < 0 {
            return Err(AppError::validation("Desconto do item não pode ser negativo"));
        }
        if input.discount_cents > unit_price_cents {
            return Err(AppError::validation(
                "Desconto do item não pode ser maior que o valor unitário",
            ));
        }

        let tooth_code = parse_optional_tooth(&input.tooth_code)?;
        let surfaces = parse_surfaces(&input.surfaces)?;
        if !surfaces.is_empty() && tooth_code.is_none() {
            return Err(AppError::validation(
                "Informe o dente para o qual as faces selecionadas se aplicam",
            ));
        }
        let tooth_scope = build_tooth_scope(&tooth_code, &surfaces);
        let surfaces_json = if surfaces.is_empty() {
            None
        } else {
            Some(
                serde_json::to_string(&surfaces)
                    .map_err(|_| AppError::internal("Falha ao serializar as faces dentárias"))?,
            )
        };
        let notes = opt_text(&input.notes, "Observações do item", MAX_ITEM_NOTES)?;

        let item_id: Uuid;
        if let Some(row) = existing {
            let mut record = row.record;
            item_id = record.id;
            record.procedure_id = Some(procedure.id);
            record.procedure_name_snapshot = procedure.name.clone();
            record.tooth_scope = tooth_scope;
            record.tooth_code = tooth_code;
            record.surfaces_json = surfaces_json;
            record.unit_price_cents_snapshot = unit_price_cents;
            record.discount_cents = input.discount_cents;
            record.lab_cost_cents_snapshot = lab_cost_cents;
            record.dentist_id = dentist_id;
            record.notes = notes;
            self.storage.update_budget_item(&record)?;
            self.record_budget_event(
                &actor,
                budget.id,
                "ITEM_UPDATED",
                format!("Item '{}' atualizado no orçamento {}", procedure.name, budget.code),
                now,
            )?;
        } else {
            let existing_items = self.storage.list_budget_items_by_plan(plan.id)?;
            let sort_order = existing_items
                .iter()
                .map(|r| r.record.sort_order)
                .max()
                .unwrap_or(-1)
                + 1;
            let record = BudgetItemRecord {
                id: Uuid::new_v4(),
                plan_id: plan.id,
                procedure_id: Some(procedure.id),
                procedure_name_snapshot: procedure.name.clone(),
                tooth_scope,
                tooth_code,
                surfaces_json,
                unit_price_cents_snapshot: unit_price_cents,
                discount_cents: input.discount_cents,
                lab_cost_cents_snapshot: lab_cost_cents,
                dentist_id,
                execution_status: "PENDING".into(),
                approval_status: "INCLUDED".into(),
                completed_at: None,
                odontogram_entry_id: None,
                sort_order,
                notes,
                approval_updated_at: None,
                created_at: now,
            };
            item_id = record.id;
            self.storage.insert_budget_item(&record)?;
            self.record_budget_event(
                &actor,
                budget.id,
                "ITEM_ADDED",
                format!("Item '{}' adicionado ao orçamento {}", procedure.name, budget.code),
                now,
            )?;
        }

        self.recalc_plan(&budget, &mut plan)?;
        self.touch_budget(&mut budget, now)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "budget",
            Some(budget.id.to_string()),
            format!("Item do orçamento {} salvo", budget.code),
        );
        audit.after_json = Some(
            json!({
                "item_id": item_id.to_string(),
                "plan_id": plan.id.to_string(),
                "procedure_id": procedure_id.to_string(),
                "unit_price_cents": unit_price_cents,
                "discount_cents": input.discount_cents,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    pub fn remove_budget_item(&self, budget_id: &str, item_id: &str) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let bid = parse_uuid(budget_id, "Orçamento")?;
        let iid = parse_uuid(item_id, "Item")?;
        let mut budget = self.require_draft_budget(bid)?;
        let row = self
            .storage
            .find_budget_item_detail(iid)?
            .ok_or_else(|| AppError::not_found("Item do orçamento não encontrado"))?;
        if row.budget_id != budget.id {
            return Err(AppError::validation("Item não pertence ao orçamento informado"));
        }
        let mut plan = self
            .storage
            .find_budget_plan_by_id(row.record.plan_id)?
            .ok_or_else(|| AppError::not_found("Plano do orçamento não encontrado"))?;
        let name = row.record.procedure_name_snapshot;
        self.storage.delete_budget_item(iid)?;
        self.recalc_plan(&budget, &mut plan)?;
        self.record_budget_event(
            &actor,
            budget.id,
            "ITEM_REMOVED",
            format!("Item '{name}' removido do orçamento {}", budget.code),
            now,
        )?;
        self.touch_budget(&mut budget, now)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "budget",
            Some(budget.id.to_string()),
            format!("Item do orçamento {} removido", budget.code),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    pub fn set_budget_item_execution(&self, input: BudgetItemExecutionInput) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let item_id = parse_uuid(&input.item_id, "Item")?;
        let status = input.status.trim().to_uppercase();
        if !BUDGET_EXECUTION_STATUSES.contains(&status.as_str()) {
            return Err(AppError::validation(format!(
                "Status de execução inválido: {}",
                input.status
            )));
        }
        let row = self
            .storage
            .find_budget_item_detail(item_id)?
            .ok_or_else(|| AppError::not_found("Item do orçamento não encontrado"))?;
        let budget = self
            .storage
            .find_budget_by_id(row.budget_id)?
            .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
        if budget.status != "APROVADO_TOTAL" && budget.status != "APROVADO_PARCIAL" {
            return Err(AppError::validation(
                "Somente itens de orçamento aprovado podem ter execução registrada",
            ));
        }
        if row.record.approval_status != "APPROVED" {
            return Err(AppError::validation(
                "Somente itens aprovados podem ter execução registrada",
            ));
        }
        let current = row.record.execution_status.clone();
        if current == status {
            return self.get_budget_internal(&actor, budget.id);
        }
        if current == "COMPLETED" || current == "CANCELLED" {
            return Err(AppError::conflict(
                "Execução do item já foi finalizada e não pode ser alterada",
            ));
        }
        let completed_at = if status == "COMPLETED" { Some(now) } else { None };
        let event = BudgetEventRecord {
            id: Uuid::new_v4(),
            budget_id: budget.id,
            action: "ITEM_STATUS".into(),
            summary: format!(
                "Execução do item '{}' alterada para {}",
                row.record.procedure_name_snapshot,
                budget_execution_status_label(&status)
            ),
            user_id: Some(actor.id),
            user_name: Some(actor.display_name.clone()),
            created_at: now,
        };
        self.storage
            .update_budget_item_execution(item_id, &status, completed_at, now, &event)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "budget",
            Some(budget.id.to_string()),
            format!(
                "Execução de item do orçamento {} atualizada para {}",
                budget.code,
                budget_execution_status_label(&status)
            ),
        );
        audit.after_json = Some(
            json!({
                "item_id": item_id.to_string(),
                "from": current,
                "to": status,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    // -----------------------------------------------------------------------
    // Status / aprovação
    // -----------------------------------------------------------------------

    pub fn set_budget_status(&self, input: BudgetStatusInput) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        let now = self.now();
        let budget_id = parse_uuid(&input.id, "Orçamento")?;
        let mut budget = self
            .storage
            .find_budget_by_id(budget_id)?
            .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
        let target = input.status.trim().to_uppercase();
        if !matches!(target.as_str(), "RASCUNHO" | "ENVIADO" | "RECUSADO" | "EXPIRADO") {
            return Err(AppError::validation(
                "Status inválido: use RASCUNHO, ENVIADO, RECUSADO ou EXPIRADO (aprovação é feita pela aprovação do orçamento)",
            ));
        }
        let notes = opt_text(&input.notes, "Observações", MAX_NOTES)?;
        let current = budget.status.clone();
        let audit_action;

        match (current.as_str(), target.as_str()) {
            ("ENVIADO", "RASCUNHO") => {
                budget.status = "RASCUNHO".into();
                budget.sent_at = None;
                budget.decision_notes = notes;
                audit_action = AuditAction::Update;
            }
            ("RASCUNHO", "ENVIADO") => {
                let plans = self.storage.list_budget_plans(budget.id)?;
                let mut has_items = false;
                for plan in &plans {
                    if !self.storage.list_budget_items_by_plan(plan.id)?.is_empty() {
                        has_items = true;
                        break;
                    }
                }
                if !has_items {
                    return Err(AppError::validation(
                        "Adicione ao menos um item ao orçamento antes de enviá-lo",
                    ));
                }
                if let Some(valid) = budget.valid_until.as_deref() {
                    if let Ok(date) = NaiveDate::parse_from_str(valid, "%Y-%m-%d") {
                        if date < self.today_local() {
                            return Err(AppError::validation(
                                "A validade do orçamento expirou; atualize a data antes de enviar",
                            ));
                        }
                    }
                }
                budget.status = "ENVIADO".into();
                budget.sent_at = Some(now);
                budget.decision_notes = notes;
                audit_action = AuditAction::Update;
            }
            ("ENVIADO", "RECUSADO") | ("ENVIADO", "EXPIRADO") => {
                budget.status = target.clone();
                budget.decision_notes = notes;
                budget.sent_at = budget.sent_at.or(Some(now));
                audit_action = AuditAction::Cancel;
            }
            _ => {
                return Err(AppError::conflict(format!(
                    "Transição de status inválida: {} → {}",
                    budget_status_label(&current),
                    budget_status_label(&target)
                )))
            }
        }
        budget.updated_at = now;
        self.storage.update_budget_status(&budget, &current)?;
        let event_summary = match target.as_str() {
            "ENVIADO" => format!("Orçamento {} enviado para aprovação", budget.code),
            "RASCUNHO" => format!("Orçamento {} reaberto como rascunho", budget.code),
            "RECUSADO" => format!("Orçamento {} marcado como recusado", budget.code),
            _ => format!("Orçamento {} marcado como expirado", budget.code),
        };
        self.record_budget_event(&actor, budget.id, "STATUS_CHANGED", event_summary, now)?;
        let mut audit = self.make_audit(
            Some(&actor),
            audit_action,
            "budget",
            Some(budget.id.to_string()),
            format!("Orçamento {}: status {} → {}", budget.code, current, target),
        );
        audit.after_json = Some(
            json!({
                "from": current,
                "to": target,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.get_budget_internal(&actor, budget.id)
    }

    pub fn approve_budget(&self, input: BudgetApproveInput) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsApprove)?;
        let now = self.now();
        let budget_id = parse_uuid(&input.id, "Orçamento")?;
        let budget = self
            .storage
            .find_budget_by_id(budget_id)?
            .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
        if budget.status != "ENVIADO" {
            return Err(AppError::validation(
                "Somente orçamentos enviados podem ser aprovados",
            ));
        }
        if let Some(valid) = budget.valid_until.as_deref() {
            if let Ok(date) = NaiveDate::parse_from_str(valid, "%Y-%m-%d") {
                if date < self.today_local() {
                    return Err(AppError::validation(
                        "A validade do orçamento expirou; reabra o orçamento e atualize a data",
                    ));
                }
            }
        }
        let plan_id = parse_uuid(&input.plan_id, "Plano")?;
        let plan = self
            .storage
            .find_budget_plan_by_id(plan_id)?
            .ok_or_else(|| AppError::not_found("Plano do orçamento não encontrado"))?;
        if plan.budget_id != budget.id {
            return Err(AppError::validation("Plano não pertence ao orçamento informado"));
        }
        let all_rows = self.storage.list_budget_items_by_budget(budget.id)?;
        let plan_rows: Vec<BudgetItemRow> = all_rows
            .into_iter()
            .filter(|r| r.record.plan_id == plan.id)
            .collect();
        if plan_rows.is_empty() {
            return Err(AppError::validation("O plano selecionado não possui itens"));
        }

        let mut decisions: HashMap<Uuid, String> = HashMap::new();
        for d in &input.decisions {
            let item_id = parse_uuid(&d.item_id, "Item")?;
            if !plan_rows.iter().any(|r| r.record.id == item_id) {
                return Err(AppError::validation(
                    "Item informado não pertence ao plano selecionado",
                ));
            }
            let decision = d.decision.trim().to_uppercase();
            if !BUDGET_DECISIONS.contains(&decision.as_str()) {
                return Err(AppError::validation(format!(
                    "Decisão inválida para o item: {} (use APPROVED, DEFERRED ou REJECTED)",
                    d.decision
                )));
            }
            decisions.insert(item_id, decision);
        }
        let mut tx_items: Vec<(Uuid, String)> = Vec::with_capacity(plan_rows.len());
        let mut approved_count: i64 = 0;
        let mut approved_net: i64 = 0;
        for row in &plan_rows {
            let decision = decisions.get(&row.record.id).ok_or_else(|| {
                AppError::validation("Decida todos os itens do plano antes de aprovar o orçamento")
            })?;
            if decision == "APPROVED" {
                approved_count += 1;
                approved_net = approved_net
                    .checked_add(net_cents(&row.record))
                    .ok_or_else(|| AppError::validation("Valores do orçamento excedem o limite permitido"))?;
            }
            tx_items.push((row.record.id, decision.clone()));
        }
        if approved_count == 0 {
            return Err(AppError::validation(
                "Ao menos um item deve ser aprovado; para recusar tudo use o status Recusado",
            ));
        }
        let notes = opt_text(&input.notes, "Observações da aprovação", MAX_NOTES)?;

        let totals = compute_plan_totals(&budget, &plan, &plan_rows)?;
        let approved_total_cents = scale_proportional(totals.final_total, approved_net, totals.subtotal);
        let total_items = plan_rows.len() as i64;
        let status = if approved_count == total_items {
            "APROVADO_TOTAL"
        } else {
            "APROVADO_PARCIAL"
        };
        let mode_label = if status == "APROVADO_TOTAL" { "total" } else { "parcial" };
        let event_summary = if status == "APROVADO_TOTAL" {
            format!(
                "Orçamento {} aprovado (total): {} itens",
                budget.code, approved_count
            )
        } else {
            format!(
                "Orçamento {} aprovado (parcial): {} de {} itens",
                budget.code, approved_count, total_items
            )
        };
        let event = BudgetEventRecord {
            id: Uuid::new_v4(),
            budget_id: budget.id,
            action: "APPROVED".into(),
            summary: event_summary.clone(),
            user_id: Some(actor.id),
            user_name: Some(actor.display_name.clone()),
            created_at: now,
        };
        let approval = BudgetApprovalTx {
            budget_id: budget.id,
            status: status.to_string(),
            approved_plan_id: plan.id,
            approved_total_cents,
            approved_items_count: approved_count,
            decision_notes: notes,
            approved_by: Some(actor.id),
            approved_at: now,
            updated_at: now,
            items: tx_items,
            event,
        };
        self.storage.approve_budget_tx(&approval)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Approve,
            "budget",
            Some(budget.id.to_string()),
            format!("Orçamento {} aprovado ({mode_label})", budget.code),
        );
        audit.after_json = Some(
            json!({
                "status": status,
                "approved_plan_id": plan.id.to_string(),
                "approved_items_count": approved_count,
                "total_items": total_items,
                "approved_total_cents": approved_total_cents,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        // Fase 6: gera comissões de competência para os itens aprovados (regime do dentista).
        self.generate_competence_commissions_on_approval(
            &budget,
            &plan_rows,
            &decisions,
            approved_total_cents,
            approved_net,
        )?;
        self.get_budget_internal(&actor, budget.id)
    }
}
