-- OdontoClinic Pro - migracao 0012 (PostgreSQL, espelho da versao SQLite)
-- Desconto concedido no pagamento (balcao): valor por pagamento e por alocacao.
-- O valor recebido em dinheiro continua em payments.amount_cents; o desconto
-- reduz o saldo devedor do recebivel sem movimentar o caixa.

ALTER TABLE payments ADD COLUMN IF NOT EXISTS discount_cents INTEGER NOT NULL DEFAULT 0;
ALTER TABLE payment_allocations ADD COLUMN IF NOT EXISTS discount_cents INTEGER NOT NULL DEFAULT 0;
