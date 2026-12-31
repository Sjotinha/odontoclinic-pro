-- OdontoClinic Pro — migração 0004 (prontuário: anamnese, odontograma, orçamentos e evolução clínica)
-- Convenções: UUID em TEXT, timestamps UTC ISO-8601 em TEXT, dinheiro em centavos (INTEGER).
-- As tabelas base (anamnesis_records, budgets, budget_plans, budget_items, odontogram_entries,
-- clinical_evolutions) foram criadas na migração 0001; aqui entram travas, autoria e histórico.

-- ---------------------------------------------------------------------------
-- Anamnese: registros imutáveis (append-only). Cada versão é um novo registro.
-- ---------------------------------------------------------------------------
CREATE TRIGGER trg_anamnesis_no_update
BEFORE UPDATE ON anamnesis_records
BEGIN
    SELECT RAISE(ABORT, 'Anamnese é imutável; registre uma nova versão');
END;

CREATE TRIGGER trg_anamnesis_no_delete
BEFORE DELETE ON anamnesis_records
BEGIN
    SELECT RAISE(ABORT, 'Anamnese é imutável; registre uma nova versão');
END;

-- ---------------------------------------------------------------------------
-- Orçamentos: código público, dados da aprovação e trilha de eventos
-- ---------------------------------------------------------------------------
ALTER TABLE budgets ADD COLUMN code TEXT NOT NULL DEFAULT '';
ALTER TABLE budgets ADD COLUMN approved_by TEXT REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE budgets ADD COLUMN approved_by_name TEXT;
ALTER TABLE budgets ADD COLUMN decision_notes TEXT;
ALTER TABLE budgets ADD COLUMN approved_total_cents INTEGER NOT NULL DEFAULT 0 CHECK (approved_total_cents >= 0);
ALTER TABLE budgets ADD COLUMN approved_items_count INTEGER NOT NULL DEFAULT 0 CHECK (approved_items_count >= 0);
ALTER TABLE budgets ADD COLUMN sent_at TEXT;

CREATE UNIQUE INDEX idx_budgets_code_unique ON budgets (code) WHERE code <> '';
CREATE INDEX idx_budgets_dentist ON budgets (dentist_id, created_at);

ALTER TABLE budget_items ADD COLUMN notes TEXT;
ALTER TABLE budget_items ADD COLUMN approval_updated_at TEXT;

CREATE INDEX idx_budget_items_odontogram ON budget_items (odontogram_entry_id);

CREATE TABLE budget_events (
    id          TEXT PRIMARY KEY,
    budget_id   TEXT NOT NULL REFERENCES budgets (id) ON DELETE CASCADE,
    action      TEXT NOT NULL CHECK (action IN (
                    'CREATED', 'UPDATED', 'STATUS_CHANGED', 'APPROVED',
                    'PLAN_ADDED', 'PLAN_UPDATED', 'PLAN_REMOVED', 'PLAN_SELECTED',
                    'ITEM_ADDED', 'ITEM_UPDATED', 'ITEM_REMOVED', 'ITEM_STATUS', 'ODONTOGRAM_LINKED')),
    summary     TEXT NOT NULL,
    user_id     TEXT REFERENCES users (id) ON DELETE SET NULL,
    user_name   TEXT,
    created_at  TEXT NOT NULL
);
CREATE INDEX idx_budget_events_budget ON budget_events (budget_id, created_at);

-- ---------------------------------------------------------------------------
-- Evolução clínica: autoria explícita e adendos imutáveis
-- ---------------------------------------------------------------------------
ALTER TABLE clinical_evolutions ADD COLUMN created_by TEXT REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE clinical_evolutions ADD COLUMN created_by_name TEXT NOT NULL DEFAULT '';

CREATE TRIGGER trg_clinical_evolutions_addendum_no_update
BEFORE UPDATE ON clinical_evolutions
WHEN OLD.parent_evolution_id IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'Adendo de evolução é imutável');
END;

CREATE INDEX idx_odontogram_current_lookup ON odontogram_entries (patient_id, tooth_code, surface, is_current);
