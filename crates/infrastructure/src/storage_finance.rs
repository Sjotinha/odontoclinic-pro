//! Implementação SQLCipher do financeiro, comissões e caixa (Fase 6).
//! Nenhuma regra de negócio vive aqui: apenas persistência e consultas.

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use chrono::{DateTime, Utc};
use odontoclinic_application::ports::{
    CashMovementRecord, CashSessionRecord, CommissionPayoutRecord, DentistCommissionRecord, ExpenseRecord, FinanceDashboardCounts,
    PaymentAllocationRecord, PaymentAllocationRow, PaymentMethodRecord, PaymentRecord, PaymentRow, PaymentTx,
    ReceivableRecord,
};
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{parse_iso_utc, to_display_tz, to_iso_utc};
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

const RECEIVABLE_SELECT: &str = "SELECT r.id, r.patient_id, COALESCE(NULLIF(TRIM(p.nome_social), ''), p.nome_completo) AS patient_name, r.budget_id, b.code, r.plan_id, \
    r.description, r.installment_number, r.total_installments, r.due_date, r.amount_cents, r.paid_cents, \
    r.status, r.created_by, r.created_at, r.updated_at, r.cancelled_at, r.cancel_reason \
    FROM receivables r JOIN patients p ON p.id = r.patient_id LEFT JOIN budgets b ON b.id = r.budget_id";

fn map_receivable(row: &Row<'_>) -> rusqlite::Result<ReceivableRecord> {
    Ok(ReceivableRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        patient_id: uuid_or_nil(&row.get::<_, String>(1)?),
        patient_name: row.get(2)?,
        budget_id: opt_uuid(row.get(3)?),
        budget_code: row.get(4)?,
        plan_id: opt_uuid(row.get(5)?),
        description: row.get(6)?,
        installment_number: row.get(7)?,
        total_installments: row.get(8)?,
        due_date: row.get(9)?,
        amount_cents: row.get(10)?,
        paid_cents: row.get(11)?,
        status: row.get(12)?,
        created_by: opt_uuid(row.get(13)?),
        created_at: parse_dt(&row.get::<_, String>(14)?),
        updated_at: parse_dt(&row.get::<_, String>(15)?),
        cancelled_at: parse_opt_dt(row.get(16)?),
        cancel_reason: row.get(17)?,
    })
}

const PAYMENT_SELECT: &str = "SELECT p.id, p.receipt_number, p.patient_id, p.received_at, p.amount_cents, \
    p.card_fee_bps, p.net_amount_cents, p.method, p.reference, p.notes, p.reversed_by_payment_id, \
    p.cash_session_id, p.created_by, p.created_at, COALESCE(NULLIF(TRIM(pa.nome_social), ''), pa.nome_completo) AS patient_name, u.display_name, \
    (SELECT o.id FROM payments o WHERE o.reversed_by_payment_id = p.id LIMIT 1), p.discount_cents \
    FROM payments p JOIN patients pa ON pa.id = p.patient_id LEFT JOIN users u ON u.id = p.created_by";

fn map_payment_row(row: &Row<'_>) -> rusqlite::Result<PaymentRow> {
    Ok(PaymentRow {
        record: PaymentRecord {
            id: uuid_or_nil(&row.get::<_, String>(0)?),
            receipt_number: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            patient_id: uuid_or_nil(&row.get::<_, String>(2)?),
            received_at: parse_dt(&row.get::<_, String>(3)?),
            amount_cents: row.get(4)?,
            discount_cents: row.get(17)?,
            card_fee_bps: row.get(5)?,
            net_amount_cents: row.get(6)?,
            method: row.get(7)?,
            reference: row.get(8)?,
            notes: row.get(9)?,
            reversed_by_payment_id: opt_uuid(row.get(10)?),
            reversal_of_payment_id: opt_uuid(row.get(16)?),
            cash_session_id: opt_uuid(row.get(11)?),
            created_by: opt_uuid(row.get(12)?),
            created_at: parse_dt(&row.get::<_, String>(13)?),
        },
        patient_name: row.get(14)?,
        created_by_name: row.get(15)?,
    })
}

