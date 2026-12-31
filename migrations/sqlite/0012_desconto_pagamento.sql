-- Desconto concedido no pagamento (balcão): valor por pagamento e por alocação.
-- O valor recebido em dinheiro continua em payments.amount_cents; o desconto
-- reduz o saldo devedor do recebível sem movimentar o caixa.

ALTER TABLE payments ADD COLUMN discount_cents INTEGER NOT NULL DEFAULT 0;
ALTER TABLE payment_allocations ADD COLUMN discount_cents INTEGER NOT NULL DEFAULT 0;
