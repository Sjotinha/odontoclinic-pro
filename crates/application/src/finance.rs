//! Casos de uso da Fase 6: financeiro (contas a receber, pagamentos parciais/agrupados,
//! estornos, despesas e recibos), caixa (abertura, fechamento e PDF), comissões por
//! caixa/competência com repasses/extrato em PDF e indicadores do painel.
//! Toda regra financeira, de permissão e de arredondamento vive aqui, com inteiros.

use crate::budgets::net_cents;
use crate::clinico_util::{opt_text, parse_uuid, required_text};
use crate::core::AppCore;
use crate::document_art::ArtGenCtx;
use crate::documents::clinic_pdf_subtitle;
use crate::pdf::{self, CalloutTone};
use crate::ports::{
    BudgetItemRow, BudgetRecord, CashMovementRecord, CashSessionRecord, ClinicRecord, CommissionPayoutRecord,
    DentistCommissionRecord, ExpenseRecord, PaymentAllocationRecord, PaymentAllocationRow,
    PaymentMethodRecord, PaymentRecord, PaymentRow, PaymentTx, ReceivableRecord, UserRecord,
};
use base64::Engine;
use chrono::{DateTime, Datelike, Months, NaiveDate, Utc};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::money::{
    allocate_discount_proportionally, mul_div_round_half_away, split_installments, Money,
};
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::format_brl;
use odontoclinic_shared::time::{display_local_to_utc, format_datetime_br, to_display_tz, to_iso_utc};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

const MAX_PDF_BYTES: usize = 20 * 1024 * 1024;
const MAX_PAYMENT_ALLOCATIONS: usize = 50;
const MONTH_LABELS: [&str; 12] = [
    "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
];

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn parse_date(raw: &str, label: &str) -> AppResult<NaiveDate> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(AppError::validation(format!("{label} é obrigatória")));
    }
    NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .map_err(|_| AppError::validation(format!("{label} inválida (use AAAA-MM-DD)")))
}

fn effective_receivable_status(status: &str, due_date: &str, today: NaiveDate) -> String {
    if status == "PENDING" && due_date < today.format("%Y-%m-%d").to_string().as_str() {
        return "OVERDUE".to_string();
    }
    status.to_string()
}

fn outstanding_cents(rec: &ReceivableRecord) -> i64 {
    (rec.amount_cents - rec.paid_cents).max(0)
}

fn receivable_to_dto(rec: ReceivableRecord, today: NaiveDate) -> ReceivableDto {
    let status = effective_receivable_status(&rec.status, &rec.due_date, today);
    let outstanding = outstanding_cents(&rec);
    ReceivableDto {
        id: rec.id.to_string(),
        patient_id: rec.patient_id.to_string(),
        patient_name: rec.patient_name,
        budget_id: rec.budget_id.map(|u| u.to_string()),
        budget_code: rec.budget_code,
        plan_id: rec.plan_id.map(|u| u.to_string()),
        description: rec.description,
        installment_number: rec.installment_number,
        total_installments: rec.total_installments,
        due_date: rec.due_date,
        amount_cents: rec.amount_cents,
        paid_cents: rec.paid_cents,
        outstanding_cents: outstanding,
        status,
        created_at: to_iso_utc(rec.created_at),
        updated_at: to_iso_utc(rec.updated_at),
        cancelled_at: rec.cancelled_at.map(to_iso_utc),
        cancel_reason: rec.cancel_reason,
    }
}

fn method_to_dto(m: PaymentMethodRecord) -> PaymentMethodDto {
    PaymentMethodDto {
        id: m.id.to_string(),
        name: m.name,
        fee_bps: m.fee_bps,
        active: m.active,
        sort_order: m.sort_order,
    }
}

fn is_cash_method(method: &str) -> bool {
    method.trim().eq_ignore_ascii_case("dinheiro")
}

fn add_months(date: NaiveDate, months: u32) -> AppResult<NaiveDate> {
    date.checked_add_months(Months::new(months))
        .ok_or_else(|| AppError::validation("Data de vencimento fora do intervalo permitido"))
}

fn payment_to_dto(row: PaymentRow, allocations: Vec<PaymentAllocationDto>) -> PaymentDto {
    let r = row.record;
    PaymentDto {
        id: r.id.to_string(),
        receipt_number: r.receipt_number,
        patient_id: r.patient_id.to_string(),
        patient_name: row.patient_name,
        received_at: to_iso_utc(r.received_at),
        amount_cents: r.amount_cents,
        discount_cents: r.discount_cents,
        card_fee_bps: r.card_fee_bps,
        fee_cents: r.amount_cents - r.net_amount_cents,
        net_amount_cents: r.net_amount_cents,
        method: r.method,
        reference: r.reference,
        notes: r.notes,
        reversed_by_payment_id: r.reversed_by_payment_id.map(|u| u.to_string()),
        reversal_of_payment_id: r.reversal_of_payment_id.map(|u| u.to_string()),
        cash_session_id: r.cash_session_id.map(|u| u.to_string()),
        created_by_name: row.created_by_name,
        created_at: to_iso_utc(r.created_at),
        allocations,
    }
}

fn allocation_row_to_dto(a: PaymentAllocationRow) -> PaymentAllocationDto {
    PaymentAllocationDto {
        id: a.id.to_string(),
        receivable_id: a.receivable_id.to_string(),
        description: a.description,
        installment_number: a.installment_number,
        total_installments: a.total_installments,
        due_date: a.due_date,
        allocated_cents: a.allocated_cents,
        discount_cents: a.discount_cents,
    }
}

fn expense_to_dto(e: ExpenseRecord, today: NaiveDate) -> ExpenseDto {
    let is_overdue = e.status == "PENDING" && e.due_date < today.format("%Y-%m-%d").to_string();
    ExpenseDto {
        id: e.id.to_string(),
        description: e.description,
        category: e.category,
        supplier: e.supplier,
        amount_cents: e.amount_cents,
        due_date: e.due_date,
        paid_at: e.paid_at.map(to_iso_utc),
        method: e.method,
        status: e.status,
        is_overdue,
        recurrence: e.recurrence,
        dentist_id: e.dentist_id.map(|u| u.to_string()),
        dentist_name: e.dentist_name,
        cash_session_id: e.cash_session_id.map(|u| u.to_string()),
        notes: e.notes,
        created_by_name: e.created_by_name,
        created_at: to_iso_utc(e.created_at),
        updated_at: to_iso_utc(e.updated_at),
    }
}

fn commission_to_dto(c: DentistCommissionRecord) -> DentistCommissionDto {
    DentistCommissionDto {
        id: c.id.to_string(),
        dentist_id: c.dentist_id.to_string(),
        dentist_name: c.dentist_name,
        budget_item_id: c.budget_item_id.map(|u| u.to_string()),
        procedure_name: c.procedure_name,
        payment_allocation_id: c.payment_allocation_id.map(|u| u.to_string()),
        base_amount_cents: c.base_amount_cents,
        lab_deduction_cents: c.lab_deduction_cents,
        card_fee_deduction_cents: c.card_fee_deduction_cents,
        commission_bps: c.commission_bps,
        commission_amount_cents: c.commission_amount_cents,
        status: c.status,
        payout_id: c.payout_id.map(|u| u.to_string()),
        notes: c.notes,
        created_at: to_iso_utc(c.created_at),
    }
}

fn payout_to_dto(p: CommissionPayoutRecord) -> CommissionPayoutDto {
    CommissionPayoutDto {
        id: p.id.to_string(),
        dentist_id: p.dentist_id.to_string(),
        dentist_name: p.dentist_name,
        period_start: p.period_start,
        period_end: p.period_end,
        total_cents: p.total_cents,
        method: p.method,
        paid_at: to_iso_utc(p.paid_at),
        notes: p.notes,
        created_by_name: p.created_by_name,
        created_at: to_iso_utc(p.created_at),
        commissions_count: p.commissions_count,
    }
}

fn artifact(file_name: String, bytes: Vec<u8>) -> PdfArtifactDto {
    let page_count = pdf::count_pdf_pages(&bytes);
    let pdf_sha256 = crate::security::crypto::sha256_hex(&bytes);
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    PdfArtifactDto {
        file_name,
        pdf_base64: b64,
        page_count,
        pdf_sha256,
    }
}

fn clean_file_token(raw: &str) -> String {
    let out: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "doc".to_string()
    } else {
        trimmed
    }
}

fn decode_artifact_pdf(input: &PdfArtifactSaveInput) -> AppResult<(String, Vec<u8>)> {
    let name = input.file_name.trim();
    if !name.ends_with(".pdf") || name.len() > 180 || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
        return Err(AppError::validation("Nome de arquivo PDF inválido"));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(input.pdf_base64.trim())
        .map_err(|_| AppError::validation("Conteúdo do PDF inválido"))?;
    if bytes.len() < 5 || bytes.len() > MAX_PDF_BYTES || !bytes.starts_with(b"%PDF-") {
        return Err(AppError::validation("Arquivo PDF inválido ou muito grande"));
    }
    Ok((name.to_string(), bytes))
}

// ---------------------------------------------------------------------------
// Formas de pagamento e contas a receber
// ---------------------------------------------------------------------------

impl AppCore {
    pub(crate) fn finance_today(&self) -> NaiveDate {
        to_display_tz(self.now()).date_naive()
    }

    pub fn list_payment_methods(&self) -> AppResult<Vec<PaymentMethodDto>> {
        self.require_any_permission(&[
            Permission::FinancialView,
            Permission::FinancialManagePayments,
            Permission::FinancialManageExpenses,
        ])?;
        Ok(self.storage.list_payment_methods()?.into_iter().map(method_to_dto).collect())
    }

    fn find_payment_method(&self, raw_id: &str) -> AppResult<PaymentMethodRecord> {
        let id = parse_uuid(raw_id, "Forma de pagamento")?;
        let methods = self.storage.list_payment_methods()?;
        let method = methods
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(|| AppError::not_found("Forma de pagamento não encontrada"))?;
        if !method.active {
            return Err(AppError::validation("Forma de pagamento inativa"));
        }
        Ok(method)
    }