const CASH_SESSION_SELECT: &str = "SELECT s.id, s.opened_at, s.closed_at, s.opened_by, ou.display_name, \
    s.closed_by, cu.display_name, s.opening_balance_cents, s.expected_closing_cents, s.counted_closing_cents, \
    s.notes, s.status FROM cash_register_sessions s \
    LEFT JOIN users ou ON ou.id = s.opened_by LEFT JOIN users cu ON cu.id = s.closed_by";

fn map_cash_session(row: &Row<'_>) -> rusqlite::Result<CashSessionRecord> {
    Ok(CashSessionRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        opened_at: parse_dt(&row.get::<_, String>(1)?),
        closed_at: parse_opt_dt(row.get(2)?),
        opened_by: opt_uuid(row.get(3)?),
        opened_by_name: row.get(4)?,
        closed_by: opt_uuid(row.get(5)?),
        closed_by_name: row.get(6)?,
        opening_balance_cents: row.get(7)?,
        expected_closing_cents: row.get(8)?,
        counted_closing_cents: row.get(9)?,
        notes: row.get(10)?,
        status: row.get(11)?,
    })
}

const EXPENSE_SELECT: &str = "SELECT e.id, e.description, e.category, e.supplier, e.amount_cents, e.due_date, \
    e.paid_at, e.method, e.status, e.recurrence, e.dentist_id, d.nome, e.cash_session_id, e.notes, e.created_by, \
    u.display_name, e.created_at, e.updated_at FROM expenses e \
    LEFT JOIN dentists d ON d.id = e.dentist_id LEFT JOIN users u ON u.id = e.created_by";

fn map_expense(row: &Row<'_>) -> rusqlite::Result<ExpenseRecord> {
    Ok(ExpenseRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        description: row.get(1)?,
        category: row.get(2)?,
        supplier: row.get(3)?,
        amount_cents: row.get(4)?,
        due_date: row.get(5)?,
        paid_at: parse_opt_dt(row.get(6)?),
        method: row.get(7)?,
        status: row.get(8)?,
        recurrence: row.get(9)?,
        dentist_id: opt_uuid(row.get(10)?),
        dentist_name: row.get(11)?,
        cash_session_id: opt_uuid(row.get(12)?),
        notes: row.get(13)?,
        created_by: opt_uuid(row.get(14)?),
        created_by_name: row.get(15)?,
        created_at: parse_dt(&row.get::<_, String>(16)?),
        updated_at: parse_dt(&row.get::<_, String>(17)?),
    })
}

const COMMISSION_SELECT: &str = "SELECT c.id, c.dentist_id, d.nome, c.budget_item_id, bi.procedure_name_snapshot, \
    c.payment_allocation_id, c.base_amount_cents, c.lab_deduction_cents, c.card_fee_deduction_cents, \
    c.commission_bps, c.commission_amount_cents, c.status, c.payout_id, c.notes, c.created_at \
    FROM dentist_commissions c JOIN dentists d ON d.id = c.dentist_id \
    LEFT JOIN budget_items bi ON bi.id = c.budget_item_id";

fn map_commission(row: &Row<'_>) -> rusqlite::Result<DentistCommissionRecord> {
    Ok(DentistCommissionRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        dentist_id: uuid_or_nil(&row.get::<_, String>(1)?),
        dentist_name: row.get(2)?,
        budget_item_id: opt_uuid(row.get(3)?),
        procedure_name: row.get(4)?,
        payment_allocation_id: opt_uuid(row.get(5)?),
        base_amount_cents: row.get(6)?,
        lab_deduction_cents: row.get(7)?,
        card_fee_deduction_cents: row.get(8)?,
        commission_bps: row.get(9)?,
        commission_amount_cents: row.get(10)?,
        status: row.get(11)?,
        payout_id: opt_uuid(row.get(12)?),
        notes: row.get(13)?,
        created_at: parse_dt(&row.get::<_, String>(14)?),
    })
}

