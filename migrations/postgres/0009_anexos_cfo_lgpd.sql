-- OdontoClinic Pro - espelho PostgreSQL da migracao 0009 (nao executado no runtime SQLite).
ALTER TABLE issued_documents
    ADD COLUMN IF NOT EXISTS annex_type TEXT,
    ADD COLUMN IF NOT EXISTS source_entity_id UUID,
    ADD COLUMN IF NOT EXISTS signature_meta_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS editor_notes_hidden BOOLEAN NOT NULL DEFAULT TRUE;
CREATE INDEX IF NOT EXISTS idx_issued_documents_annex ON issued_documents (patient_id, annex_type, issued_at);
CREATE INDEX IF NOT EXISTS idx_audit_patient_access ON audit_logs (entity, entity_id, timestamp_utc);

CREATE TABLE IF NOT EXISTS cfo_annex_records (
    id UUID PRIMARY KEY,
    patient_id UUID NOT NULL REFERENCES patients (id),
    dentist_id UUID REFERENCES dentists (id) ON DELETE SET NULL,
    annex_type TEXT NOT NULL CHECK (annex_type IN (
        'CONTRACT', 'TCLE', 'COMPLEMENTARY_EXAMS', 'IMAGING', 'CERTIFICATE',
        'PRESCRIPTION', 'REFERRAL', 'DELIVERY_RECEIPT', 'IMAGE_AUTHORIZATION')),
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ISSUED', 'ACTIVE', 'REVOKED', 'CANCELLED')),
    payload_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    issued_document_id UUID REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cfo_annex_patient ON cfo_annex_records (patient_id, annex_type, created_at);

CREATE TABLE IF NOT EXISTS complementary_exam_records (
    id UUID PRIMARY KEY, patient_id UUID NOT NULL REFERENCES patients (id), record_date TIMESTAMPTZ NOT NULL,
    exam_name TEXT NOT NULL, origin TEXT NOT NULL CHECK (origin IN ('CLINIC', 'PATIENT')),
    justification TEXT, interpretation TEXT, attachment_path TEXT, delivery_ack BOOLEAN NOT NULL DEFAULT FALSE,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL, created_at TIMESTAMPTZ NOT NULL
);
CREATE TABLE IF NOT EXISTS dental_imaging_records (
    id UUID PRIMARY KEY, patient_id UUID NOT NULL REFERENCES patients (id), record_date TIMESTAMPTZ NOT NULL,
    kind TEXT NOT NULL, justification TEXT, storage_location TEXT NOT NULL, asset_path TEXT,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL, created_at TIMESTAMPTZ NOT NULL
);
CREATE TABLE IF NOT EXISTS treatment_contracts (
    id UUID PRIMARY KEY, patient_id UUID NOT NULL REFERENCES patients (id),
    dentist_id UUID REFERENCES dentists (id) ON DELETE SET NULL, budget_id UUID REFERENCES budgets (id) ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'ISSUED', 'CANCELLED')),
    fine_percent_bps INTEGER NOT NULL DEFAULT 200, interest_percent_bps_month INTEGER NOT NULL DEFAULT 100,
    deadline_days INTEGER NOT NULL DEFAULT 30, guarantee_days INTEGER NOT NULL DEFAULT 90,
    forum_city TEXT, witnesses_json JSONB NOT NULL DEFAULT '[]'::jsonb, payload_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    issued_document_id UUID REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL, updated_at TIMESTAMPTZ NOT NULL
);
CREATE TABLE IF NOT EXISTS treatment_consents (
    id UUID PRIMARY KEY, patient_id UUID NOT NULL REFERENCES patients (id),
    dentist_id UUID REFERENCES dentists (id) ON DELETE SET NULL, procedure_name TEXT NOT NULL, specialty TEXT,
    fields_json JSONB NOT NULL DEFAULT '{}'::jsonb, emergency_exception BOOLEAN NOT NULL DEFAULT FALSE,
    emergency_reason TEXT, issued_document_id UUID REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL, updated_at TIMESTAMPTZ NOT NULL
);
CREATE TABLE IF NOT EXISTS referrals (
    id UUID PRIMARY KEY, patient_id UUID NOT NULL REFERENCES patients (id),
    dentist_id UUID REFERENCES dentists (id) ON DELETE SET NULL, kind TEXT NOT NULL CHECK (kind IN ('MEDICAL', 'DENTAL')),
    specialty TEXT NOT NULL, teeth_fdi TEXT, summary TEXT NOT NULL, procedure_name TEXT, anesthesia TEXT, duration TEXT,
    return_intent TEXT NOT NULL CHECK (return_intent IN ('WITH_RETURN', 'WITHOUT_RETURN')),
    payload_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    issued_document_id UUID REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL, updated_at TIMESTAMPTZ NOT NULL
);
CREATE TABLE IF NOT EXISTS document_delivery_receipts (
    id UUID PRIMARY KEY, patient_id UUID NOT NULL REFERENCES patients (id), recipient_name TEXT NOT NULL,
    recipient_document TEXT, recipient_relation TEXT,
    delivery_means TEXT NOT NULL CHECK (delivery_means IN ('PHYSICAL', 'DIGITAL', 'EMAIL')),
    items_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    original_or_copy TEXT NOT NULL DEFAULT 'COPY' CHECK (original_or_copy IN ('ORIGINAL', 'COPY')),
    guardian_ack BOOLEAN NOT NULL DEFAULT FALSE, notes TEXT,
    issued_document_id UUID REFERENCES issued_documents (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL, updated_at TIMESTAMPTZ NOT NULL
);
CREATE TABLE IF NOT EXISTS data_image_authorizations (
    id UUID PRIMARY KEY, patient_id UUID NOT NULL REFERENCES patients (id),
    subject_type TEXT NOT NULL CHECK (subject_type IN ('ADULT', 'MINOR')),
    purposes TEXT NOT NULL, means TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'REVOKED')),
    granted_at TIMESTAMPTZ NOT NULL, revoked_at TIMESTAMPTZ, revoked_reason TEXT,
    revoked_by UUID REFERENCES users (id) ON DELETE SET NULL,
    issued_document_id UUID REFERENCES issued_documents (id) ON DELETE SET NULL,
    payload_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL, updated_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_anamnesis_cfo_mode ON anamnesis_records (patient_id, mode);
