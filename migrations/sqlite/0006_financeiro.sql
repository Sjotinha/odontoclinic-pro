-- Fase 6: financeiro, comissões, caixa e estoque.
-- As tabelas base já existem na fundação; aqui entram numeração de recibos e índices de consulta.

ALTER TABLE payments ADD COLUMN receipt_number TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_payments_receipt_number
    ON payments (receipt_number) WHERE receipt_number IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_payments_received_at ON payments (received_at);
CREATE INDEX IF NOT EXISTS idx_payments_cash_session ON payments (cash_session_id);
CREATE INDEX IF NOT EXISTS idx_receivables_created_at ON receivables (created_at);
CREATE INDEX IF NOT EXISTS idx_receivables_budget_status ON receivables (budget_id, status);
CREATE INDEX IF NOT EXISTS idx_payment_allocations_payment_id ON payment_allocations (payment_id);
CREATE INDEX IF NOT EXISTS idx_payment_allocations_receivable_id ON payment_allocations (receivable_id);
CREATE INDEX IF NOT EXISTS idx_expenses_paid_at ON expenses (paid_at);
CREATE INDEX IF NOT EXISTS idx_expenses_cash_session ON expenses (cash_session_id);
CREATE INDEX IF NOT EXISTS idx_commissions_created_at ON dentist_commissions (created_at);
CREATE INDEX IF NOT EXISTS idx_commissions_payout ON dentist_commissions (payout_id);
CREATE INDEX IF NOT EXISTS idx_commissions_allocation ON dentist_commissions (payment_allocation_id);
CREATE INDEX IF NOT EXISTS idx_inventory_items_name ON inventory_items (name);
CREATE INDEX IF NOT EXISTS idx_inventory_movements_created_at ON inventory_movements (created_at);