    pub fn list_receivables(&self, filter: ReceivableFilter) -> AppResult<Vec<ReceivableDto>> {
        self.require_permission(Permission::FinancialView)?;
        let patient_id = match filter.patient_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Paciente")?),
            None => None,
        };
        let budget_id = match filter.budget_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Orçamento")?),
            None => None,
        };
        let status_filter = match filter.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let up = raw.to_uppercase();
                if !RECEIVABLE_STATUSES.contains(&up.as_str()) {
                    return Err(AppError::validation("Status de recebível inválido"));
                }
                Some(up)
            }
            None => None,
        };
        let from_due = match filter.from_due.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_date(raw, "Vencimento inicial")?.format("%Y-%m-%d").to_string()),
            None => None,
        };
        let to_due = match filter.to_due.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_date(raw, "Vencimento final")?.format("%Y-%m-%d").to_string()),
            None => None,
        };
        if let (Some(a), Some(b)) = (&from_due, &to_due) {
            if a > b {
                return Err(AppError::validation("Período de vencimento inválido"));
            }
        }
        let today = self.finance_today();
        let rows = self.storage.list_receivables(patient_id, budget_id)?;
        let out: Vec<ReceivableDto> = rows
            .into_iter()
            .map(|r| receivable_to_dto(r, today))
            .filter(|dto| {
                if let Some(st) = &status_filter {
                    if &dto.status != st {
                        return false;
                    }
                }
                if let Some(from) = &from_due {
                    if &dto.due_date < from {
                        return false;
                    }
                }
                if let Some(to) = &to_due {
                    if &dto.due_date > to {
                        return false;
                    }
                }
                true
            })
            .collect();
        Ok(out)
    }

    pub fn save_receivable(&self, input: ReceivableInput) -> AppResult<Vec<ReceivableDto>> {
        let actor = self.require_permission(Permission::FinancialManagePayments)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        self.storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        let description = required_text(&input.description, "Descrição", 180)?;
        if input.amount_cents <= 0 || input.amount_cents > FINANCE_MAX_AMOUNT_CENTS {
            return Err(AppError::validation("Valor do recebível deve ser maior que zero"));
        }
        let due_date = parse_date(&input.due_date, "Vencimento")?;
        let today = self.finance_today();

        if let Some(raw_id) = input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let id = parse_uuid(raw_id, "Recebível")?;
            let existing = self
                .storage
                .find_receivable_by_id(id)?
                .ok_or_else(|| AppError::not_found("Recebível não encontrado"))?;
            if existing.status == "CANCELLED" || existing.paid_cents != 0 || existing.status != "PENDING" {
                return Err(AppError::validation(
                    "Somente recebíveis pendentes e sem pagamentos podem ser editados",
                ));
            }
            if existing.budget_id.is_some() {
                return Err(AppError::validation(
                    "Parcelas geradas de orçamento não podem ter valor ou vencimento alterados individualmente",
                ));
            }
            let updated = ReceivableRecord {
                description,
                due_date: due_date.format("%Y-%m-%d").to_string(),
                amount_cents: input.amount_cents,
                updated_at: now,
                ..existing
            };
            self.storage.update_receivable(&updated)?;
            let audit = self.make_audit(
                Some(&actor),
                AuditAction::Update,
                "receivable",
                Some(updated.id.to_string()),
                "Recebível atualizado".to_string(),
            );
            self.storage.append_audit(&audit)?;
            return Ok(vec![receivable_to_dto(updated, today)]);
        }

        let installments = input.installments;
        if !(1..=FINANCE_MAX_INSTALLMENTS).contains(&installments) {
            return Err(AppError::validation(format!(
                "Número de parcelas deve estar entre 1 e {FINANCE_MAX_INSTALLMENTS}"
            )));
        }
        let parts = split_installments(Money::from_cents(input.amount_cents), installments as u32)?;
        let mut created: Vec<ReceivableRecord> = Vec::new();
        for (idx, part) in parts.iter().enumerate() {
            let due = add_months(due_date, idx as u32)?;
            let rec = ReceivableRecord {
                id: Uuid::new_v4(),
                patient_id,
                patient_name: String::new(),
                budget_id: None,
                budget_code: None,
                plan_id: None,
                description: if installments > 1 {
                    format!("{description} ({}/{installments})", idx + 1)
                } else {
                    description.clone()
                },
                installment_number: idx as i64 + 1,
                total_installments: installments,
                due_date: due.format("%Y-%m-%d").to_string(),
                amount_cents: part.cents(),
                paid_cents: 0,
                status: "PENDING".to_string(),
                created_by: Some(actor.id),
                created_at: now,
                updated_at: now,
                cancelled_at: None,
                cancel_reason: None,
            };
            self.storage.insert_receivable(&rec)?;
            created.push(rec);
        }
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "receivable",
            created.first().map(|r| r.id.to_string()),
            format!(
                "Recebível criado: {installments} parcela(s), total {}",
                format_brl(input.amount_cents)
            ),
        );
        self.storage.append_audit(&audit)?;
        // Recarrega com nome do paciente para o DTO.
        let ids: HashSet<Uuid> = created.iter().map(|r| r.id).collect();
        let rows = self.storage.list_receivables(Some(patient_id), None)?;
        Ok(rows
            .into_iter()
            .filter(|r| ids.contains(&r.id))
            .map(|r| receivable_to_dto(r, today))
            .collect())
    }

    pub fn cancel_receivable(&self, input: ReceivableCancelInput) -> AppResult<ReceivableDto> {
        let actor = self.require_permission(Permission::FinancialCancelReceivable)?;
        let id = parse_uuid(&input.id, "Recebível")?;
        let mut rec = self
            .storage
            .find_receivable_by_id(id)?
            .ok_or_else(|| AppError::not_found("Recebível não encontrado"))?;
        if rec.status == "CANCELLED" {
            return Err(AppError::validation("Recebível já está cancelado"));
        }
        if rec.paid_cents > 0 {
            return Err(AppError::validation(
                "Recebível com pagamentos registrados não pode ser cancelado; estorne o pagamento antes",
            ));
        }
        let now = self.now();
        rec.status = "CANCELLED".to_string();
        rec.cancelled_at = Some(now);
        rec.cancel_reason = opt_text(&input.reason, "Motivo do cancelamento", 300)?;
        rec.updated_at = now;
        self.storage.update_receivable(&rec)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "receivable",
            Some(rec.id.to_string()),
            "Recebível cancelado".to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(receivable_to_dto(rec, self.finance_today()))
    }

    pub fn generate_receivables_from_budget(
        &self,
        input: BudgetReceivablesInput,
    ) -> AppResult<Vec<ReceivableDto>> {
        let actor = self.require_permission(Permission::FinancialManagePayments)?;
        let budget_id = parse_uuid(&input.budget_id, "Orçamento")?;
        let budget = self
            .storage
            .find_budget_by_id(budget_id)?
            .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
        if budget.status != "APROVADO_TOTAL" && budget.status != "APROVADO_PARCIAL" {
            return Err(AppError::validation(
                "Somente orçamentos aprovados geram contas a receber",
            ));
        }
        if budget.approved_total_cents <= 0 {
            return Err(AppError::validation("Orçamento aprovado sem valor a receber"));
        }
        let plan_id = budget
            .approved_plan_id
            .ok_or_else(|| AppError::validation("Orçamento aprovado sem plano selecionado"))?;
        let plan = self
            .storage
            .find_budget_plan_by_id(plan_id)?
            .ok_or_else(|| AppError::not_found("Plano aprovado não encontrado"))?;
        let existing = self.storage.list_receivables(Some(budget.patient_id), Some(budget.id))?;
        if existing.iter().any(|r| r.status != "CANCELLED") {
            return Err(AppError::conflict(
                "Este orçamento já possui parcelas geradas no contas a receber",
            ));
        }
        let installments = plan.installment_count;
        if !(1..=FINANCE_MAX_INSTALLMENTS).contains(&installments) {
            return Err(AppError::validation("Número de parcelas do plano é inválido"));
        }
        let first_due = parse_date(&input.first_due_date, "Primeiro vencimento")?;
        let parts = split_installments(Money::from_cents(budget.approved_total_cents), installments as u32)?;
        let now = self.now();
        let mut ids: HashSet<Uuid> = HashSet::new();
        for (idx, part) in parts.iter().enumerate() {
            let due = add_months(first_due, idx as u32)?;
            let rec = ReceivableRecord {
                id: Uuid::new_v4(),
                patient_id: budget.patient_id,
                patient_name: budget.patient_name.clone(),
                budget_id: Some(budget.id),
                budget_code: Some(budget.code.clone()),
                plan_id: Some(plan.id),
                description: format!("Orçamento {} — {}", budget.code, plan.name),
                installment_number: idx as i64 + 1,
                total_installments: installments,
                due_date: due.format("%Y-%m-%d").to_string(),
                amount_cents: part.cents(),
                paid_cents: 0,
                status: "PENDING".to_string(),
                created_by: Some(actor.id),
                created_at: now,
                updated_at: now,
                cancelled_at: None,
                cancel_reason: None,
            };
            self.storage.insert_receivable(&rec)?;
            ids.insert(rec.id);
        }
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "budget",
            Some(budget.id.to_string()),
            format!(
                "Contas a receber geradas do orçamento {}: {installments} parcela(s), total {}",
                budget.code,
                format_brl(budget.approved_total_cents)
            ),
        );
        self.storage.append_audit(&audit)?;
        let today = self.finance_today();
        let rows = self.storage.list_receivables(Some(budget.patient_id), Some(budget.id))?;
        Ok(rows
            .into_iter()
            .filter(|r| ids.contains(&r.id))
            .map(|r| receivable_to_dto(r, today))
            .collect())
    }
}

// ---------------------------------------------------------------------------
// Pagamentos, estornos e comissões por caixa
// ---------------------------------------------------------------------------

impl AppCore {
    fn load_payment_dto(&self, id: Uuid) -> AppResult<PaymentDto> {
        let record = self
            .storage
            .find_payment_by_id(id)?
            .ok_or_else(|| AppError::not_found("Pagamento não encontrado"))?;
        let rows = self
            .storage
            .list_payments(Some(record.patient_id), None, None, None)?;
        let row = rows
            .into_iter()
            .find(|r| r.record.id == id)
            .ok_or_else(|| AppError::not_found("Pagamento não encontrado"))?;
        let allocations = self
            .storage
            .list_payment_allocations(id)?
            .into_iter()
            .map(allocation_row_to_dto)
            .collect();
        Ok(payment_to_dto(row, allocations))
    }

    fn require_open_session(&self) -> AppResult<CashSessionRecord> {
        self.storage
            .find_open_cash_session()?
            .ok_or_else(|| AppError::validation("Abra o caixa antes de registrar pagamentos ou despesas"))
    }

    fn price_override_bps(&self, budget: &BudgetRecord, item: &crate::ports::BudgetItemRecord) -> Option<i64> {
        let procedure_id = item.procedure_id?;
        self.storage
            .find_price_table_item(budget.price_table_id, procedure_id)
            .ok()
            .flatten()
            .and_then(|p| p.commission_override_bps)
    }

