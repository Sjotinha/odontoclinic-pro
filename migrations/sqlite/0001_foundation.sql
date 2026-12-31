-- OdontoClinic Pro — migração 0001 (fundação)
-- Convenções: UUID em TEXT, timestamps UTC ISO-8601 em TEXT, dinheiro em centavos (INTEGER),
-- percentuais em pontos-base (INTEGER; 10000 = 100,00%).

PRAGMA foreign_keys = ON;

-- ---------------------------------------------------------------------------
-- Clínica e aparência global
-- ---------------------------------------------------------------------------
CREATE TABLE clinic_settings (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    razao_social        TEXT NOT NULL,
    nome_fantasia       TEXT NOT NULL,
    cnpj_cpf            TEXT,
    cro_cl              TEXT,
    endereco_json       TEXT NOT NULL DEFAULT '{}',
    telefone            TEXT,
    whatsapp            TEXT,
    email               TEXT,
    site                TEXT,
    instagram           TEXT,
    logo_asset          TEXT,
    rodape_pdf          TEXT,
    cor_pdf_hex         TEXT,
    agenda_json         TEXT NOT NULL DEFAULT '{}',
    comissoes_json      TEXT NOT NULL DEFAULT '{}',
    backup_json         TEXT NOT NULL DEFAULT '{}',
    aparencia_json      TEXT NOT NULL DEFAULT '{}',
    demo_seed_enabled   INTEGER NOT NULL DEFAULT 0 CHECK (demo_seed_enabled IN (0, 1)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- Profissionais e usuários
-- ---------------------------------------------------------------------------
CREATE TABLE dentists (
    id                      TEXT PRIMARY KEY,
    nome                    TEXT NOT NULL,
    cro_numero              TEXT,
    cro_uf                  TEXT,
    especialidade           TEXT,
    telefone                TEXT,
    email                   TEXT,
    agenda_color            TEXT NOT NULL DEFAULT '#2563EB',
    default_commission_bps  INTEGER NOT NULL DEFAULT 0 CHECK (default_commission_bps BETWEEN 0 AND 10000),
    commission_basis        TEXT NOT NULL DEFAULT 'CASH' CHECK (commission_basis IN ('CASH', 'COMPETENCE')),
    deduct_lab_fee          INTEGER NOT NULL DEFAULT 0 CHECK (deduct_lab_fee IN (0, 1)),
    deduct_card_fee         INTEGER NOT NULL DEFAULT 0 CHECK (deduct_card_fee IN (0, 1)),
    signature_asset         TEXT,
    active                  INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);
CREATE INDEX idx_dentists_active ON dentists (active);

CREATE TABLE users (
    id                      TEXT PRIMARY KEY,
    username                TEXT NOT NULL COLLATE NOCASE UNIQUE,
    password_hash           TEXT NOT NULL,
    display_name            TEXT NOT NULL,
    role                    TEXT NOT NULL CHECK (role IN ('ADMINISTRADOR', 'DENTISTA', 'RECEPCAO')),
    dentist_id              TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    ui_preferences_json     TEXT,
    active                  INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);
CREATE INDEX idx_users_role ON users (role);
CREATE INDEX idx_users_dentist ON users (dentist_id);

-- ---------------------------------------------------------------------------
-- Tabelas de preço e procedimentos
-- ---------------------------------------------------------------------------
CREATE TABLE price_tables (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    type        TEXT NOT NULL CHECK (type IN ('PARTICULAR', 'CONVENIO')),
    active      INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    is_default  INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);
CREATE UNIQUE INDEX uq_price_tables_default ON price_tables (is_default) WHERE is_default = 1;

CREATE TABLE procedures (
    id                      TEXT PRIMARY KEY,
    category                TEXT NOT NULL,
    code                    TEXT,
    name                    TEXT NOT NULL,
    description             TEXT,
    default_duration_min    INTEGER NOT NULL DEFAULT 30 CHECK (default_duration_min > 0),
    active                  INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);
CREATE INDEX idx_procedures_category ON procedures (category, active);

CREATE TABLE price_table_items (
    id                      TEXT PRIMARY KEY,
    price_table_id          TEXT NOT NULL REFERENCES price_tables (id) ON DELETE CASCADE,
    procedure_id            TEXT NOT NULL REFERENCES procedures (id),
    price_cents             INTEGER NOT NULL CHECK (price_cents >= 0),
    lab_cost_cents          INTEGER CHECK (lab_cost_cents IS NULL OR lab_cost_cents >= 0),
    commission_override_bps INTEGER CHECK (commission_override_bps IS NULL OR commission_override_bps BETWEEN 0 AND 10000),
    active                  INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL,
    UNIQUE (price_table_id, procedure_id)
);
CREATE INDEX idx_price_table_items_table ON price_table_items (price_table_id, active);

-- ---------------------------------------------------------------------------
-- Pacientes e alertas
-- ---------------------------------------------------------------------------
CREATE TABLE patients (
    id                          TEXT PRIMARY KEY,
    nome_completo               TEXT NOT NULL,
    cpf                         TEXT,
    rg                          TEXT,
    data_nascimento             TEXT,
    sexo                        TEXT,
    estado_civil                TEXT,
    profissao                   TEXT,
    telefone                    TEXT,
    whatsapp                    TEXT,
    email                       TEXT,
    cep                         TEXT,
    logradouro                  TEXT,
    numero                      TEXT,
    complemento                 TEXT,
    bairro                      TEXT,
    cidade                      TEXT,
    uf                          TEXT,
    responsavel_nome            TEXT,
    responsavel_cpf             TEXT,
    responsavel_telefone        TEXT,
    price_table_id              TEXT REFERENCES price_tables (id) ON DELETE SET NULL,
    origem                      TEXT,
    notas_administrativas       TEXT,
    active                      INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    archived_at                 TEXT,
    created_at                  TEXT NOT NULL,
    updated_at                  TEXT NOT NULL
);
CREATE INDEX idx_patients_nome ON patients (nome_completo);
CREATE INDEX idx_patients_cpf ON patients (cpf);
CREATE INDEX idx_patients_active ON patients (active);

CREATE TABLE patient_alerts (
    id              TEXT PRIMARY KEY,
    patient_id      TEXT NOT NULL REFERENCES patients (id) ON DELETE CASCADE,
    tipo            TEXT NOT NULL CHECK (tipo IN ('ALERGIA', 'CONDICAO', 'MEDICAMENTO', 'OUTRO')),
    descricao       TEXT NOT NULL,
    severidade      TEXT NOT NULL CHECK (severidade IN ('CRITICO', 'ATENCAO', 'INFO')),
    ativo           INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1)),
    source          TEXT NOT NULL DEFAULT 'MANUAL' CHECK (source IN ('MANUAL', 'ANAMNESE')),
    created_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
CREATE INDEX idx_patient_alerts_patient ON patient_alerts (patient_id, ativo);

-- ---------------------------------------------------------------------------
-- Agenda
-- ---------------------------------------------------------------------------
CREATE TABLE appointments (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    dentist_id          TEXT NOT NULL REFERENCES dentists (id),
    chair_or_room       TEXT,
    procedure_label     TEXT,
    start_at            TEXT NOT NULL,
    duration_min        INTEGER NOT NULL CHECK (duration_min > 0),
    status              TEXT NOT NULL DEFAULT 'AGENDADO' CHECK (status IN (
                            'AGENDADO', 'CONFIRMADO', 'AGUARDANDO', 'EM_ATENDIMENTO',
                            'CONCLUIDO', 'FALTOU', 'CANCELADO')),
    notes               TEXT,
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX idx_appointments_start ON appointments (start_at);
CREATE INDEX idx_appointments_dentist_start ON appointments (dentist_id, start_at);
CREATE INDEX idx_appointments_patient ON appointments (patient_id, start_at);

CREATE TABLE schedule_blocks (
    id              TEXT PRIMARY KEY,
    dentist_id      TEXT REFERENCES dentists (id) ON DELETE CASCADE,
    title           TEXT NOT NULL,
    start_at        TEXT NOT NULL,
    end_at          TEXT NOT NULL,
    recurrence      TEXT,
    created_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at      TEXT NOT NULL,
    CHECK (end_at > start_at)
);
CREATE INDEX idx_schedule_blocks_range ON schedule_blocks (start_at, end_at);

-- ---------------------------------------------------------------------------
-- Anamnese
-- ---------------------------------------------------------------------------
CREATE TABLE anamnesis_records (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    dentist_id          TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    answers_json        TEXT NOT NULL DEFAULT '{}',
    blood_pressure      TEXT,
    chief_complaint     TEXT,
    observations        TEXT,
    signed_mode         TEXT NOT NULL DEFAULT 'NONE' CHECK (signed_mode IN ('SCREEN', 'PAPER', 'NONE')),
    signature_data      TEXT,
    content_sha256      TEXT NOT NULL,
    signed_at           TEXT,
    snapshot_json       TEXT NOT NULL,
    created_at          TEXT NOT NULL
);
CREATE INDEX idx_anamnesis_patient ON anamnesis_records (patient_id, created_at);
CREATE INDEX idx_anamnesis_dentist ON anamnesis_records (dentist_id);

-- ---------------------------------------------------------------------------
-- Orçamentos (criados antes do odontograma por referência bidirecional)
-- ---------------------------------------------------------------------------
CREATE TABLE budgets (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    dentist_id              TEXT NOT NULL REFERENCES dentists (id),
    price_table_id          TEXT NOT NULL REFERENCES price_tables (id),
    title                   TEXT NOT NULL,
    code_seq                INTEGER NOT NULL,
    status                  TEXT NOT NULL DEFAULT 'RASCUNHO' CHECK (status IN (
                                'RASCUNHO', 'ENVIADO', 'APROVADO_TOTAL', 'APROVADO_PARCIAL',
                                'RECUSADO', 'EXPIRADO')),
    global_discount_type    TEXT CHECK (global_discount_type IS NULL OR global_discount_type IN ('FIXED', 'PERCENT')),
    global_discount_value   INTEGER NOT NULL DEFAULT 0 CHECK (global_discount_value >= 0),
    notes                   TEXT,
    valid_until             TEXT,
    approved_plan_id        TEXT,
    created_by              TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL,
    approved_at             TEXT,
    UNIQUE (patient_id, code_seq)
);
CREATE INDEX idx_budgets_patient ON budgets (patient_id, created_at);
CREATE INDEX idx_budgets_status ON budgets (status);

CREATE TABLE budget_plans (
    id                  TEXT PRIMARY KEY,
    budget_id           TEXT NOT NULL REFERENCES budgets (id) ON DELETE CASCADE,
    name                TEXT NOT NULL,
    is_selected         INTEGER NOT NULL DEFAULT 0 CHECK (is_selected IN (0, 1)),
    subtotal_cents      INTEGER NOT NULL DEFAULT 0 CHECK (subtotal_cents >= 0),
    discount_type       TEXT CHECK (discount_type IS NULL OR discount_type IN ('FIXED', 'PERCENT')),
    discount_value      INTEGER NOT NULL DEFAULT 0 CHECK (discount_value >= 0),
    discount_cents      INTEGER NOT NULL DEFAULT 0 CHECK (discount_cents >= 0),
    total_cents         INTEGER NOT NULL DEFAULT 0 CHECK (total_cents >= 0),
    installment_count   INTEGER NOT NULL DEFAULT 1 CHECK (installment_count BETWEEN 1 AND 60),
    sort_order          INTEGER NOT NULL DEFAULT 0,
    created_at          TEXT NOT NULL
);
CREATE INDEX idx_budget_plans_budget ON budget_plans (budget_id, sort_order);

CREATE TABLE budget_items (
    id                          TEXT PRIMARY KEY,
    plan_id                     TEXT NOT NULL REFERENCES budget_plans (id) ON DELETE CASCADE,
    procedure_id                TEXT REFERENCES procedures (id) ON DELETE SET NULL,
    procedure_name_snapshot     TEXT NOT NULL,
    tooth_scope                 TEXT,
    tooth_code                  TEXT,
    surfaces_json               TEXT,
    unit_price_cents_snapshot   INTEGER NOT NULL CHECK (unit_price_cents_snapshot >= 0),
    discount_cents              INTEGER NOT NULL DEFAULT 0 CHECK (discount_cents >= 0),
    lab_cost_cents_snapshot     INTEGER NOT NULL DEFAULT 0 CHECK (lab_cost_cents_snapshot >= 0),
    dentist_id                  TEXT NOT NULL REFERENCES dentists (id),
    execution_status            TEXT NOT NULL DEFAULT 'PENDING' CHECK (execution_status IN (
                                    'PENDING', 'IN_PROGRESS', 'COMPLETED', 'CANCELLED')),
    approval_status             TEXT NOT NULL DEFAULT 'INCLUDED' CHECK (approval_status IN (
                                    'INCLUDED', 'APPROVED', 'DEFERRED', 'REJECTED')),
    completed_at                TEXT,
    odontogram_entry_id         TEXT,
    sort_order                  INTEGER NOT NULL DEFAULT 0,
    created_at                  TEXT NOT NULL,
    CHECK (discount_cents <= unit_price_cents_snapshot)
);
CREATE INDEX idx_budget_items_plan ON budget_items (plan_id, sort_order);
CREATE INDEX idx_budget_items_dentist ON budget_items (dentist_id);

-- ---------------------------------------------------------------------------
-- Odontograma
-- ---------------------------------------------------------------------------
CREATE TABLE odontogram_entries (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    dentition               TEXT NOT NULL CHECK (dentition IN ('PERMANENT', 'DECIDUOUS', 'MIXED')),
    scope                   TEXT NOT NULL DEFAULT 'TOOTH' CHECK (scope IN ('TOOTH', 'REGION', 'ARCH')),
    tooth_code              TEXT,
    region_code             TEXT,
    surface                 TEXT CHECK (surface IS NULL OR surface IN ('WHOLE', 'V', 'L', 'P', 'M', 'D', 'O', 'I')),
    condition               TEXT NOT NULL,
    notes                   TEXT,
    source_budget_item_id   TEXT REFERENCES budget_items (id) ON DELETE SET NULL,
    recorded_by             TEXT REFERENCES users (id) ON DELETE SET NULL,
    recorded_at             TEXT NOT NULL,
    is_current              INTEGER NOT NULL DEFAULT 1 CHECK (is_current IN (0, 1)),
    superseded_by_id        TEXT REFERENCES odontogram_entries (id)
);
CREATE INDEX idx_odontogram_patient_current ON odontogram_entries (patient_id, is_current);
CREATE INDEX idx_odontogram_tooth ON odontogram_entries (patient_id, tooth_code, surface);

-- ---------------------------------------------------------------------------
-- Evolução clínica
-- ---------------------------------------------------------------------------
CREATE TABLE clinical_evolutions (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    dentist_id              TEXT NOT NULL REFERENCES dentists (id),
    appointment_id          TEXT REFERENCES appointments (id) ON DELETE SET NULL,
    tooth_scope             TEXT,
    description             TEXT NOT NULL,
    materials_used          TEXT,
    parent_evolution_id     TEXT REFERENCES clinical_evolutions (id),
    locked_after_at         TEXT NOT NULL,
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);
CREATE INDEX idx_evolutions_patient ON clinical_evolutions (patient_id, created_at);
CREATE INDEX idx_evolutions_appointment ON clinical_evolutions (appointment_id);

CREATE TRIGGER trg_clinical_evolutions_no_delete
BEFORE DELETE ON clinical_evolutions
BEGIN
    SELECT RAISE(ABORT, 'clinical_evolutions: exclusao proibida (use adendo)');
END;

CREATE TRIGGER trg_clinical_evolutions_lock_after
BEFORE UPDATE ON clinical_evolutions
WHEN OLD.locked_after_at IS NOT NULL AND julianday('now') > julianday(OLD.locked_after_at)
BEGIN
    SELECT RAISE(ABORT, 'clinical_evolutions: registro travado apos 24h; crie um adendo');
END;

-- ---------------------------------------------------------------------------
-- Financeiro
-- ---------------------------------------------------------------------------
CREATE TABLE cash_register_sessions (
    id                          TEXT PRIMARY KEY,
    opened_at                   TEXT NOT NULL,
    closed_at                   TEXT,
    opened_by                   TEXT REFERENCES users (id) ON DELETE SET NULL,
    closed_by                   TEXT REFERENCES users (id) ON DELETE SET NULL,
    opening_balance_cents       INTEGER NOT NULL DEFAULT 0,
    expected_closing_cents      INTEGER,
    counted_closing_cents       INTEGER,
    notes                       TEXT,
    status                      TEXT NOT NULL DEFAULT 'ABERTO' CHECK (status IN ('ABERTO', 'FECHADO'))
);
CREATE INDEX idx_cash_sessions_status ON cash_register_sessions (status, opened_at);

CREATE TABLE payment_methods (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,
    fee_bps         INTEGER NOT NULL DEFAULT 0 CHECK (fee_bps BETWEEN 0 AND 10000),
    active          INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    sort_order      INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE receivables (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    budget_id           TEXT REFERENCES budgets (id),
    plan_id             TEXT REFERENCES budget_plans (id),
    description         TEXT NOT NULL,
    installment_number  INTEGER NOT NULL DEFAULT 1 CHECK (installment_number >= 1),
    total_installments  INTEGER NOT NULL DEFAULT 1 CHECK (total_installments >= 1),
    due_date            TEXT NOT NULL,
    amount_cents        INTEGER NOT NULL CHECK (amount_cents > 0),
    paid_cents          INTEGER NOT NULL DEFAULT 0 CHECK (paid_cents >= 0),
    status              TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN (
                            'PENDING', 'PARTIAL', 'PAID', 'OVERDUE', 'CANCELLED')),
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    cancelled_at        TEXT,
    cancel_reason       TEXT
);
CREATE INDEX idx_receivables_patient ON receivables (patient_id, status);
CREATE INDEX idx_receivables_due ON receivables (status, due_date);
CREATE INDEX idx_receivables_budget ON receivables (budget_id);

CREATE TABLE payments (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    received_at             TEXT NOT NULL,
    amount_cents            INTEGER NOT NULL CHECK (amount_cents <> 0),
    card_fee_bps            INTEGER NOT NULL DEFAULT 0 CHECK (card_fee_bps BETWEEN 0 AND 10000),
    net_amount_cents        INTEGER NOT NULL,
    method                  TEXT NOT NULL,
    reference               TEXT,
    notes                   TEXT,
    reversed_by_payment_id  TEXT REFERENCES payments (id),
    cash_session_id         TEXT REFERENCES cash_register_sessions (id) ON DELETE SET NULL,
    created_by              TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at              TEXT NOT NULL
);
CREATE INDEX idx_payments_patient ON payments (patient_id, received_at);
CREATE INDEX idx_payments_session ON payments (cash_session_id);

CREATE TABLE payment_allocations (
    id                  TEXT PRIMARY KEY,
    payment_id          TEXT NOT NULL REFERENCES payments (id),
    receivable_id       TEXT NOT NULL REFERENCES receivables (id),
    allocated_cents     INTEGER NOT NULL CHECK (allocated_cents <> 0),
    created_at          TEXT NOT NULL
);
CREATE INDEX idx_payment_allocations_payment ON payment_allocations (payment_id);
CREATE INDEX idx_payment_allocations_receivable ON payment_allocations (receivable_id);

CREATE TABLE commission_payouts (
    id                  TEXT PRIMARY KEY,
    dentist_id          TEXT NOT NULL REFERENCES dentists (id),
    period_start        TEXT NOT NULL,
    period_end          TEXT NOT NULL,
    total_cents         INTEGER NOT NULL,
    method              TEXT,
    paid_at             TEXT NOT NULL,
    notes               TEXT,
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL
);
CREATE INDEX idx_payouts_dentist ON commission_payouts (dentist_id, paid_at);

CREATE TABLE dentist_commissions (
    id                          TEXT PRIMARY KEY,
    dentist_id                  TEXT NOT NULL REFERENCES dentists (id),
    budget_item_id              TEXT REFERENCES budget_items (id),
    payment_allocation_id       TEXT REFERENCES payment_allocations (id),
    base_amount_cents           INTEGER NOT NULL,
    lab_deduction_cents         INTEGER NOT NULL DEFAULT 0,
    card_fee_deduction_cents    INTEGER NOT NULL DEFAULT 0,
    commission_bps              INTEGER NOT NULL CHECK (commission_bps BETWEEN 0 AND 10000),
    commission_amount_cents     INTEGER NOT NULL,
    status                      TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'READY', 'PAID', 'CANCELLED')),
    payout_id                   TEXT REFERENCES commission_payouts (id),
    notes                       TEXT,
    created_at                  TEXT NOT NULL
);
CREATE INDEX idx_commissions_dentist ON dentist_commissions (dentist_id, status);
CREATE INDEX idx_commissions_item ON dentist_commissions (budget_item_id);

