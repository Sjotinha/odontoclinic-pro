-- OdontoClinic Pro - migracao 0009 (Fase 8: Anexos CFO 2-10, autoria e LGPD)
-- Anexos ficam em tabelas estruturadas; a emissao gera snapshot imutavel em issued_documents.

ALTER TABLE issued_documents ADD COLUMN annex_type TEXT;
ALTER TABLE issued_documents ADD COLUMN source_entity_id TEXT;
ALTER TABLE issued_documents ADD COLUMN signature_meta_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE issued_documents ADD COLUMN editor_notes_hidden INTEGER NOT NULL DEFAULT 1
    CHECK (editor_notes_hidden IN (0, 1));

CREATE INDEX IF NOT EXISTS idx_issued_documents_annex ON issued_documents (patient_id, annex_type, issued_at);
CREATE INDEX IF NOT EXISTS idx_audit_patient_access ON audit_logs (entity, entity_id, timestamp_utc);

CREATE TABLE IF NOT EXISTS cfo_annex_records (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    dentist_id          TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    annex_type          TEXT NOT NULL CHECK (annex_type IN (
                            'CONTRACT', 'TCLE', 'COMPLEMENTARY_EXAMS', 'IMAGING',
                            'CERTIFICATE', 'PRESCRIPTION', 'REFERRAL', 'DELIVERY_RECEIPT',
                            'IMAGE_AUTHORIZATION')),
    title               TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'DRAFT'
                            CHECK (status IN ('DRAFT', 'ISSUED', 'ACTIVE', 'REVOKED', 'CANCELLED')),
    payload_json        TEXT NOT NULL DEFAULT '{}',
    issued_document_id  TEXT REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cfo_annex_patient ON cfo_annex_records (patient_id, annex_type, created_at);

CREATE TABLE IF NOT EXISTS complementary_exam_records (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    record_date         TEXT NOT NULL,
    exam_name           TEXT NOT NULL,
    origin              TEXT NOT NULL CHECK (origin IN ('CLINIC', 'PATIENT')),
    justification       TEXT,
    interpretation      TEXT,
    attachment_path     TEXT,
    delivery_ack        INTEGER NOT NULL DEFAULT 0 CHECK (delivery_ack IN (0, 1)),
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS dental_imaging_records (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    record_date         TEXT NOT NULL,
    kind                TEXT NOT NULL,
    justification       TEXT,
    storage_location    TEXT NOT NULL,
    asset_path          TEXT,
    created_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS treatment_contracts (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    dentist_id              TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    budget_id               TEXT REFERENCES budgets (id) ON DELETE SET NULL,
    status                  TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ISSUED', 'CANCELLED')),
    fine_percent_bps        INTEGER NOT NULL DEFAULT 200 CHECK (fine_percent_bps BETWEEN 0 AND 10000),
    interest_percent_bps_month INTEGER NOT NULL DEFAULT 100 CHECK (interest_percent_bps_month BETWEEN 0 AND 10000),
    deadline_days           INTEGER NOT NULL DEFAULT 30 CHECK (deadline_days > 0),
    guarantee_days          INTEGER NOT NULL DEFAULT 90 CHECK (guarantee_days >= 0),
    forum_city              TEXT,
    witnesses_json          TEXT NOT NULL DEFAULT '[]',
    payload_json            TEXT NOT NULL DEFAULT '{}',
    issued_document_id      TEXT REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS treatment_consents (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    dentist_id              TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    procedure_name          TEXT NOT NULL,
    specialty               TEXT,
    fields_json             TEXT NOT NULL DEFAULT '{}',
    emergency_exception     INTEGER NOT NULL DEFAULT 0 CHECK (emergency_exception IN (0, 1)),
    emergency_reason        TEXT,
    issued_document_id      TEXT REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS referrals (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    dentist_id          TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    kind                TEXT NOT NULL CHECK (kind IN ('MEDICAL', 'DENTAL')),
    specialty           TEXT NOT NULL,
    teeth_fdi           TEXT,
    summary             TEXT NOT NULL,
    procedure_name      TEXT,
    anesthesia          TEXT,
    duration            TEXT,
    return_intent       TEXT NOT NULL CHECK (return_intent IN ('WITH_RETURN', 'WITHOUT_RETURN')),
    payload_json        TEXT NOT NULL DEFAULT '{}',
    issued_document_id  TEXT REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS document_delivery_receipts (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    recipient_name      TEXT NOT NULL,
    recipient_document  TEXT,
    recipient_relation  TEXT,
    delivery_means      TEXT NOT NULL CHECK (delivery_means IN ('PHYSICAL', 'DIGITAL', 'EMAIL')),
    items_json          TEXT NOT NULL DEFAULT '[]',
    original_or_copy    TEXT NOT NULL DEFAULT 'COPY' CHECK (original_or_copy IN ('ORIGINAL', 'COPY')),
    guardian_ack        INTEGER NOT NULL DEFAULT 0 CHECK (guardian_ack IN (0, 1)),
    notes               TEXT,
    issued_document_id  TEXT REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS data_image_authorizations (
    id                  TEXT PRIMARY KEY,
    patient_id          TEXT NOT NULL REFERENCES patients (id),
    subject_type        TEXT NOT NULL CHECK (subject_type IN ('ADULT', 'MINOR')),
    purposes            TEXT NOT NULL,
    means               TEXT NOT NULL,
    status              TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'REVOKED')),
    granted_at          TEXT NOT NULL,
    revoked_at          TEXT,
    revoked_reason      TEXT,
    revoked_by          TEXT REFERENCES users (id) ON DELETE SET NULL,
    issued_document_id  TEXT REFERENCES issued_documents (id) ON DELETE SET NULL,
    payload_json        TEXT NOT NULL DEFAULT '{}',
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

-- Anexo 1 (anamnese) tambem pode gerar PDF; registros emitidos sao imutaveis.
CREATE INDEX IF NOT EXISTS idx_anamnesis_cfo_mode ON anamnesis_records (patient_id, mode);