    /// Gera comissões por caixa para uma alocação de pagamento vinculada a um orçamento.
    fn build_cash_commissions_for_allocation(
        &self,
        budget_id: Option<Uuid>,
        allocated_cents: i64,
        fee_bps: i64,
        allocation_id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<Vec<DentistCommissionRecord>> {
        let mut out: Vec<DentistCommissionRecord> = Vec::new();
        let Some(budget_id) = budget_id else { return Ok(out) };
        if allocated_cents <= 0 {
            return Ok(out);
        }
        let Some(budget) = self.storage.find_budget_by_id(budget_id)? else {
            return Ok(out);
        };
        let Some(plan_id) = budget.approved_plan_id else {
            return Ok(out);
        };
        let rows: Vec<BudgetItemRow> = self
            .storage
            .list_budget_items_by_budget(budget.id)?
            .into_iter()
            .filter(|r| r.record.plan_id == plan_id && r.record.approval_status == "APPROVED")
            .collect();
        let weights: Vec<i64> = rows.iter().map(|r| net_cents(&r.record).max(0)).collect();
        let total_weight: i64 = weights.iter().copied().sum();
        if total_weight <= 0 {
            return Ok(out);
        }
        let distributable = allocated_cents.min(total_weight);
        let shares = allocate_discount_proportionally(&weights, Money::from_cents(distributable))?;
        for (row, share_money) in rows.iter().zip(shares.iter()) {
            let share = share_money.cents();
            if share <= 0 {
                continue;
            }
            let Some(dentist) = self.storage.find_dentist_by_id(row.record.dentist_id)? else {
                continue;
            };
            if dentist.commission_basis != "CASH" {
                continue;
            }
            let bps = self
                .price_override_bps(&budget, &row.record)
                .unwrap_or(dentist.default_commission_bps);
            if bps <= 0 {
                continue;
            }
            let lab = if dentist.deduct_lab_fee {
                row.record.lab_cost_cents_snapshot.clamp(0, share)
            } else {
                0
            };
            let card_fee = if dentist.deduct_card_fee {
                mul_div_round_half_away(share as i128, fee_bps as i128, 10_000)
            } else {
                0
            };
            let base_after = (share - lab - card_fee).max(0);
            let commission = mul_div_round_half_away(base_after as i128, bps as i128, 10_000);
            if commission == 0 {
                continue;
            }
            out.push(DentistCommissionRecord {
                id: Uuid::new_v4(),
                dentist_id: dentist.id,
                dentist_name: dentist.nome.clone(),
                budget_item_id: Some(row.record.id),
                procedure_name: Some(row.record.procedure_name_snapshot.clone()),
                payment_allocation_id: Some(allocation_id),
                base_amount_cents: share,
                lab_deduction_cents: lab,
                card_fee_deduction_cents: card_fee,
                commission_bps: bps,
                commission_amount_cents: commission,
                status: "READY".to_string(),
                payout_id: None,
                notes: None,
                created_at: now,
            });
        }
        Ok(out)
    }

    pub fn list_payments(&self, filter: PaymentFilter) -> AppResult<Vec<PaymentDto>> {
        self.require_permission(Permission::FinancialView)?;
        let patient_id = match filter.patient_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Paciente")?),
            None => None,
        };
        let session_id = match filter.session_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Sessão de caixa")?),
            None => None,
        };
        let from_utc = match filter.from_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let date = parse_date(raw, "Data inicial")?;
                Some(to_iso_utc(display_local_to_utc(date, 0, 0)?))
            }
            None => None,
        };
        let to_utc = match filter.to_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let date = parse_date(raw, "Data final")?;
                let next = date
                    .succ_opt()
                    .ok_or_else(|| AppError::validation("Data final inválida"))?;
                Some(to_iso_utc(display_local_to_utc(next, 0, 0)?))
            }
            None => None,
        };
        let rows = self
            .storage
            .list_payments(patient_id, session_id, from_utc.as_deref(), to_utc.as_deref())?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id = row.record.id;
            let allocations = self
                .storage
                .list_payment_allocations(id)?
                .into_iter()
                .map(allocation_row_to_dto)
                .collect();
            out.push(payment_to_dto(row, allocations));
        }
        Ok(out)
    }

    pub fn create_payment(&self, input: PaymentInput) -> AppResult<PaymentDto> {
        let actor = self.require_permission(Permission::FinancialManagePayments)?;
        if input.discount_cents < 0 {
            return Err(AppError::validation("Desconto não pode ser negativo"));
        }
        if input.discount_cents > FINANCE_MAX_AMOUNT_CENTS {
            return Err(AppError::validation("Desconto excede o limite permitido"));
        }
        if input.discount_cents > 0 && !actor.role.can(Permission::FinancialDiscount) {
            return Err(AppError::forbidden(
                "Seu perfil não tem permissão para conceder desconto em pagamentos",
            ));
        }
        if input.allocations.is_empty() {
            return Err(AppError::validation("Selecione ao menos um recebível para o pagamento"));
        }
        if input.allocations.len() > MAX_PAYMENT_ALLOCATIONS {
            return Err(AppError::validation("Pagamento com recebíveis demais"));
        }
        let now = self.now();
        let session = self.require_open_session()?;
        let method = self.find_payment_method(&input.method_id)?;
        let fee_bps = match input.card_fee_bps {
            Some(v) => {
                if !(0..=10_000).contains(&v) {
                    return Err(AppError::validation("Taxa do cartão deve estar entre 0 e 100%"));
                }
                v
            }
            None => method.fee_bps,
        };
        let reference = opt_text(&input.reference, "Referência", 120)?;
        let notes = opt_text(&input.notes, "Observações", 500)?;

        let payment_id = Uuid::new_v4();
        let mut seen: HashSet<Uuid> = HashSet::new();
        let mut patient_id: Option<Uuid> = None;
        let mut total_amount: i64 = 0;
        let mut allocations: Vec<PaymentAllocationRecord> = Vec::new();
        let mut receivables_update: Vec<ReceivableRecord> = Vec::new();
        let mut commissions: Vec<DentistCommissionRecord> = Vec::new();
        // Recebíveis e margem disponível para desconto (saldo em aberto menos o valor pago em dinheiro).
        let mut pending_receivables: Vec<(ReceivableRecord, i64, usize)> = Vec::new();

        for alloc_in in &input.allocations {
            let rec_id = parse_uuid(&alloc_in.receivable_id, "Recebível")?;
            if !seen.insert(rec_id) {
                return Err(AppError::validation("Recebível repetido nas alocações do pagamento"));
            }
            let mut rec = self
                .storage
                .find_receivable_by_id(rec_id)?
                .ok_or_else(|| AppError::not_found("Recebível não encontrado"))?;
            match patient_id {
                Some(pid) if pid != rec.patient_id => {
                    return Err(AppError::validation(
                        "Todos os recebíveis de um pagamento devem ser do mesmo paciente",
                    ));
                }
                None => patient_id = Some(rec.patient_id),
                _ => {}
            }
            if rec.status == "CANCELLED" {
                return Err(AppError::validation("Recebível cancelado não pode receber pagamento"));
            }
            let outstanding = outstanding_cents(&rec);
            if outstanding <= 0 {
                return Err(AppError::validation("Recebível já está quitado"));
            }
            if alloc_in.amount_cents <= 0 || alloc_in.amount_cents > outstanding {
                return Err(AppError::validation(format!(
                    "Valor alocado inválido para o recebível {} (em aberto: {})",
                    rec.description,
                    format_brl(outstanding)
                )));
            }
            total_amount = total_amount
                .checked_add(alloc_in.amount_cents)
                .filter(|v| *v <= FINANCE_MAX_AMOUNT_CENTS)
                .ok_or_else(|| AppError::validation("Valor total do pagamento excede o limite permitido"))?;
            let allocation_id = Uuid::new_v4();
            let allocation_idx = allocations.len();
            allocations.push(PaymentAllocationRecord {
                id: allocation_id,
                payment_id,
                receivable_id: rec.id,
                allocated_cents: alloc_in.amount_cents,
                discount_cents: 0,
                created_at: now,
            });
            rec.paid_cents = rec
                .paid_cents
                .checked_add(alloc_in.amount_cents)
                .ok_or_else(|| AppError::validation("Valor pago excede o limite permitido"))?;
            rec.updated_at = now;
            let room = outstanding - alloc_in.amount_cents;
            let budget_id = rec.budget_id;
            pending_receivables.push((rec, room, allocation_idx));
            commissions.extend(self.build_cash_commissions_for_allocation(
                budget_id,
                alloc_in.amount_cents,
                fee_bps,
                allocation_id,
                now,
            )?);
        }
        let discount_cents = input.discount_cents;
        if discount_cents > 0 {
            let rooms: Vec<i64> = pending_receivables.iter().map(|(_, room, _)| *room).collect();
            let total_room = rooms
                .iter()
                .try_fold(0i64, |acc, v| acc.checked_add(*v))
                .ok_or_else(|| AppError::validation("Valores do pagamento excedem o limite permitido"))?;
            if discount_cents > total_room {
                return Err(AppError::validation(format!(
                    "Desconto ({}) maior que o saldo em aberto dos recebíveis selecionados ({})",
                    format_brl(discount_cents),
                    format_brl(total_room)
                )));
            }
            let shares = allocate_discount_proportionally(&rooms, Money::from_cents(discount_cents))?;
            for ((mut rec, _room, allocation_idx), share) in
                pending_receivables.into_iter().zip(shares)
            {
                let share_cents = share.cents();
                rec.paid_cents = rec
                    .paid_cents
                    .checked_add(share_cents)
                    .ok_or_else(|| AppError::validation("Valor pago excede o limite permitido"))?;
                rec.status = if rec.paid_cents >= rec.amount_cents {
                    "PAID".to_string()
                } else {
                    "PARTIAL".to_string()
                };
                allocations[allocation_idx].discount_cents = share_cents;
                receivables_update.push(rec);
            }
        } else {
            for (mut rec, _room, _allocation_idx) in pending_receivables {
                rec.status = if rec.paid_cents >= rec.amount_cents {
                    "PAID".to_string()
                } else {
                    "PARTIAL".to_string()
                };
                receivables_update.push(rec);
            }
        }
        let patient_id = patient_id.ok_or_else(|| AppError::validation("Paciente do pagamento não informado"))?;
        let fee_cents = mul_div_round_half_away(total_amount as i128, fee_bps as i128, 10_000);
        let net_amount = total_amount - fee_cents;

        let payment = PaymentRecord {
            id: payment_id,
            receipt_number: String::new(),
            patient_id,
            received_at: now,
            amount_cents: total_amount,
            discount_cents,
            card_fee_bps: fee_bps,
            net_amount_cents: net_amount,
            method: method.name.clone(),
            reference,
            notes,
            reversed_by_payment_id: None,
            reversal_of_payment_id: None,
            cash_session_id: Some(session.id),
            created_by: Some(actor.id),
            created_at: now,
        };
        let tx = PaymentTx {
            payment,
            allocations,
            receivables_update,
            original_update: None,
            commissions_insert: commissions,
            commissions_cancel: Vec::new(),
        };
        let receipt = self.storage.insert_payment_tx(&tx)?;
        let summary = if discount_cents > 0 {
            format!(
                "Pagamento recebido ({receipt}): {} via {} (desconto {})",
                format_brl(total_amount),
                method.name,
                format_brl(discount_cents)
            )
        } else {
            format!(
                "Pagamento recebido ({receipt}): {} via {}",
                format_brl(total_amount),
                method.name
            )
        };
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Payment,
            "payment",
            Some(payment_id.to_string()),
            summary,
        );
        audit.after_json = Some(
            json!({
                "payment_id": payment_id.to_string(),
                "receipt_number": receipt,
                "amount_cents": total_amount,
                "discount_cents": discount_cents,
                "fee_bps": fee_bps,
                "net_amount_cents": net_amount,
                "method": method.name,
                "cash_session_id": session.id.to_string(),
                "allocations_count": input.allocations.len(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.load_payment_dto(payment_id)
    }

    pub fn reverse_payment(&self, input: PaymentRefundInput) -> AppResult<PaymentDto> {
        let actor = self.require_permission(Permission::FinancialReverse)?;
        let original_id = parse_uuid(&input.payment_id, "Pagamento")?;
        let now = self.now();
        let session = self.require_open_session()?;
        let original = self
            .storage
            .find_payment_by_id(original_id)?
            .ok_or_else(|| AppError::not_found("Pagamento não encontrado"))?;
        if original.amount_cents <= 0 {
            return Err(AppError::validation("Estornos não podem ser estornados"));
        }
        if original.reversed_by_payment_id.is_some() {
            return Err(AppError::conflict("Este pagamento já foi estornado"));
        }
        let original_allocations = self.storage.list_all_allocations_for_payment(original.id)?;
        if original_allocations.is_empty() {
            return Err(AppError::validation("Pagamento sem alocações não pode ser estornado"));
        }
        let reason = opt_text(&input.reason, "Motivo do estorno", 300)?;

        let reversal_id = Uuid::new_v4();
        let mut allocations: Vec<PaymentAllocationRecord> = Vec::new();
        let mut reversal_alloc_by_original: HashMap<Uuid, Uuid> = HashMap::new();
        let mut receivables_update: Vec<ReceivableRecord> = Vec::new();
        for a in &original_allocations {
            let mut rec = self
                .storage
                .find_receivable_by_id(a.receivable_id)?
                .ok_or_else(|| AppError::not_found("Recebível do pagamento não encontrado"))?;
            rec.paid_cents = (rec.paid_cents - a.allocated_cents - a.discount_cents).max(0);
            rec.status = if rec.paid_cents <= 0 {
                "PENDING".to_string()
            } else if rec.paid_cents >= rec.amount_cents {
                "PAID".to_string()
            } else {
                "PARTIAL".to_string()
            };
            rec.updated_at = now;
            let rev_alloc_id = Uuid::new_v4();
            reversal_alloc_by_original.insert(a.id, rev_alloc_id);
            allocations.push(PaymentAllocationRecord {
                id: rev_alloc_id,
                payment_id: reversal_id,
                receivable_id: a.receivable_id,
                allocated_cents: -a.allocated_cents,
                discount_cents: -a.discount_cents,
                created_at: now,
            });
            receivables_update.push(rec);
        }

        let original_commissions = self.storage.list_commissions_by_payment(original.id)?;
        let mut commissions_insert: Vec<DentistCommissionRecord> = Vec::new();
        let mut commissions_cancel: Vec<Uuid> = Vec::new();
        for c in &original_commissions {
            if c.status == "CANCELLED" {
                continue;
            }
            if c.status == "PAID" {
                let rev_alloc = c.payment_allocation_id.and_then(|id| reversal_alloc_by_original.get(&id).copied());
                commissions_insert.push(DentistCommissionRecord {
                    id: Uuid::new_v4(),
                    dentist_id: c.dentist_id,
                    dentist_name: c.dentist_name.clone(),
                    budget_item_id: c.budget_item_id,
                    procedure_name: c.procedure_name.clone(),
                    payment_allocation_id: rev_alloc,
                    base_amount_cents: -c.base_amount_cents,
                    lab_deduction_cents: -c.lab_deduction_cents,
                    card_fee_deduction_cents: -c.card_fee_deduction_cents,
                    commission_bps: c.commission_bps,
                    commission_amount_cents: -c.commission_amount_cents,
                    status: "READY".to_string(),
                    payout_id: None,
                    notes: Some(format!("Ajuste de estorno do recibo {}", original.receipt_number)),
                    created_at: now,
                });
            } else {
                commissions_cancel.push(c.id);
            }
        }

        let mut original_update = original.clone();
        original_update.reversed_by_payment_id = Some(reversal_id);
        let reversal_notes = match &reason {
            Some(r) => format!("Estorno do recibo {}: {r}", original.receipt_number),
            None => format!("Estorno do recibo {}", original.receipt_number),
        };
        let reversal = PaymentRecord {
            id: reversal_id,
            receipt_number: String::new(),
            patient_id: original.patient_id,
            received_at: now,
            amount_cents: -original.amount_cents,
            discount_cents: -original.discount_cents,
            card_fee_bps: original.card_fee_bps,
            net_amount_cents: -original.net_amount_cents,
            method: original.method.clone(),
            reference: Some(format!("Estorno {}", original.receipt_number)),
            notes: Some(reversal_notes),
            reversed_by_payment_id: None,
            reversal_of_payment_id: Some(original.id),
            cash_session_id: Some(session.id),
            created_by: Some(actor.id),
            created_at: now,
        };
        let tx = PaymentTx {
            payment: reversal,
            allocations,
            receivables_update,
            original_update: Some(original_update),
            commissions_insert,
            commissions_cancel,
        };
        let receipt = self.storage.insert_payment_tx(&tx)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Refund,
            "payment",
            Some(reversal_id.to_string()),
            format!(
                "Estorno do recibo {} ({receipt}): {}",
                original.receipt_number,
                format_brl(-original.amount_cents)
            ),
        );
        audit.after_json = Some(
            json!({
                "payment_id": reversal_id.to_string(),
                "original_payment_id": original.id.to_string(),
                "receipt_number": receipt,
                "original_receipt_number": original.receipt_number,
                "amount_cents": -original.amount_cents,
                "cash_session_id": session.id.to_string(),
                "has_reason": reason.is_some(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.load_payment_dto(reversal_id)
    }
}

// ---------------------------------------------------------------------------
// Caixa
// ---------------------------------------------------------------------------

const PDF_FILL: [u8; 3] = [241, 245, 249];
const PDF_BORDER: [u8; 3] = [203, 213, 225];
const PDF_TEXT: [u8; 3] = [31, 41, 55];

fn checked_sum(values: impl Iterator<Item = i64>) -> AppResult<i64> {
    let mut total: i64 = 0;
    for v in values {
        total = total
            .checked_add(v)
            .ok_or_else(|| AppError::validation("Valores excedem o limite permitido"))?;
    }
    Ok(total)
}

/// Pagamentos, despesas, total recebido, líquido, dinheiro recebido e despesas em dinheiro da sessão.
type CashTotals = (Vec<PaymentRow>, Vec<ExpenseRecord>, i64, i64, i64, i64);

impl AppCore {
    fn load_clinic_for_pdf(&self) -> AppResult<ClinicRecord> {
        self.storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))
    }

    fn cash_totals(&self, session_id: Uuid) -> AppResult<CashTotals> {
        let payments = self.storage.list_payments(None, Some(session_id), None, None)?;
        let expenses = self.storage.list_expenses_by_session(session_id)?;
        let payments_total = checked_sum(payments.iter().map(|p| p.record.amount_cents))?;
        let payments_net = checked_sum(payments.iter().map(|p| p.record.net_amount_cents))?;
        let cash_payments = checked_sum(
            payments
                .iter()
                .filter(|p| is_cash_method(&p.record.method))
                .map(|p| p.record.amount_cents),
        )?;
        let cash_expenses = checked_sum(
            expenses
                .iter()
                .filter(|e| e.status == "PAID" && e.method.as_deref().map(is_cash_method).unwrap_or(false))
                .map(|e| e.amount_cents),
        )?;
        Ok((payments, expenses, payments_total, payments_net, cash_payments, cash_expenses))
    }

    fn cash_movement_totals(&self, session_id: Uuid) -> AppResult<(Vec<CashMovementRecord>, i64, i64)> {
        let movements = self.storage.list_cash_movements(session_id)?;
        let mut sangria: i64 = 0;
        let mut suprimento: i64 = 0;
        for m in &movements {
            match m.kind.as_str() {
                "SANGRIA" => {
                    sangria = sangria
                        .checked_add(m.amount_cents)
                        .ok_or_else(|| AppError::validation("Valores do caixa excedem o limite permitido"))?;
                }
                "SUPRIMENTO" => {
                    suprimento = suprimento
                        .checked_add(m.amount_cents)
                        .ok_or_else(|| AppError::validation("Valores do caixa excedem o limite permitido"))?;
                }
                _ => {}
            }
        }
        Ok((movements, sangria, suprimento))
    }

    fn cash_expected(
        opening: i64,
        cash_payments: i64,
        cash_expenses: i64,
        sangria: i64,
        suprimento: i64,
    ) -> AppResult<i64> {
        opening
            .checked_add(cash_payments)
            .and_then(|v| v.checked_add(suprimento))
            .and_then(|v| v.checked_sub(cash_expenses))
            .and_then(|v| v.checked_sub(sangria))
            .ok_or_else(|| AppError::validation("Valores do caixa excedem o limite permitido"))
    }

    fn cash_session_dto(&self, session: CashSessionRecord) -> AppResult<CashSessionDto> {
        let (payments, expenses, payments_total, payments_net, cash_payments, cash_expenses) =
            self.cash_totals(session.id)?;
        let (movements, cash_sangria, cash_suprimento) = self.cash_movement_totals(session.id)?;
        let mut payment_dtos = Vec::with_capacity(payments.len());
        for row in payments {
            let id = row.record.id;
            let allocations = self
                .storage
                .list_payment_allocations(id)?
                .into_iter()
                .map(allocation_row_to_dto)
                .collect();
            payment_dtos.push(payment_to_dto(row, allocations));
        }
        let today = self.finance_today();
        let expense_dtos: Vec<ExpenseDto> = expenses.into_iter().map(|e| expense_to_dto(e, today)).collect();
        let expected = match session.expected_closing_cents {
            Some(v) => v,
            None => Self::cash_expected(
                session.opening_balance_cents,
                cash_payments,
                cash_expenses,
                cash_sangria,
                cash_suprimento,
            )?,
        };
        let difference = session.counted_closing_cents.map(|c| c - expected);
        let payments_count = payment_dtos.len() as i64;
        let expenses_count = expense_dtos.len() as i64;
        let movement_dtos: Vec<CashMovementDto> = movements
            .into_iter()
            .map(|m| CashMovementDto {
                id: m.id.to_string(),
                kind: m.kind,
                amount_cents: m.amount_cents,
                reason: m.reason,
                created_by_name: m.created_by_name,
                created_at: to_iso_utc(m.created_at),
            })
            .collect();
        Ok(CashSessionDto {
            id: session.id.to_string(),
            opened_at: to_iso_utc(session.opened_at),
            closed_at: session.closed_at.map(to_iso_utc),
            opened_by_name: session.opened_by_name,
            closed_by_name: session.closed_by_name,
            opening_balance_cents: session.opening_balance_cents,
            expected_closing_cents: expected,
            counted_closing_cents: session.counted_closing_cents,
            difference_cents: difference,
            payments_total_cents: payments_total,
            payments_net_cents: payments_net,
            cash_payments_cents: cash_payments,
            expenses_paid_cents: cash_expenses,
            payments_count,
            expenses_count,
            notes: session.notes,
            status: session.status,
            cash_sangria_cents: cash_sangria,
            cash_suprimento_cents: cash_suprimento,
            movements: movement_dtos,
            payments: payment_dtos,
            expenses: expense_dtos,
        })
    }

    pub fn current_cash_session(&self) -> AppResult<Option<CashSessionDto>> {
        self.require_permission(Permission::FinancialView)?;
        match self.storage.find_open_cash_session()? {
            Some(s) => Ok(Some(self.cash_session_dto(s)?)),
            None => Ok(None),
        }
    }

    pub fn open_cash_session(&self, input: CashSessionOpenInput) -> AppResult<CashSessionDto> {
        let actor = self.require_any_permission(&[
            Permission::FinancialManageCash,
            Permission::FinancialCashOperator,
        ])?;
        if !(0..=FINANCE_MAX_AMOUNT_CENTS).contains(&input.opening_balance_cents) {
            return Err(AppError::validation("Saldo inicial do caixa inválido"));
        }
        if self.storage.find_open_cash_session()?.is_some() {
            return Err(AppError::conflict("Já existe um caixa aberto; feche-o antes de abrir outro"));
        }
        let now = self.now();
        let session = CashSessionRecord {
            id: Uuid::new_v4(),
            opened_at: now,
            closed_at: None,
            opened_by: Some(actor.id),
            opened_by_name: Some(actor.display_name.clone()),
            closed_by: None,
            closed_by_name: None,
            opening_balance_cents: input.opening_balance_cents,
            expected_closing_cents: None,
            counted_closing_cents: None,
            notes: None,
            status: "ABERTO".to_string(),
        };
        self.storage.insert_cash_session(&session)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "cash_session",
            Some(session.id.to_string()),
            format!(
                "Caixa aberto com saldo inicial {}",
                format_brl(input.opening_balance_cents)
            ),
        );
        self.storage.append_audit(&audit)?;
        self.cash_session_dto(session)
    }

    pub fn close_cash_session(&self, input: CashSessionCloseInput) -> AppResult<CashSessionDto> {
        let actor = self.require_any_permission(&[
            Permission::FinancialManageCash,
            Permission::FinancialCashOperator,
        ])?;
        let mut session = self
            .storage
            .find_open_cash_session()?
            .ok_or_else(|| AppError::validation("Não há caixa aberto para fechar"))?;
        if !(0..=FINANCE_MAX_AMOUNT_CENTS).contains(&input.counted_closing_cents) {
            return Err(AppError::validation("Valor contado inválido"));
        }
        let notes = opt_text(&input.notes, "Observações do fechamento", 500)?;
        let (_, _, _, _, cash_payments, cash_expenses) = self.cash_totals(session.id)?;
        let (_, cash_sangria, cash_suprimento) = self.cash_movement_totals(session.id)?;
        let expected = Self::cash_expected(
            session.opening_balance_cents,
            cash_payments,
            cash_expenses,
            cash_sangria,
            cash_suprimento,
        )?;
        let now = self.now();
        session.closed_at = Some(now);
        session.closed_by = Some(actor.id);
        session.closed_by_name = Some(actor.display_name.clone());
        session.expected_closing_cents = Some(expected);
        session.counted_closing_cents = Some(input.counted_closing_cents);
        session.notes = notes;
        session.status = "FECHADO".to_string();
        self.storage.update_cash_session(&session)?;
        let diff = input.counted_closing_cents - expected;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "cash_session",
            Some(session.id.to_string()),
            format!(
                "Caixa fechado: esperado {}, contado {}, diferença {}",
                format_brl(expected),
                format_brl(input.counted_closing_cents),
                format_brl(diff)
            ),
        );
        audit.after_json = Some(
            json!({
                "cash_session_id": session.id.to_string(),
                "expected_closing_cents": expected,
                "counted_closing_cents": input.counted_closing_cents,
                "difference_cents": diff,
                "cash_payments_cents": cash_payments,
                "cash_expenses_cents": cash_expenses,
                "cash_sangria_cents": cash_sangria,
                "cash_suprimento_cents": cash_suprimento,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.cash_session_dto(session)
    }

    pub fn register_cash_movement(&self, input: CashMovementInput) -> AppResult<CashSessionDto> {
        let actor = self.require_any_permission(&[
            Permission::FinancialManageCash,
            Permission::FinancialCashOperator,
        ])?;
        let kind = input.kind.trim().to_uppercase();
        if kind != "SANGRIA" && kind != "SUPRIMENTO" {
            return Err(AppError::validation("Tipo de movimentação inválido (use SANGRIA ou SUPRIMENTO)"));
        }
        if input.amount_cents <= 0 || input.amount_cents > FINANCE_MAX_AMOUNT_CENTS {
            return Err(AppError::validation("Valor da movimentação inválido"));
        }
        let reason = required_text(&input.reason, "Motivo da movimentação", 300)?;
        let session = self
            .storage
            .find_open_cash_session()?
            .ok_or_else(|| AppError::validation("Abra o caixa antes de registrar sangria ou suprimento"))?;
        let now = self.now();
        let record = CashMovementRecord {
            id: Uuid::new_v4(),
            session_id: session.id,
            kind: kind.clone(),
            amount_cents: input.amount_cents,
            reason: reason.clone(),
            created_by: Some(actor.id),
            created_by_name: Some(actor.display_name.clone()),
            created_at: now,
        };
        self.storage.insert_cash_movement(&record)?;
        let label = if kind == "SANGRIA" { "Sangria" } else { "Suprimento" };
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "cash_session",
            Some(session.id.to_string()),
            format!("{label} de caixa: {} — {}", format_brl(record.amount_cents), reason),
        );
        audit.after_json = Some(
            json!({
                "cash_session_id": session.id.to_string(),
                "kind": kind,
                "amount_cents": record.amount_cents,
                "reason": reason,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        let reloaded = self
            .storage
            .find_cash_session_by_id(session.id)?
            .ok_or_else(|| AppError::not_found("Sessão de caixa não encontrada"))?;
        self.cash_session_dto(reloaded)
    }

    pub fn list_cash_sessions(&self, limit: Option<i64>) -> AppResult<Vec<CashSessionSummaryDto>> {
        self.require_permission(Permission::FinancialView)?;
        let rows = self.storage.list_cash_sessions(limit.unwrap_or(50))?;
        let mut out = Vec::with_capacity(rows.len());
        for s in rows {
            let (payments, expenses, payments_total, _, cash_payments, cash_expenses) = self.cash_totals(s.id)?;
            let (_, cash_sangria, cash_suprimento) = self.cash_movement_totals(s.id)?;
            let live_expected = Self::cash_expected(
                s.opening_balance_cents,
                cash_payments,
                cash_expenses,
                cash_sangria,
                cash_suprimento,
            )
            .ok();
            let expected = s.expected_closing_cents.or(live_expected);
            let difference = match (s.counted_closing_cents, expected) {
                (Some(c), Some(e)) => Some(c - e),
                _ => None,
            };
            out.push(CashSessionSummaryDto {
                id: s.id.to_string(),
                opened_at: to_iso_utc(s.opened_at),
                closed_at: s.closed_at.map(to_iso_utc),
                opened_by_name: s.opened_by_name,
                closed_by_name: s.closed_by_name,
                opening_balance_cents: s.opening_balance_cents,
                expected_closing_cents: expected,
                counted_closing_cents: s.counted_closing_cents,
                difference_cents: difference,
                payments_total_cents: payments_total,
                expenses_total_cents: checked_sum(expenses.iter().map(|e| e.amount_cents))?,
                payments_count: payments.len() as i64,
                expenses_count: expenses.len() as i64,
                notes: s.notes,
                status: s.status,
            });
        }
        Ok(out)
    }

    pub fn get_cash_session(&self, id: &str) -> AppResult<CashSessionDto> {
        self.require_permission(Permission::FinancialView)?;
        let session_id = parse_uuid(id, "Sessão de caixa")?;
        let session = self
            .storage
            .find_cash_session_by_id(session_id)?
            .ok_or_else(|| AppError::not_found("Sessão de caixa não encontrada"))?;
        self.cash_session_dto(session)
    }

    pub fn cash_session_pdf(&self, id: &str) -> AppResult<PdfArtifactDto> {
        let actor = self.require_permission(Permission::FinancialView)?;
        let dto = self.get_cash_session(id)?;
        let clinic = self.load_clinic_for_pdf()?;
        let opened = dto
            .opened_at
            .parse::<DateTime<Utc>>()
            .map_err(|_| AppError::internal("Data de abertura inválida"))?;
        let title = "Fechamento de caixa";
        let art = self.resolve_art_for(
            "RECIBOS_ENTREGA",
            title,
            &ArtGenCtx { clinic: &clinic, clinic_cfo: None, dentist: None, patient: None, now: self.now() },
        )?;
        let mut doc = self.themed_builder(
            &art,
            clinic_pdf_subtitle(&clinic),
            clinic.rodape_pdf.clone().unwrap_or_default(),
            String::new(),
            String::new(),
            "Conferência de caixa gerada pelo OdontoClinic Pro. Confira os valores antes de arquivar.",
            false,
            None,
        );
        doc.title(title);
        doc.muted_line(
            &format!(
                "Sessão aberta em {} · {}",
                format_datetime_br(opened),
                if dto.status == "ABERTO" { "Em aberto" } else { "Fechada" }
            ),
            9.0,
        );
        doc.spacer(6.0);
        let mut lines = vec![
            format!("Saldo inicial: {}", format_brl(dto.opening_balance_cents)),
            format!("Recebimentos no período: {}", format_brl(dto.payments_total_cents)),
            format!("Recebimentos líquidos (após taxas): {}", format_brl(dto.payments_net_cents)),
            format!("Recebimentos em dinheiro: {}", format_brl(dto.cash_payments_cents)),
            format!("Suprimentos: {}", format_brl(dto.cash_suprimento_cents)),
            format!("Sangrias: {}", format_brl(dto.cash_sangria_cents)),
            format!("Despesas pagas em dinheiro: {}", format_brl(dto.expenses_paid_cents)),
            format!("Valor esperado na gaveta: {}", format_brl(dto.expected_closing_cents)),
        ];
        if let Some(counted) = dto.counted_closing_cents {
            lines.push(format!("Valor contado: {}", format_brl(counted)));
        }
        if let Some(diff) = dto.difference_cents {
            let label = if diff == 0 {
                "Sem diferença".to_string()
            } else if diff > 0 {
                format!("Diferença (sobra): {}", format_brl(diff))
            } else {
                format!("Diferença (falta): {}", format_brl(diff))
            };
            lines.push(label);
        }
        if let Some(name) = dto.opened_by_name.as_deref() {
            lines.push(format!("Aberto por: {name}"));
        }
        if let Some(name) = dto.closed_by_name.as_deref() {
            lines.push(format!("Fechado por: {name}"));
        }
        doc.boxed(Some("Resumo do caixa"), &lines, PDF_FILL, PDF_BORDER, PDF_TEXT, PDF_TEXT);
        doc.spacer(4.0);
        doc.heading("Recebimentos da sessão", 11.0);
        if dto.payments.is_empty() {
            doc.muted_line("Nenhum recebimento registrado nesta sessão.", 9.5);
        } else {
            for p in &dto.payments {
                let when = p
                    .received_at
                    .parse::<DateTime<Utc>>()
                    .map(|d| to_display_tz(d).format("%d/%m/%Y %H:%M").to_string())
                    .unwrap_or_default();
                let kind = if p.reversal_of_payment_id.is_some() { "Estorno" } else { "Pagamento" };
                doc.paragraph(
                    &format!(
                        "{when} · {kind} {recibo} · {paciente} · {metodo} · {valor}",
                        recibo = p.receipt_number,
                        paciente = p.patient_name,
                        metodo = p.method,
                        valor = format_brl(p.amount_cents)
                    ),
                    9.5,
                    false,
                );
            }
        }
        doc.spacer(4.0);
        doc.heading("Sangrias e suprimentos", 11.0);
        if dto.movements.is_empty() {
            doc.muted_line("Nenhuma sangria ou suprimento registrado nesta sessão.", 9.5);
        } else {
            for m in &dto.movements {
                let when = m
                    .created_at
                    .parse::<DateTime<Utc>>()
                    .map(|d| to_display_tz(d).format("%d/%m/%Y %H:%M").to_string())
                    .unwrap_or_default();
                let kind = if m.kind == "SANGRIA" { "Sangria" } else { "Suprimento" };
                doc.paragraph(
                    &format!("{when} · {kind} · {} · {}", format_brl(m.amount_cents), m.reason),
                    9.5,
                    false,
                );
            }
        }
        doc.spacer(4.0);
        doc.heading("Despesas pagas na sessão", 11.0);
        if dto.expenses.is_empty() {
            doc.muted_line("Nenhuma despesa paga nesta sessão.", 9.5);
        } else {
            for e in &dto.expenses {
                doc.paragraph(
                    &format!(
                        "{} · {} · {} · {}",
                        expense_category_label(&e.category),
                        e.description,
                        e.method.clone().unwrap_or_else(|| "—".to_string()),
                        format_brl(e.amount_cents)
                    ),
                    9.5,
                    false,
                );
            }
        }
        if let Some(notes) = dto.notes.as_deref().filter(|s| !s.trim().is_empty()) {
            doc.spacer(6.0);
            doc.heading("Observações", 11.0);
            doc.paragraph(notes, 9.5, false);
        }
        doc.spacer(10.0);
        doc.callout(
            "Conferência",
            "Este documento registra os valores da sessão de caixa. Guarde-o junto aos recibos do período.",
            CalloutTone::Info,
        );
        let pdf_bytes = doc.finish();
        let file_name = format!(
            "fechamento-caixa-{}-{}.pdf",
            opened.format("%Y-%m-%d"),
            &dto.id[..8.min(dto.id.len())]
        );
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "cash_session",
            Some(dto.id.clone()),
            "PDF de fechamento de caixa gerado".to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(artifact(file_name, pdf_bytes))
    }
}

// ---------------------------------------------------------------------------
// Despesas
// ---------------------------------------------------------------------------

impl AppCore {
    pub fn list_expenses(&self, filter: ExpenseFilter) -> AppResult<Vec<ExpenseDto>> {
        self.require_permission(Permission::FinancialView)?;
        let status = match filter.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let up = raw.to_uppercase();
                if !EXPENSE_STATUSES.contains(&up.as_str()) {
                    return Err(AppError::validation("Status de despesa inválido"));
                }
                Some(up)
            }
            None => None,
        };
        let from_due = match filter.from_due.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_date(raw, "Vencimento inicial")?.format("%Y-%m-%d").to_string()),
            None => None,
        };
        let to_due = match filter.to_due.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_date(raw, "Vencimento final")?.format("%Y-%m-%d").to_string()),
            None => None,
        };
        if let (Some(a), Some(b)) = (&from_due, &to_due) {
            if a > b {
                return Err(AppError::validation("Período de vencimento inválido"));
            }
        }
        let today = self.finance_today();
        let rows = self.storage.list_expenses(status.as_deref())?;
        let out = rows
            .into_iter()
            .map(|e| expense_to_dto(e, today))
            .filter(|dto| {
                if let Some(from) = &from_due {
                    if &dto.due_date < from {
                        return false;
                    }
                }
                if let Some(to) = &to_due {
                    if &dto.due_date > to {
                        return false;
                    }
                }
                true
            })
            .collect();
        Ok(out)
    }

    fn load_expense_dto(&self, id: Uuid) -> AppResult<ExpenseDto> {
        let rec = self
            .storage
            .find_expense_by_id(id)?
            .ok_or_else(|| AppError::not_found("Despesa não encontrada"))?;
        Ok(expense_to_dto(rec, self.finance_today()))
    }

    pub fn save_expense(&self, input: ExpenseInput) -> AppResult<ExpenseDto> {
        let actor = self.require_permission(Permission::FinancialManageExpenses)?;
        let now = self.now();
        let description = required_text(&input.description, "Descrição", 180)?;
        let category = input.category.trim().to_uppercase();
        if !EXPENSE_CATEGORIES.contains(&category.as_str()) {
            return Err(AppError::validation("Categoria de despesa inválida"));
        }
        let supplier = opt_text(&input.supplier, "Fornecedor", 120)?;
        if input.amount_cents <= 0 || input.amount_cents > FINANCE_MAX_AMOUNT_CENTS {
            return Err(AppError::validation("Valor da despesa deve ser maior que zero"));
        }
        let due_date = parse_date(&input.due_date, "Vencimento")?.format("%Y-%m-%d").to_string();
        let recurrence = match input.recurrence.trim().to_uppercase() {
            ref r if r.is_empty() => "NONE".to_string(),
            ref r if EXPENSE_RECURRENCES.contains(&r.as_str()) => r.clone(),
            _ => return Err(AppError::validation("Recorrência da despesa inválida")),
        };
        let dentist_id = match input.dentist_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let id = parse_uuid(raw, "Dentista")?;
                self.storage
                    .find_dentist_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
                Some(id)
            }
            None => None,
        };
        let notes = opt_text(&input.notes, "Observações", 500)?;

        let existing = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let id = parse_uuid(raw, "Despesa")?;
                let found = self
                    .storage
                    .find_expense_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Despesa não encontrada"))?;
                if found.status != "PENDING" {
                    return Err(AppError::validation("Somente despesas pendentes podem ser editadas"));
                }
                Some(found)
            }
            None => None,
        };

        let (record, is_update) = match existing {
            Some(old) => (
                ExpenseRecord {
                    description,
                    category,
                    supplier,
                    amount_cents: input.amount_cents,
                    due_date,
                    recurrence: Some(recurrence),
                    dentist_id,
                    notes,
                    updated_at: now,
                    ..old
                },
                true,
            ),
            None => (
                ExpenseRecord {
                    id: Uuid::new_v4(),
                    description,
                    category,
                    supplier,
                    amount_cents: input.amount_cents,
                    due_date,
                    paid_at: None,
                    method: None,
                    status: "PENDING".to_string(),
                    recurrence: Some(recurrence),
                    dentist_id,
                    dentist_name: None,
                    cash_session_id: None,
                    notes,
                    created_by: Some(actor.id),
                    created_by_name: Some(actor.display_name.clone()),
                    created_at: now,
                    updated_at: now,
                },
                false,
            ),
        };
        if is_update {
            self.storage.update_expense(&record)?;
        } else {
            self.storage.insert_expense(&record)?;
        }
        let audit = self.make_audit(
            Some(&actor),
            if is_update { AuditAction::Update } else { AuditAction::Create },
            "expense",
            Some(record.id.to_string()),
            format!(
                "Despesa {}: {} ({})",
                if is_update { "atualizada" } else { "criada" },
                expense_category_label(&record.category),
                format_brl(record.amount_cents)
            ),
        );
        self.storage.append_audit(&audit)?;
        self.load_expense_dto(record.id)
    }

    pub fn pay_expense(&self, input: ExpensePayInput) -> AppResult<ExpenseDto> {
        let actor = self.require_permission(Permission::FinancialManageExpenses)?;
        let id = parse_uuid(&input.id, "Despesa")?;
        let mut expense = self
            .storage
            .find_expense_by_id(id)?
            .ok_or_else(|| AppError::not_found("Despesa não encontrada"))?;
        if expense.status != "PENDING" {
            return Err(AppError::validation("Somente despesas pendentes podem ser pagas"));
        }
        let session = self.require_open_session()?;
        let method = self.find_payment_method(&input.method_id)?;
        let now = self.now();
        expense.paid_at = Some(now);
        expense.method = Some(method.name.clone());
        expense.status = "PAID".to_string();
        expense.cash_session_id = Some(session.id);
        expense.updated_at = now;
        self.storage.update_expense(&expense)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "expense",
            Some(expense.id.to_string()),
            format!(
                "Despesa paga: {} via {} (sessão de caixa {})",
                format_brl(expense.amount_cents),
                method.name,
                session.id
            ),
        );
        self.storage.append_audit(&audit)?;
        self.load_expense_dto(expense.id)
    }

    pub fn cancel_expense(&self, input: ExpenseCancelInput) -> AppResult<ExpenseDto> {
        let actor = self.require_permission(Permission::FinancialManageExpenses)?;
        let id = parse_uuid(&input.id, "Despesa")?;
        let mut expense = self
            .storage
            .find_expense_by_id(id)?
            .ok_or_else(|| AppError::not_found("Despesa não encontrada"))?;
        if expense.status != "PENDING" {
            return Err(AppError::validation("Somente despesas pendentes podem ser canceladas"));
        }
        expense.status = "CANCELLED".to_string();
        expense.updated_at = self.now();
        self.storage.update_expense(&expense)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "expense",
            Some(expense.id.to_string()),
            format!("Despesa cancelada: {}", format_brl(expense.amount_cents)),
        );
        self.storage.append_audit(&audit)?;
        self.load_expense_dto(expense.id)
    }
}