const PAYOUT_SELECT: &str = "SELECT p.id, p.dentist_id, d.nome, p.period_start, p.period_end, p.total_cents, \
    p.method, p.paid_at, p.notes, p.created_by, u.display_name, p.created_at, \
    (SELECT count(*) FROM dentist_commissions c WHERE c.payout_id = p.id) \
    FROM commission_payouts p JOIN dentists d ON d.id = p.dentist_id LEFT JOIN users u ON u.id = p.created_by";

fn map_payout(row: &Row<'_>) -> rusqlite::Result<CommissionPayoutRecord> {
    Ok(CommissionPayoutRecord {
        id: uuid_or_nil(&row.get::<_, String>(0)?),
        dentist_id: uuid_or_nil(&row.get::<_, String>(1)?),
        dentist_name: row.get(2)?,
        period_start: row.get(3)?,
        period_end: row.get(4)?,
        total_cents: row.get(5)?,
        method: row.get(6)?,
        paid_at: parse_dt(&row.get::<_, String>(7)?),
        notes: row.get(8)?,
        created_by: opt_uuid(row.get(9)?),
        created_by_name: row.get(10)?,
        created_at: parse_dt(&row.get::<_, String>(11)?),
        commissions_count: row.get(12)?,
    })
}

fn insert_commission_row(conn: &rusqlite::Connection, c: &DentistCommissionRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO dentist_commissions (id, dentist_id, budget_item_id, payment_allocation_id, \
         base_amount_cents, lab_deduction_cents, card_fee_deduction_cents, commission_bps, \
         commission_amount_cents, status, payout_id, notes, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            c.id.to_string(),
            c.dentist_id.to_string(),
            c.budget_item_id.map(|u| u.to_string()),
            c.payment_allocation_id.map(|u| u.to_string()),
            c.base_amount_cents,
            c.lab_deduction_cents,
            c.card_fee_deduction_cents,
            c.commission_bps,
            c.commission_amount_cents,
            c.status,
            c.payout_id.map(|u| u.to_string()),
            c.notes,
            to_iso_utc(c.created_at),
        ],
    )
    .map_err(map_db_err)?;
    Ok(())
}

impl SqliteStorage {
    // -----------------------------------------------------------------------
    // Formas de pagamento
    // -----------------------------------------------------------------------

