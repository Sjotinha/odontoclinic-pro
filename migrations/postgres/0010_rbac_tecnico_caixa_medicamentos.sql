-- OdontoClinic Pro - migracao 0010 (PostgreSQL, espelho da versao SQLite)
-- 1) Perfil TECNICO/QA no RBAC.
-- 2) Movimentacoes de caixa (sangria/suprimento).
-- 3) Catalogo local de medicamentos para receituario.

ALTER TABLE users DROP CONSTRAINT IF EXISTS users_role_check;
ALTER TABLE users ADD CONSTRAINT users_role_check
    CHECK (role IN ('ADMINISTRADOR', 'DENTISTA', 'RECEPCAO', 'TECNICO'));

CREATE TABLE IF NOT EXISTS cash_movements (
    id              TEXT PRIMARY KEY,
    session_id      TEXT NOT NULL REFERENCES cash_register_sessions (id) ON DELETE CASCADE,
    kind            TEXT NOT NULL CHECK (kind IN ('SANGRIA', 'SUPRIMENTO')),
    amount_cents    INTEGER NOT NULL CHECK (amount_cents > 0),
    reason          TEXT NOT NULL,
    created_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_by_name TEXT,
    created_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cash_movements_session ON cash_movements (session_id, created_at);

CREATE TABLE IF NOT EXISTS medications (
    id                  TEXT PRIMARY KEY,
    name                TEXT NOT NULL,
    active_ingredient   TEXT NOT NULL DEFAULT '',
    presentation        TEXT NOT NULL DEFAULT '',
    concentration       TEXT NOT NULL DEFAULT '',
    pharmaceutical_form TEXT NOT NULL DEFAULT '',
    recipe_extenso      TEXT NOT NULL DEFAULT '',
    notes               TEXT,
    active              INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_medications_name ON medications (name);
CREATE INDEX IF NOT EXISTS idx_medications_ingredient ON medications (active_ingredient);