// ---------------------------------------------------------------------------
// Comissões, repasses e extrato
// ---------------------------------------------------------------------------

fn bps_label(bps: i64) -> String {
    let sign = if bps < 0 { "-" } else { "" };
    let abs = bps.abs();
    format!("{sign}{},{:02}%", abs / 100, abs % 100)
}

fn date_br_from_iso(iso: &str) -> String {
    NaiveDate::parse_from_str(iso.trim(), "%Y-%m-%d")
        .map(|d| d.format("%d/%m/%Y").to_string())
        .unwrap_or_else(|_| iso.to_string())
}

impl AppCore {
    fn commission_scope(&self, requested: Option<&str>) -> AppResult<(UserRecord, Option<Uuid>)> {
        let actor = self.require_any_permission(&[Permission::CommissionsManage, Permission::CommissionsViewOwn])?;
        let requested_id = match requested.map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Dentista")?),
            None => None,
        };
        if actor.role.can(Permission::CommissionsManage) {
            if let Some(id) = requested_id {
                self.storage
                    .find_dentist_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
            }
            Ok((actor, requested_id))
        } else {
            let own = actor
                .dentist_id
                .ok_or_else(|| AppError::forbidden("Usuário não está vinculado a um dentista"))?;
            if let Some(req_id) = requested_id {
                if req_id != own {
                    return Err(AppError::forbidden("Você só pode acessar suas próprias comissões"));
                }
            }
            Ok((actor, Some(own)))
        }
    }

    pub fn list_commissions(&self, filter: CommissionFilter) -> AppResult<Vec<DentistCommissionDto>> {
        let (_, dentist_id) = self.commission_scope(filter.dentist_id.as_deref())?;
        let status = match filter.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let up = raw.to_uppercase();
                if !COMMISSION_STATUSES.contains(&up.as_str()) {
                    return Err(AppError::validation("Status de comissão inválido"));
                }
                Some(up)
            }
            None => None,
        };
        let from = match filter.from_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(display_local_to_utc(parse_date(raw, "Data inicial")?, 0, 0)?),
            None => None,
        };
        let to_excl = match filter.to_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let date = parse_date(raw, "Data final")?;
                let next = date
                    .succ_opt()
                    .ok_or_else(|| AppError::validation("Data final inválida"))?;
                Some(display_local_to_utc(next, 0, 0)?)
            }
            None => None,
        };
        let rows = self.storage.list_commissions(dentist_id, status.as_deref())?;
        Ok(rows
            .into_iter()
            .filter(|c| {
                if let Some(f) = from {
                    if c.created_at < f {
                        return false;
                    }
                }
                if let Some(t) = to_excl {
                    if c.created_at >= t {
                        return false;
                    }
                }
                true
            })
            .map(commission_to_dto)
            .collect())
    }

    pub fn commission_summary(&self, dentist_id: Option<&str>) -> AppResult<CommissionSummaryDto> {
        let (_, dent) = self.commission_scope(dentist_id)?;
        let rows = self.storage.list_commissions(dent, None)?;
        let mut summary = CommissionSummaryDto::default();
        for c in rows {
            let slot = match c.status.as_str() {
                "READY" => &mut summary.ready_cents,
                "PENDING" => &mut summary.pending_cents,
                "PAID" => &mut summary.paid_cents,
                "CANCELLED" => &mut summary.cancelled_cents,
                _ => continue,
            };
            *slot = slot
                .checked_add(c.commission_amount_cents)
                .ok_or_else(|| AppError::validation("Valores de comissão excedem o limite"))?;
        }
        Ok(summary)
    }

    pub fn create_commission_payout(&self, input: CommissionPayoutInput) -> AppResult<CommissionPayoutDto> {
        let actor = self.require_permission(Permission::CommissionsManage)?;
        let dentist_id = parse_uuid(&input.dentist_id, "Dentista")?;
        let dentist = self
            .storage
            .find_dentist_by_id(dentist_id)?
            .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
        let start = parse_date(&input.period_start, "Início do período")?;
        let end = parse_date(&input.period_end, "Fim do período")?;
        if end < start {
            return Err(AppError::validation("Período do repasse inválido"));
        }
        let from = display_local_to_utc(start, 0, 0)?;
        let end_next = end
            .succ_opt()
            .ok_or_else(|| AppError::validation("Fim do período inválido"))?;
        let to_excl = display_local_to_utc(end_next, 0, 0)?;
        let candidates: Vec<DentistCommissionRecord> = self
            .storage
            .list_commissions(Some(dentist_id), Some("READY"))?
            .into_iter()
            .filter(|c| c.created_at >= from && c.created_at < to_excl)
            .collect();
        if candidates.is_empty() {
            return Err(AppError::validation(
                "Nenhuma comissão disponível para repasse neste dentista e período",
            ));
        }
        let total = checked_sum(candidates.iter().map(|c| c.commission_amount_cents))?;
        if total <= 0 {
            return Err(AppError::validation(
                "O total das comissões do período não é positivo; não há valor a repassar",
            ));
        }
        let method = opt_text(&input.method, "Forma de pagamento", 60)?;
        let notes = opt_text(&input.notes, "Observações", 500)?;
        let now = self.now();
        let payout = CommissionPayoutRecord {
            id: Uuid::new_v4(),
            dentist_id,
            dentist_name: dentist.nome.clone(),
            period_start: start.format("%Y-%m-%d").to_string(),
            period_end: end.format("%Y-%m-%d").to_string(),
            total_cents: total,
            method,
            paid_at: now,
            notes,
            created_by: Some(actor.id),
            created_by_name: Some(actor.display_name.clone()),
            created_at: now,
            commissions_count: candidates.len() as i64,
        };
        self.storage.create_payout_tx(&payout, &candidates)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Approve,
            "commission_payout",
            Some(payout.id.to_string()),
            format!(
                "Repasse de comissões registrado: {} lançamento(s), total {}",
                candidates.len(),
                format_brl(total)
            ),
        );
        self.storage.append_audit(&audit)?;
        let payouts = self.storage.list_commission_payouts(Some(dentist_id))?;
        let saved = payouts
            .into_iter()
            .find(|p| p.id == payout.id)
            .ok_or_else(|| AppError::internal("Repasse não encontrado após gravação"))?;
        Ok(payout_to_dto(saved))
    }

    pub fn list_commission_payouts(&self, dentist_id: Option<&str>) -> AppResult<Vec<CommissionPayoutDto>> {
        let (_, dent) = self.commission_scope(dentist_id)?;
        Ok(self
            .storage
            .list_commission_payouts(dent)?
            .into_iter()
            .map(payout_to_dto)
            .collect())
    }

    pub fn commission_statement_pdf(&self, input: CommissionStatementInput) -> AppResult<PdfArtifactDto> {
        let (actor, scoped) = self.commission_scope(input.dentist_id.as_deref())?;
        let dentist_id = scoped.ok_or_else(|| AppError::validation("Selecione o dentista para emitir o extrato"))?;
        let dentist = self
            .storage
            .find_dentist_by_id(dentist_id)?
            .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
        let start = parse_date(&input.period_start, "Início do período")?;
        let end = parse_date(&input.period_end, "Fim do período")?;
        if end < start {
            return Err(AppError::validation("Período do extrato inválido"));
        }
        let from = display_local_to_utc(start, 0, 0)?;
        let end_next = end
            .succ_opt()
            .ok_or_else(|| AppError::validation("Fim do período inválido"))?;
        let to_excl = display_local_to_utc(end_next, 0, 0)?;
        let rows: Vec<DentistCommissionRecord> = self
            .storage
            .list_commissions(Some(dentist_id), None)?
            .into_iter()
            .filter(|c| c.created_at >= from && c.created_at < to_excl)
            .collect();
        let mut by_status: BTreeMap<&str, i64> = BTreeMap::new();
        for c in &rows {
            let e = by_status.entry(c.status.as_str()).or_insert(0);
            *e = e
                .checked_add(c.commission_amount_cents)
                .ok_or_else(|| AppError::validation("Valores de comissão excedem o limite"))?;
        }
        let total = checked_sum(rows.iter().map(|c| c.commission_amount_cents))?;
        let clinic = self.load_clinic_for_pdf()?;
        let title = "Extrato de comissões";
        let art = self.resolve_art_for(
            "RECIBOS_ENTREGA",
            title,
            &ArtGenCtx { clinic: &clinic, clinic_cfo: None, dentist: Some(&dentist), patient: None, now: self.now() },
        )?;
        let mut doc = self.themed_builder(
            &art,
            clinic_pdf_subtitle(&clinic),
            clinic.rodape_pdf.clone().unwrap_or_default(),
            String::new(),
            String::new(),
            "Extrato de comissões gerado pelo OdontoClinic Pro. Confira os lançamentos e repasses.",
            false,
            None,
        );
        doc.title(title);
        doc.muted_line(
            &format!(
                "{} · Período de {} a {}",
                dentist.nome,
                start.format("%d/%m/%Y"),
                end.format("%d/%m/%Y")
            ),
            9.0,
        );
        doc.spacer(6.0);
        let mut summary_lines = vec![
            format!("Lançamentos no período: {}", rows.len()),
            format!("Disponível para repasse: {}", format_brl(*by_status.get("READY").unwrap_or(&0))),
            format!("Pendente: {}", format_brl(*by_status.get("PENDING").unwrap_or(&0))),
            format!("Pago em repasses: {}", format_brl(*by_status.get("PAID").unwrap_or(&0))),
            format!("Cancelado: {}", format_brl(*by_status.get("CANCELLED").unwrap_or(&0))),
            format!("Total líquido do período: {}", format_brl(total)),
        ];
        if rows.iter().all(|c| c.status == "CANCELLED") {
            summary_lines.push("Todos os lançamentos do período estão cancelados.".to_string());
        }
        doc.boxed(Some("Resumo"), &summary_lines, PDF_FILL, PDF_BORDER, PDF_TEXT, PDF_TEXT);
        doc.spacer(4.0);
        doc.heading("Lançamentos", 11.0);
        if rows.is_empty() {
            doc.muted_line("Nenhuma comissão registrada neste período.", 9.5);
        } else {
            for c in &rows {
                let date = to_display_tz(c.created_at).format("%d/%m/%Y").to_string();
                let proc_name = c.procedure_name.clone().unwrap_or_else(|| "Procedimento".to_string());
                doc.paragraph(
                    &format!(
                        "{date} · {proc_name} · Base {} · Lab {} · Cartão {} · {} · Comissão {} · {}",
                        format_brl(c.base_amount_cents),
                        format_brl(c.lab_deduction_cents),
                        format_brl(c.card_fee_deduction_cents),
                        bps_label(c.commission_bps),
                        format_brl(c.commission_amount_cents),
                        commission_status_label(&c.status)
                    ),
                    9.0,
                    false,
                );
                if let Some(note) = c.notes.as_deref().filter(|s| !s.trim().is_empty()) {
                    doc.muted_line(&format!("   Observação: {note}"), 8.5);
                }
            }
        }
        doc.spacer(10.0);
        doc.callout(
            "Conferência",
            "Comissões de competência são geradas na aprovação do orçamento; comissões de caixa são geradas a cada pagamento. Estornos de pagamentos já repassados geram ajustes negativos.",
            CalloutTone::Info,
        );
        let pdf_bytes = doc.finish();
        let file_name = format!(
            "extrato-comissoes-{}-{}-{}.pdf",
            start.format("%Y%m%d"),
            end.format("%Y%m%d"),
            &dentist.id.to_string()[..8]
        );
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "commission_statement",
            Some(dentist_id.to_string()),
            format!(
                "Extrato de comissões gerado ({} a {}, {} lançamentos)",
                start.format("%d/%m/%Y"),
                end.format("%d/%m/%Y"),
                rows.len()
            ),
        );
        self.storage.append_audit(&audit)?;
        Ok(artifact(file_name, pdf_bytes))
    }

    /// Gera comissões de competência na aprovação do orçamento (chamado por `approve_budget`).
    pub(crate) fn generate_competence_commissions_on_approval(
        &self,
        budget: &BudgetRecord,
        plan_rows: &[BudgetItemRow],
        decisions: &HashMap<Uuid, String>,
        approved_total_cents: i64,
        _approved_net: i64,
    ) -> AppResult<()> {
        if approved_total_cents <= 0 {
            return Ok(());
        }
        let approved: Vec<&BudgetItemRow> = plan_rows
            .iter()
            .filter(|r| decisions.get(&r.record.id).map(|d| d == "APPROVED").unwrap_or(false))
            .collect();
        let weights: Vec<i64> = approved.iter().map(|r| net_cents(&r.record).max(0)).collect();
        let total_weight: i64 = weights.iter().copied().sum();
        if total_weight <= 0 {
            return Ok(());
        }
        let shares = allocate_discount_proportionally(
            &weights,
            Money::from_cents(approved_total_cents.min(total_weight)),
        )?;
        let now = self.now();
        let mut commissions: Vec<DentistCommissionRecord> = Vec::new();
        for (row, share_money) in approved.iter().zip(shares.iter()) {
            let share = share_money.cents();
            if share <= 0 {
                continue;
            }
            let Some(dentist) = self.storage.find_dentist_by_id(row.record.dentist_id)? else {
                continue;
            };
            if dentist.commission_basis != "COMPETENCE" {
                continue;
            }
            let bps = self
                .price_override_bps(budget, &row.record)
                .unwrap_or(dentist.default_commission_bps);
            if bps <= 0 {
                continue;
            }
            let lab = if dentist.deduct_lab_fee {
                row.record.lab_cost_cents_snapshot.clamp(0, share)
            } else {
                0
            };
            let base_after = (share - lab).max(0);
            let amount = mul_div_round_half_away(base_after as i128, bps as i128, 10_000);
            if amount == 0 {
                continue;
            }
            commissions.push(DentistCommissionRecord {
                id: Uuid::new_v4(),
                dentist_id: dentist.id,
                dentist_name: dentist.nome.clone(),
                budget_item_id: Some(row.record.id),
                procedure_name: Some(row.record.procedure_name_snapshot.clone()),
                payment_allocation_id: None,
                base_amount_cents: share,
                lab_deduction_cents: lab,
                card_fee_deduction_cents: 0,
                commission_bps: bps,
                commission_amount_cents: amount,
                status: "READY".to_string(),
                payout_id: None,
                notes: Some(format!("Competência — orçamento {}", budget.code)),
                created_at: now,
            });
        }
        if !commissions.is_empty() {
            self.storage.insert_commissions(&commissions)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Recibo em PDF, painel financeiro e artefatos PDF
// ---------------------------------------------------------------------------

impl AppCore {
    pub fn payment_receipt_pdf(&self, id: &str) -> AppResult<PdfArtifactDto> {
        let actor = self.require_permission(Permission::FinancialView)?;
        let payment_id = parse_uuid(id, "Pagamento")?;
        let payment = self.load_payment_dto(payment_id)?;
        let clinic = self.load_clinic_for_pdf()?;
        let title = "Recibo de pagamento";
        let art = self.resolve_art_for(
            "RECIBOS_ENTREGA",
            title,
            &ArtGenCtx { clinic: &clinic, clinic_cfo: None, dentist: None, patient: None, now: self.now() },
        )?;
        let mut doc = self.themed_builder(
            &art,
            clinic_pdf_subtitle(&clinic),
            clinic.rodape_pdf.clone().unwrap_or_default(),
            String::new(),
            String::new(),
            "Recibo gerado pelo OdontoClinic Pro. Confira os dados antes de entregar ao paciente.",
            false,
            None,
        );
        doc.title(title);
        let received = DateTime::parse_from_rfc3339(&payment.received_at)
            .map(|d| format_datetime_br(d.with_timezone(&Utc)))
            .unwrap_or_else(|_| payment.received_at.clone());
        doc.muted_line(&format!("Recibo {} · {}", payment.receipt_number, received), 9.0);
        doc.spacer(6.0);
        let mut info = vec![
            format!("Paciente: {}", payment.patient_name),
            format!("Forma de pagamento: {}", payment.method),
            format!("Valor recebido: {}", format_brl(payment.amount_cents)),
            format!(
                "Taxa do cartão ({}): {}",
                bps_label(payment.card_fee_bps),
                format_brl(payment.fee_cents.max(0))
            ),
            format!("Valor líquido recebido: {}", format_brl(payment.net_amount_cents)),
        ];
        if payment.discount_cents != 0 {
            info.push(format!("Desconto concedido: {}", format_brl(payment.discount_cents)));
            info.push(format!(
                "Total quitado (recebido + desconto): {}",
                format_brl(payment.amount_cents.saturating_add(payment.discount_cents))
            ));
        }
        if let Some(r) = payment.reference.as_deref().filter(|s| !s.trim().is_empty()) {
            info.push(format!("Referência: {r}"));
        }
        if let Some(n) = payment.notes.as_deref().filter(|s| !s.trim().is_empty()) {
            info.push(format!("Observações: {n}"));
        }
        if let Some(u) = payment.created_by_name.as_deref().filter(|s| !s.trim().is_empty()) {
            info.push(format!("Registrado por: {u}"));
        }
        doc.boxed(Some("Dados do recebimento"), &info, PDF_FILL, PDF_BORDER, PDF_TEXT, PDF_TEXT);
        doc.spacer(4.0);
        doc.heading("Parcelas quitadas", 11.0);
        if payment.allocations.is_empty() {
            doc.muted_line("Sem alocações registradas.", 9.5);
        } else {
            for a in &payment.allocations {
                let detail = if a.discount_cents != 0 {
                    format!(
                        "Parcela {}/{} — {} · Vencimento {} · {} (desconto {})",
                        a.installment_number,
                        a.total_installments,
                        a.description,
                        date_br_from_iso(&a.due_date),
                        format_brl(a.allocated_cents),
                        format_brl(a.discount_cents)
                    )
                } else {
                    format!(
                        "Parcela {}/{} — {} · Vencimento {} · {}",
                        a.installment_number,
                        a.total_installments,
                        a.description,
                        date_br_from_iso(&a.due_date),
                        format_brl(a.allocated_cents)
                    )
                };
                doc.paragraph(&detail, 9.5, false);
            }
        }
        if payment.reversal_of_payment_id.is_some() {
            doc.spacer(6.0);
            doc.callout(
                "ESTORNO",
                "Este recibo registra o estorno de um pagamento anterior. As parcelas voltaram a ficar em aberto.",
                CalloutTone::Danger,
            );
        }
        if payment.reversed_by_payment_id.is_some() {
            doc.spacer(6.0);
            doc.callout(
                "PAGAMENTO ESTORNADO",
                "Este pagamento foi estornado posteriormente. Consulte o recibo do estorno.",
                CalloutTone::Danger,
            );
        }
        doc.spacer(10.0);
        doc.paragraph(
            &format!("Total recebido: {}", format_brl(payment.amount_cents)),
            11.0,
            true,
        );
        let pdf_bytes = doc.finish();
        let file_name = format!("recibo-{}.pdf", clean_file_token(&payment.receipt_number));
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "payment",
            Some(payment.id.clone()),
            format!("Recibo {} gerado em PDF", payment.receipt_number),
        );
        self.storage.append_audit(&audit)?;
        Ok(artifact(file_name, pdf_bytes))
    }

    pub fn dashboard_finance_series(&self) -> AppResult<Vec<DashboardFinancePointDto>> {
        self.require_permission(Permission::FinancialView)?;
        let today = self.finance_today();
        let mut months_list: Vec<(i32, u32)> = Vec::with_capacity(6);
        let mut year = today.year();
        let mut month = today.month();
        for _ in 0..6 {
            months_list.push((year, month));
            if month == 1 {
                month = 12;
                year -= 1;
            } else {
                month -= 1;
            }
        }
        months_list.reverse();
        let mut out = Vec::with_capacity(6);
        for (y, m) in months_list {
            let start = NaiveDate::from_ymd_opt(y, m, 1)
                .ok_or_else(|| AppError::internal("Mês inválido na série financeira"))?;
            let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
            let next = NaiveDate::from_ymd_opt(ny, nm, 1)
                .ok_or_else(|| AppError::internal("Mês inválido na série financeira"))?;
            let from_utc = to_iso_utc(display_local_to_utc(start, 0, 0)?);
            let to_utc = to_iso_utc(display_local_to_utc(next, 0, 0)?);
            let payments = self
                .storage
                .list_payments(None, None, Some(&from_utc), Some(&to_utc))?;
            let received_cents = checked_sum(payments.iter().map(|p| p.record.amount_cents))?;
            let expenses = self.storage.list_expenses_paid_between(&from_utc, &to_utc)?;
            let expenses_cents = checked_sum(expenses.iter().map(|e| e.amount_cents))?;
            out.push(DashboardFinancePointDto {
                month: format!("{y:04}-{m:02}"),
                label: format!("{}/{}", MONTH_LABELS[(m - 1) as usize], y),
                received_cents,
                expenses_cents,
            });
        }
        Ok(out)
    }

    fn save_artifact_internal(&self, input: PdfArtifactSaveInput, for_print: bool) -> AppResult<SavedDocumentDto> {
        let actor = self.require_authenticated()?;
        let (name, bytes) = decode_artifact_pdf(&input)?;
        let path = self.storage.save_document_copy(&name, &bytes)?;
        let size_bytes = bytes.len() as i64;
        let audit = self.make_audit(
            Some(&actor),
            if for_print { AuditAction::Print } else { AuditAction::ExportPdf },
            "generated_pdf",
            None,
            if for_print {
                format!("PDF {name} enviado para impressão")
            } else {
                format!("Cópia do PDF {name} salva em data/documents")
            },
        );
        self.storage.append_audit(&audit)?;
        Ok(SavedDocumentDto {
            file_name: name,
            path,
            size_bytes,
        })
    }

    pub fn save_pdf_artifact(&self, input: PdfArtifactSaveInput) -> AppResult<SavedDocumentDto> {
        self.save_artifact_internal(input, false)
    }

    pub fn print_pdf_artifact(&self, input: PdfArtifactSaveInput) -> AppResult<SavedDocumentDto> {
        self.save_artifact_internal(input, true)
    }
}
