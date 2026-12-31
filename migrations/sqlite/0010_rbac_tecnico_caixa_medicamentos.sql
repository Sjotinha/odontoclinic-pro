-- OdontoClinic Pro - migracao 0010
-- 1) Perfil TECNICO/QA no RBAC (reconstrucao da tabela users preservando dados e FKs).
-- 2) Movimentacoes de caixa (sangria/suprimento).
-- 3) Catalogo local de medicamentos para receituario.

CREATE TABLE users_new (
    id                      TEXT PRIMARY KEY,
    username                TEXT NOT NULL COLLATE NOCASE UNIQUE,
    password_hash           TEXT NOT NULL,
    display_name            TEXT NOT NULL,
    role                    TEXT NOT NULL CHECK (role IN ('ADMINISTRADOR', 'DENTISTA', 'RECEPCAO', 'TECNICO')),
    dentist_id              TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    ui_preferences_json     TEXT,
    active                  INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);
INSERT INTO users_new (id, username, password_hash, display_name, role, dentist_id, ui_preferences_json, active, created_at, updated_at)
SELECT id, username, password_hash, display_name, role, dentist_id, ui_preferences_json, active, created_at, updated_at FROM users;
DROP TABLE users;
ALTER TABLE users_new RENAME TO users;
CREATE INDEX idx_users_role ON users (role);
CREATE INDEX idx_users_dentist ON users (dentist_id);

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

INSERT OR IGNORE INTO medications (id, name, active_ingredient, presentation, concentration, pharmaceutical_form, recipe_extenso, notes, active, created_at, updated_at) VALUES
('10000000-0000-4000-8000-000000000001', 'Amoxicilina', 'amoxicilina', 'cápsula', '500 mg', 'cápsula', 'Amoxicilina 500 mg — cápsula. Tomar 1 cápsula de 8 em 8 horas, por 7 dias.', 'Antibiótico. Verificar alergia a penicilinas.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000002', 'Amoxicilina + Clavulanato', 'amoxicilina + clavulanato de potássio', 'comprimido', '875 mg + 125 mg', 'comprimido', 'Amoxicilina 875 mg + clavulanato de potássio 125 mg — comprimido. Tomar 1 comprimido de 12 em 12 horas, por 7 dias.', 'Antibiótico. Verificar alergia a penicilinas.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000003', 'Azitromicina', 'azitromicina', 'comprimido', '500 mg', 'comprimido', 'Azitromicina 500 mg — comprimido. Tomar 1 comprimido ao dia, por 3 dias.', 'Antibiótico.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000004', 'Clindamicina', 'clindamicina', 'cápsula', '300 mg', 'cápsula', 'Clindamicina 300 mg — cápsula. Tomar 1 cápsula de 8 em 8 horas, por 7 dias.', 'Antibiótico. Tomar com água.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000005', 'Metronidazol', 'metronidazol', 'comprimido', '250 mg', 'comprimido', 'Metronidazol 250 mg — comprimido. Tomar 1 comprimido de 8 em 8 horas, por 7 dias.', 'Antibiótico. Evitar bebidas alcoólicas.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000006', 'Ibuprofeno', 'ibuprofeno', 'comprimido', '600 mg', 'comprimido', 'Ibuprofeno 600 mg — comprimido. Tomar 1 comprimido de 8 em 8 horas, por até 3 dias, se dor.', 'Anti-inflamatório. Tomar após refeições.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000007', 'Paracetamol', 'paracetamol', 'comprimido', '750 mg', 'comprimido', 'Paracetamol 750 mg — comprimido. Tomar 1 comprimido de 6 em 6 horas, se dor ou febre.', 'Analgésico/antitérmico.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000008', 'Dipirona sódica', 'dipirona sódica', 'comprimido', '500 mg', 'comprimido', 'Dipirona sódica 500 mg — comprimido. Tomar 1 comprimido de 6 em 6 horas, se dor ou febre.', 'Analgésico/antitérmico.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000009', 'Nimesulida', 'nimesulida', 'comprimido', '100 mg', 'comprimido', 'Nimesulida 100 mg — comprimido. Tomar 1 comprimido de 12 em 12 horas, por até 3 dias.', 'Anti-inflamatório. Tomar após refeições.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000010', 'Dexametasona', 'dexametasona', 'comprimido', '4 mg', 'comprimido', 'Dexametasona 4 mg — comprimido. Tomar 1 comprimido ao dia, por 2 dias.', 'Corticoide. Uso conforme orientação profissional.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000011', 'Lidocaína 2% com epinefrina', 'lidocaína + epinefrina', 'carpule', '2% + 1:100.000', 'solução injetável', 'Lidocaína 2% com epinefrina 1:100.000 — solução injetável. Uso profissional.', 'Anestésico local de uso odontológico.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000012', 'Mepivacaína 2%', 'mepivacaína', 'carpule', '2%', 'solução injetável', 'Mepivacaína 2% — solução injetável. Uso profissional.', 'Anestésico local de uso odontológico.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000013', 'Clorexidina 0,12%', 'clorexidina digluconato', 'frasco', '0,12%', 'solução bucal', 'Clorexidina 0,12% — solução bucal. Bochechar 10 mL de 8 em 8 horas, por 7 dias, sem diluir.', 'Antisséptico bucal.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
('10000000-0000-4000-8000-000000000014', 'Gel de flúor', 'fluoreto de sódio', 'pote', '1,23%', 'gel', 'Gel de flúor 1,23% — aplicar conforme orientação profissional.', 'Prevenção de cáries.', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