    pub(crate) fn list_payment_methods(&self) -> AppResult<Vec<PaymentMethodRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, name, fee_bps, active, sort_order FROM payment_methods ORDER BY sort_order, name COLLATE NOCASE")
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(PaymentMethodRecord {
                        id: uuid_or_nil(&row.get::<_, String>(0)?),
                        name: row.get(1)?,
                        fee_bps: row.get(2)?,
                        active: row.get::<_, i64>(3)? != 0,
                        sort_order: row.get(4)?,
                    })
                })
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    // -----------------------------------------------------------------------
    // Contas a receber
    // -----------------------------------------------------------------------

    pub(crate) fn list_receivables(
        &self,
        patient_id: Option<Uuid>,
        budget_id: Option<Uuid>,
    ) -> AppResult<Vec<ReceivableRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{RECEIVABLE_SELECT} WHERE (?1 IS NULL OR r.patient_id = ?1) AND (?2 IS NULL OR r.budget_id = ?2) \
                 ORDER BY r.due_date ASC, r.installment_number ASC, r.created_at ASC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(
                    params![patient_id.map(|u| u.to_string()), budget_id.map(|u| u.to_string())],
                    map_receivable,
                )
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn find_receivable_by_id(&self, id: Uuid) -> AppResult<Option<ReceivableRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{RECEIVABLE_SELECT} WHERE r.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_receivable)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_receivable(&self, r: &ReceivableRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO receivables (id, patient_id, budget_id, plan_id, description, installment_number, \
                 total_installments, due_date, amount_cents, paid_cents, status, created_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    r.id.to_string(),
                    r.patient_id.to_string(),
                    r.budget_id.map(|u| u.to_string()),
                    r.plan_id.map(|u| u.to_string()),
                    r.description,
                    r.installment_number,
                    r.total_installments,
                    r.due_date,
                    r.amount_cents,
                    r.paid_cents,
                    r.status,
                    r.created_by.map(|u| u.to_string()),
                    to_iso_utc(r.created_at),
                    to_iso_utc(r.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_receivable(&self, r: &ReceivableRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE receivables SET description = ?1, due_date = ?2, amount_cents = ?3, paid_cents = ?4, \
                 status = ?5, updated_at = ?6, cancelled_at = ?7, cancel_reason = ?8 WHERE id = ?9",
                params![
                    r.description,
                    r.due_date,
                    r.amount_cents,
                    r.paid_cents,
                    r.status,
                    to_iso_utc(r.updated_at),
                    r.cancelled_at.map(to_iso_utc),
                    r.cancel_reason,
                    r.id.to_string(),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    // -----------------------------------------------------------------------
    // Pagamentos
    // -----------------------------------------------------------------------

    pub(crate) fn insert_payment_tx(&self, tx: &PaymentTx) -> AppResult<String> {
        self.with_conn(|conn| {
            let dbtx = conn.transaction().map_err(map_db_err)?;
            let receipt_number = if tx.payment.receipt_number.trim().is_empty() {
                let year = to_display_tz(tx.payment.received_at).format("%Y").to_string();
                let seq_name = format!("receipt_{year}");
                dbtx.execute(
                    "INSERT INTO document_sequences (name, next_value) VALUES (?1, 1) ON CONFLICT(name) DO NOTHING",
                    params![seq_name],
                )
                .map_err(map_db_err)?;
                let next: i64 = dbtx
                    .query_row(
                        "SELECT next_value FROM document_sequences WHERE name = ?1",
                        params![seq_name],
                        |r| r.get(0),
                    )
                    .map_err(map_db_err)?;
                dbtx.execute(
                    "UPDATE document_sequences SET next_value = ?1 WHERE name = ?2",
                    params![next + 1, seq_name],
                )
                .map_err(map_db_err)?;
                format!("REC-{year}-{next:04}")
            } else {
                tx.payment.receipt_number.clone()
            };
            let p = &tx.payment;
            dbtx.execute(
                "INSERT INTO payments (id, patient_id, received_at, amount_cents, card_fee_bps, net_amount_cents, \
                 method, reference, notes, cash_session_id, created_by, created_at, receipt_number, discount_cents) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    p.id.to_string(),
                    p.patient_id.to_string(),
                    to_iso_utc(p.received_at),
                    p.amount_cents,
                    p.card_fee_bps,
                    p.net_amount_cents,
                    p.method,
                    p.reference,
                    p.notes,
                    p.cash_session_id.map(|u| u.to_string()),
                    p.created_by.map(|u| u.to_string()),
                    to_iso_utc(p.created_at),
                    receipt_number,
                    p.discount_cents,
                ],
            )
            .map_err(map_db_err)?;
            for a in &tx.allocations {
                dbtx.execute(
                    "INSERT INTO payment_allocations (id, payment_id, receivable_id, allocated_cents, discount_cents, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        a.id.to_string(),
                        a.payment_id.to_string(),
                        a.receivable_id.to_string(),
                        a.allocated_cents,
                        a.discount_cents,
                        to_iso_utc(a.created_at),
                    ],
                )
                .map_err(map_db_err)?;
            }
            for r in &tx.receivables_update {
                dbtx.execute(
                    "UPDATE receivables SET paid_cents = ?1, status = ?2, updated_at = ?3 WHERE id = ?4",
                    params![r.paid_cents, r.status, to_iso_utc(r.updated_at), r.id.to_string()],
                )
                .map_err(map_db_err)?;
            }
            if let Some(original) = &tx.original_update {
                dbtx.execute(
                    "UPDATE payments SET reversed_by_payment_id = ?1 WHERE id = ?2",
                    params![
                        original.reversed_by_payment_id.map(|u| u.to_string()),
                        original.id.to_string()
                    ],
                )
                .map_err(map_db_err)?;
            }
            for id in &tx.commissions_cancel {
                dbtx.execute(
                    "UPDATE dentist_commissions SET status = 'CANCELLED' WHERE id = ?1",
                    params![id.to_string()],
                )
                .map_err(map_db_err)?;
            }
            for c in &tx.commissions_insert {
                insert_commission_row(&dbtx, c)?;
            }
            dbtx.commit().map_err(map_db_err)?;
            Ok(receipt_number)
        })
    }

    pub(crate) fn find_payment_by_id(&self, id: Uuid) -> AppResult<Option<PaymentRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PAYMENT_SELECT} WHERE p.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_payment_row)
                .optional()
                .map_err(map_db_err)
                .map(|row| row.map(|r| r.record))
        })
    }

    pub(crate) fn list_payments(
        &self,
        patient_id: Option<Uuid>,
        session_id: Option<Uuid>,
        from_utc: Option<&str>,
        to_utc: Option<&str>,
    ) -> AppResult<Vec<PaymentRow>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{PAYMENT_SELECT} WHERE (?1 IS NULL OR p.patient_id = ?1) AND (?2 IS NULL OR p.cash_session_id = ?2) \
                 AND (?3 IS NULL OR p.received_at >= ?3) AND (?4 IS NULL OR p.received_at < ?4) \
                 ORDER BY p.received_at DESC, p.created_at DESC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(
                    params![
                        patient_id.map(|u| u.to_string()),
                        session_id.map(|u| u.to_string()),
                        from_utc,
                        to_utc
                    ],
                    map_payment_row,
                )
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn list_payment_allocations(&self, payment_id: Uuid) -> AppResult<Vec<PaymentAllocationRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT a.id, a.payment_id, a.receivable_id, r.description, r.installment_number, \
                     r.total_installments, r.due_date, a.allocated_cents, a.discount_cents \
                     FROM payment_allocations a JOIN receivables r ON r.id = a.receivable_id \
                     WHERE a.payment_id = ?1 ORDER BY r.installment_number ASC, r.due_date ASC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![payment_id.to_string()], |row| {
                    Ok(PaymentAllocationRow {
                        id: uuid_or_nil(&row.get::<_, String>(0)?),
                        payment_id: uuid_or_nil(&row.get::<_, String>(1)?),
                        receivable_id: uuid_or_nil(&row.get::<_, String>(2)?),
                        description: row.get(3)?,
                        installment_number: row.get(4)?,
                        total_installments: row.get(5)?,
                        due_date: row.get(6)?,
                        allocated_cents: row.get(7)?,
                        discount_cents: row.get(8)?,
                    })
                })
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn list_all_allocations_for_payment(
        &self,
        payment_id: Uuid,
    ) -> AppResult<Vec<PaymentAllocationRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, payment_id, receivable_id, allocated_cents, discount_cents, created_at \
                     FROM payment_allocations WHERE payment_id = ?1 ORDER BY created_at ASC, id ASC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![payment_id.to_string()], |row| {
                    Ok(PaymentAllocationRecord {
                        id: uuid_or_nil(&row.get::<_, String>(0)?),
                        payment_id: uuid_or_nil(&row.get::<_, String>(1)?),
                        receivable_id: uuid_or_nil(&row.get::<_, String>(2)?),
                        allocated_cents: row.get(3)?,
                        discount_cents: row.get(4)?,
                        created_at: parse_dt(&row.get::<_, String>(5)?),
                    })
                })
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    // -----------------------------------------------------------------------
    // Caixa
    // -----------------------------------------------------------------------

    pub(crate) fn list_cash_sessions(&self, limit: i64) -> AppResult<Vec<CashSessionRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{CASH_SESSION_SELECT} ORDER BY s.opened_at DESC LIMIT ?1");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![limit.clamp(1, 500)], map_cash_session)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn find_open_cash_session(&self) -> AppResult<Option<CashSessionRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{CASH_SESSION_SELECT} WHERE s.status = 'ABERTO' LIMIT 1");
            conn.query_row(&sql, [], map_cash_session)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn find_cash_session_by_id(&self, id: Uuid) -> AppResult<Option<CashSessionRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{CASH_SESSION_SELECT} WHERE s.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_cash_session)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_cash_session(&self, s: &CashSessionRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO cash_register_sessions (id, opened_at, opened_by, opening_balance_cents, status) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    s.id.to_string(),
                    to_iso_utc(s.opened_at),
                    s.opened_by.map(|u| u.to_string()),
                    s.opening_balance_cents,
                    s.status,
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_cash_session(&self, s: &CashSessionRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE cash_register_sessions SET closed_at = ?1, closed_by = ?2, expected_closing_cents = ?3, \
                 counted_closing_cents = ?4, notes = ?5, status = ?6 WHERE id = ?7",
                params![
                    s.closed_at.map(to_iso_utc),
                    s.closed_by.map(|u| u.to_string()),
                    s.expected_closing_cents,
                    s.counted_closing_cents,
                    s.notes,
                    s.status,
                    s.id.to_string(),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_cash_movements(&self, session_id: Uuid) -> AppResult<Vec<CashMovementRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, session_id, kind, amount_cents, reason, created_by, created_by_name, created_at \
                     FROM cash_movements WHERE session_id = ?1 ORDER BY created_at ASC, rowid ASC",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![session_id.to_string()], |row| {
                    Ok(CashMovementRecord {
                        id: uuid_or_nil(&row.get::<_, String>(0)?),
                        session_id: uuid_or_nil(&row.get::<_, String>(1)?),
                        kind: row.get(2)?,
                        amount_cents: row.get(3)?,
                        reason: row.get(4)?,
                        created_by: opt_uuid(row.get(5)?),
                        created_by_name: row.get(6)?,
                        created_at: parse_dt(&row.get::<_, String>(7)?),
                    })
                })
                .map_err(map_db_err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(map_db_err)
        })
    }

    pub(crate) fn insert_cash_movement(&self, movement: &CashMovementRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO cash_movements (id, session_id, kind, amount_cents, reason, created_by, created_by_name, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    movement.id.to_string(),
                    movement.session_id.to_string(),
                    movement.kind,
                    movement.amount_cents,
                    movement.reason,
                    movement.created_by.map(|u| u.to_string()),
                    movement.created_by_name,
                    to_iso_utc(movement.created_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    // -----------------------------------------------------------------------
    // Despesas
    // -----------------------------------------------------------------------

    pub(crate) fn list_expenses(&self, status: Option<&str>) -> AppResult<Vec<ExpenseRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{EXPENSE_SELECT} WHERE (?1 IS NULL OR e.status = ?1) ORDER BY e.due_date ASC, e.created_at DESC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![status], map_expense)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn list_expenses_by_session(&self, session_id: Uuid) -> AppResult<Vec<ExpenseRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{EXPENSE_SELECT} WHERE e.cash_session_id = ?1 ORDER BY e.paid_at ASC, e.created_at ASC");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![session_id.to_string()], map_expense)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn list_expenses_paid_between(&self, from_utc: &str, to_utc: &str) -> AppResult<Vec<ExpenseRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{EXPENSE_SELECT} WHERE e.status = 'PAID' AND e.paid_at IS NOT NULL AND e.paid_at >= ?1 AND e.paid_at < ?2 \
                 ORDER BY e.paid_at ASC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![from_utc, to_utc], map_expense)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn find_expense_by_id(&self, id: Uuid) -> AppResult<Option<ExpenseRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{EXPENSE_SELECT} WHERE e.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_expense)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_expense(&self, e: &ExpenseRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO expenses (id, description, category, supplier, amount_cents, due_date, paid_at, method, \
                 status, recurrence, dentist_id, cash_session_id, notes, created_by, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    e.id.to_string(),
                    e.description,
                    e.category,
                    e.supplier,
                    e.amount_cents,
                    e.due_date,
                    e.paid_at.map(to_iso_utc),
                    e.method,
                    e.status,
                    e.recurrence,
                    e.dentist_id.map(|u| u.to_string()),
                    e.cash_session_id.map(|u| u.to_string()),
                    e.notes,
                    e.created_by.map(|u| u.to_string()),
                    to_iso_utc(e.created_at),
                    to_iso_utc(e.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_expense(&self, e: &ExpenseRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE expenses SET description = ?1, category = ?2, supplier = ?3, amount_cents = ?4, \
                 due_date = ?5, paid_at = ?6, method = ?7, status = ?8, recurrence = ?9, dentist_id = ?10, \
                 cash_session_id = ?11, notes = ?12, updated_at = ?13 WHERE id = ?14",
                params![
                    e.description,
                    e.category,
                    e.supplier,
                    e.amount_cents,
                    e.due_date,
                    e.paid_at.map(to_iso_utc),
                    e.method,
                    e.status,
                    e.recurrence,
                    e.dentist_id.map(|u| u.to_string()),
                    e.cash_session_id.map(|u| u.to_string()),
                    e.notes,
                    to_iso_utc(e.updated_at),
                    e.id.to_string(),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    // -----------------------------------------------------------------------
    // Comissões e repasses
    // -----------------------------------------------------------------------

    pub(crate) fn list_commissions(
        &self,
        dentist_id: Option<Uuid>,
        status: Option<&str>,
    ) -> AppResult<Vec<DentistCommissionRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{COMMISSION_SELECT} WHERE (?1 IS NULL OR c.dentist_id = ?1) AND (?2 IS NULL OR c.status = ?2) \
                 ORDER BY c.created_at DESC, c.id DESC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![dentist_id.map(|u| u.to_string()), status], map_commission)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn insert_commissions(&self, commissions: &[DentistCommissionRecord]) -> AppResult<()> {
        if commissions.is_empty() {
            return Ok(());
        }
        self.with_conn(|conn| {
            let dbtx = conn.transaction().map_err(map_db_err)?;
            for c in commissions {
                insert_commission_row(&dbtx, c)?;
            }
            dbtx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_commissions_by_payment(&self, payment_id: Uuid) -> AppResult<Vec<DentistCommissionRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{COMMISSION_SELECT} JOIN payment_allocations pa ON pa.id = c.payment_allocation_id \
                 WHERE pa.payment_id = ?1 ORDER BY c.created_at ASC, c.id ASC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![payment_id.to_string()], map_commission)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    pub(crate) fn create_payout_tx(
        &self,
        payout: &CommissionPayoutRecord,
        commissions: &[DentistCommissionRecord],
    ) -> AppResult<()> {
        self.with_conn(|conn| {
            let dbtx = conn.transaction().map_err(map_db_err)?;
            dbtx.execute(
                "INSERT INTO commission_payouts (id, dentist_id, period_start, period_end, total_cents, method, \
                 paid_at, notes, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    payout.id.to_string(),
                    payout.dentist_id.to_string(),
                    payout.period_start,
                    payout.period_end,
                    payout.total_cents,
                    payout.method,
                    to_iso_utc(payout.paid_at),
                    payout.notes,
                    payout.created_by.map(|u| u.to_string()),
                    to_iso_utc(payout.created_at),
                ],
            )
            .map_err(map_db_err)?;
            for c in commissions {
                let changed = dbtx
                    .execute(
                        "UPDATE dentist_commissions SET status = 'PAID', payout_id = ?1 WHERE id = ?2 AND status = 'READY'",
                        params![payout.id.to_string(), c.id.to_string()],
                    )
                    .map_err(map_db_err)?;
                if changed != 1 {
                    return Err(AppError::conflict(
                        "Uma comissão selecionada para repasse não está mais disponível",
                    ));
                }
            }
            dbtx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_commission_payouts(&self, dentist_id: Option<Uuid>) -> AppResult<Vec<CommissionPayoutRecord>> {
        self.with_conn(|conn| {
            let sql = format!(
                "{PAYOUT_SELECT} WHERE (?1 IS NULL OR p.dentist_id = ?1) ORDER BY p.paid_at DESC, p.created_at DESC"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![dentist_id.map(|u| u.to_string())], map_payout)
                .map_err(map_db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(map_db_err)?;
            Ok(rows)
        })
    }

    // -----------------------------------------------------------------------
    // Indicadores financeiros do painel
    // -----------------------------------------------------------------------

    pub(crate) fn finance_dashboard_counts(
        &self,
        today_local: &str,
        day_start_utc: &str,
        day_end_utc: &str,
    ) -> AppResult<FinanceDashboardCounts> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT
                    (SELECT count(*) FROM receivables WHERE status IN ('PENDING', 'PARTIAL') AND amount_cents > paid_cents),
                    (SELECT COALESCE(SUM(amount_cents - paid_cents), 0) FROM receivables WHERE status IN ('PENDING', 'PARTIAL') AND amount_cents > paid_cents),
                    (SELECT count(*) FROM receivables WHERE status IN ('PENDING', 'PARTIAL') AND amount_cents > paid_cents AND due_date < ?1),
                    (SELECT COALESCE(SUM(amount_cents - paid_cents), 0) FROM receivables WHERE status IN ('PENDING', 'PARTIAL') AND amount_cents > paid_cents AND due_date < ?1),
                    (SELECT COALESCE(SUM(amount_cents), 0) FROM payments WHERE received_at >= ?2 AND received_at < ?3),
                    (SELECT count(*) FROM expenses WHERE status = 'PENDING'),
                    (SELECT COALESCE(SUM(amount_cents), 0) FROM expenses WHERE status = 'PENDING'),
                    (SELECT count(*) FROM cash_register_sessions WHERE status = 'ABERTO'),
                    (SELECT COALESCE(SUM(commission_amount_cents), 0) FROM dentist_commissions WHERE status = 'READY'),
                    (SELECT count(*) FROM inventory_items WHERE active = 1 AND current_qty <= min_qty),
                    (SELECT count(*) FROM inventory_items WHERE active = 1 AND expires_at IS NOT NULL AND expires_at <> '' AND expires_at < ?1),
                    (SELECT COALESCE(SUM(current_qty * unit_cost_cents), 0) FROM inventory_items WHERE active = 1)",
                params![today_local, day_start_utc, day_end_utc],
                |r| {
                    Ok(FinanceDashboardCounts {
                        receivables_open_count: r.get(0)?,
                        receivables_open_cents: r.get(1)?,
                        receivables_overdue_count: r.get(2)?,
                        receivables_overdue_cents: r.get(3)?,
                        received_today_cents: r.get(4)?,
                        expenses_pending_count: r.get(5)?,
                        expenses_pending_cents: r.get(6)?,
                        cash_open: r.get::<_, i64>(7)? > 0,
                        commissions_ready_cents: r.get(8)?,
                        inventory_low_count: r.get(9)?,
                        inventory_expired_count: r.get(10)?,
                        inventory_value_cents: r.get(11)?,
                    })
                },
            )
            .map_err(map_db_err)
        })
    }
}