CREATE TABLE expenses (
    id                  TEXT PRIMARY KEY,
    description         TEXT NOT NULL,
    category            TEXT NOT NULL,
    supplier            TEXT,
    amount_cents        INTEGER NOT NULL CHECK (amount_cents > 0),
    due_date            TEXT NOT NULL,
    paid_at             TEXT,
    method              TEXT,
    status              TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'PAID', 'CANCELLED')),
    recurrence          TEXT,
    dentist_id          TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    cash_session_id     TEXT REFERENCES cash_register_sessions (id) ON DELETE SET NULL,
    notes               TEXT,
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX idx_expenses_status_due ON expenses (status, due_date);

-- ---------------------------------------------------------------------------
-- Estoque
-- ---------------------------------------------------------------------------
CREATE TABLE inventory_items (
    id                  TEXT PRIMARY KEY,
    name                TEXT NOT NULL,
    sku                 TEXT,
    category            TEXT NOT NULL,
    unit                TEXT NOT NULL,
    current_qty         INTEGER NOT NULL DEFAULT 0,
    min_qty             INTEGER NOT NULL DEFAULT 0 CHECK (min_qty >= 0),
    unit_cost_cents     INTEGER NOT NULL DEFAULT 0 CHECK (unit_cost_cents >= 0),
    supplier            TEXT,
    batch               TEXT,
    expires_at          TEXT,
    notes               TEXT,
    active              INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX idx_inventory_items_active ON inventory_items (active);

CREATE TABLE inventory_movements (
    id                  TEXT PRIMARY KEY,
    item_id             TEXT NOT NULL REFERENCES inventory_items (id),
    type                TEXT NOT NULL CHECK (type IN ('IN', 'OUT', 'ADJUST', 'EXPIRED')),
    qty                 INTEGER NOT NULL CHECK (qty <> 0),
    unit_cost_cents     INTEGER CHECK (unit_cost_cents IS NULL OR unit_cost_cents >= 0),
    reason              TEXT,
    reference           TEXT,
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL
);
CREATE INDEX idx_inventory_movements_item ON inventory_movements (item_id, created_at);

CREATE TRIGGER trg_inventory_movements_no_update
BEFORE UPDATE ON inventory_movements
BEGIN
    SELECT RAISE(ABORT, 'inventory_movements: kardex imutavel');
END;

CREATE TRIGGER trg_inventory_movements_no_delete
BEFORE DELETE ON inventory_movements
BEGIN
    SELECT RAISE(ABORT, 'inventory_movements: kardex imutavel');
END;

-- ---------------------------------------------------------------------------
-- Documentos e WhatsApp
-- ---------------------------------------------------------------------------
CREATE TABLE document_templates (
    id                  TEXT PRIMARY KEY,
    category            TEXT NOT NULL CHECK (category IN (
                            'POST_OP', 'CONSENT_GENERAL', 'CONSENT_SPECIFIC', 'PRESCRIPTION',
                            'PRESCRIPTION_CONTROLLED', 'CERTIFICATE', 'DECLARATION', 'EXAM_ORDER')),
    title               TEXT NOT NULL,
    specialty           TEXT,
    body_template       TEXT NOT NULL,
    requires_signature  INTEGER NOT NULL DEFAULT 1 CHECK (requires_signature IN (0, 1)),
    is_default          INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    active              INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX idx_document_templates_category ON document_templates (category, active);

CREATE TABLE issued_documents (
    id                          TEXT PRIMARY KEY,
    patient_id                  TEXT NOT NULL REFERENCES patients (id),
    dentist_id                  TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    appointment_id              TEXT REFERENCES appointments (id) ON DELETE SET NULL,
    template_id                 TEXT REFERENCES document_templates (id) ON DELETE SET NULL,
    category                    TEXT NOT NULL,
    title                       TEXT NOT NULL,
    rendered_content_snapshot   TEXT NOT NULL,
    metadata_json               TEXT NOT NULL DEFAULT '{}',
    pdf_blob                    BLOB NOT NULL,
    pdf_sha256                  TEXT NOT NULL,
    signed_mode                 TEXT NOT NULL DEFAULT 'NONE' CHECK (signed_mode IN ('SCREEN', 'PAPER', 'NONE')),
    signature_image             TEXT,
    content_sha256              TEXT NOT NULL,
    signed_at                   TEXT,
    issued_at                   TEXT NOT NULL,
    issued_by                   TEXT REFERENCES users (id) ON DELETE SET NULL
);
CREATE INDEX idx_issued_documents_patient ON issued_documents (patient_id, issued_at);
CREATE INDEX idx_issued_documents_dentist ON issued_documents (dentist_id);

CREATE TRIGGER trg_issued_documents_no_update
BEFORE UPDATE ON issued_documents
BEGIN
    SELECT RAISE(ABORT, 'issued_documents: documento emitido e imutavel');
END;

CREATE TRIGGER trg_issued_documents_no_delete
BEFORE DELETE ON issued_documents
BEGIN
    SELECT RAISE(ABORT, 'issued_documents: documento emitido e imutavel');
END;

CREATE TABLE whatsapp_templates (
    id              TEXT PRIMARY KEY,
    category        TEXT NOT NULL,
    title           TEXT NOT NULL,
    body_template   TEXT NOT NULL,
    active          INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    sort_order      INTEGER NOT NULL DEFAULT 0,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
CREATE INDEX idx_whatsapp_templates_category ON whatsapp_templates (category, sort_order);

-- ---------------------------------------------------------------------------
-- Auditoria append-only
-- ---------------------------------------------------------------------------
CREATE TABLE audit_logs (
    id              TEXT PRIMARY KEY,
    timestamp_utc   TEXT NOT NULL,
    user_id         TEXT,
    user_role       TEXT,
    action          TEXT NOT NULL,
    entity          TEXT NOT NULL,
    entity_id       TEXT,
    summary         TEXT NOT NULL,
    before_json     TEXT,
    after_json      TEXT
);
CREATE INDEX idx_audit_timestamp ON audit_logs (timestamp_utc);
CREATE INDEX idx_audit_entity ON audit_logs (entity, entity_id);
CREATE INDEX idx_audit_user ON audit_logs (user_id);

CREATE TRIGGER trg_audit_logs_no_update
BEFORE UPDATE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs: trilha append-only (UPDATE proibido)');
END;

CREATE TRIGGER trg_audit_logs_no_delete
BEFORE DELETE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs: trilha append-only (DELETE proibido)');
END;

-- ---------------------------------------------------------------------------
-- Sequências documentais (numeração de orçamentos, recibos etc.)
-- ---------------------------------------------------------------------------
CREATE TABLE document_sequences (
    name        TEXT PRIMARY KEY,
    next_value  INTEGER NOT NULL DEFAULT 1
);

-- ---------------------------------------------------------------------------
-- Seeds técnicos (sem dados pessoais)
-- ---------------------------------------------------------------------------
INSERT INTO price_tables (id, name, type, active, is_default, created_at, updated_at)
VALUES ('00000000-0000-4000-8000-000000000201', 'Particular', 'PARTICULAR', 1, 1,
        strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));

INSERT INTO payment_methods (id, name, fee_bps, active, sort_order) VALUES
    ('00000000-0000-4000-8000-000000000101', 'PIX', 0, 1, 1),
    ('00000000-0000-4000-8000-000000000102', 'Dinheiro', 0, 1, 2),
    ('00000000-0000-4000-8000-000000000103', 'Cartão de Débito', 0, 1, 3),
    ('00000000-0000-4000-8000-000000000104', 'Cartão de Crédito', 0, 1, 4),
    ('00000000-0000-4000-8000-000000000105', 'Boleto', 0, 1, 5),
    ('00000000-0000-4000-8000-000000000106', 'Transferência', 0, 1, 6);
