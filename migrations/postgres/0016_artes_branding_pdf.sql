-- OdontoClinic Pro - espelho PostgreSQL da migracao 0016 (artes/papelarias e branding de PDF).
CREATE TABLE IF NOT EXISTS branding_assets (
    id              TEXT PRIMARY KEY,
    file_name       TEXT NOT NULL UNIQUE,
    relative_path   TEXT NOT NULL UNIQUE,
    mime_type       TEXT NOT NULL CHECK (mime_type IN ('image/png', 'image/jpeg', 'image/webp', 'image/svg+xml')),
    width           INTEGER NOT NULL CHECK (width > 0),
    height          INTEGER NOT NULL CHECK (height > 0),
    sha256          TEXT NOT NULL,
    size_bytes      BIGINT NOT NULL CHECK (size_bytes > 0),
    created_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_branding_assets_created ON branding_assets (created_at);

CREATE TABLE IF NOT EXISTS document_art_profiles (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    theme_json      TEXT NOT NULL,
    active          BOOLEAN NOT NULL DEFAULT TRUE,
    updated_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_document_art_single_active ON document_art_profiles (active) WHERE active;

CREATE TABLE IF NOT EXISTS document_type_art_overrides (
    doc_type        TEXT PRIMARY KEY,
    override_json   TEXT NOT NULL,
    updated_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    updated_at      TEXT NOT NULL
);

ALTER TABLE issued_documents
    ADD COLUMN IF NOT EXISTS theme_snapshot_json TEXT,
    ADD COLUMN IF NOT EXISTS logo_asset_sha256 TEXT;

ALTER TABLE document_templates DROP CONSTRAINT IF EXISTS document_templates_category_check;
ALTER TABLE document_templates ADD CONSTRAINT document_templates_category_check
    CHECK (category IN (
        'POST_OP', 'CONSENT_GENERAL', 'CONSENT_SPECIFIC', 'PRESCRIPTION',
        'PRESCRIPTION_CONTROLLED', 'PRESCRIPTION_MAGISTRAL', 'CERTIFICATE',
        'DECLARATION', 'EXAM_ORDER'));

INSERT INTO document_templates (id, category, title, specialty, body_template, requires_signature, is_default, active, created_at, updated_at)
SELECT
    '00000000-0000-4000-8000-000000003009',
    'PRESCRIPTION_MAGISTRAL',
    'Receituário magistral (farmácia e paciente)',
    'Farmácia',
    'Paciente: {{paciente}} — CPF {{cpf}}
Endereço: {{endereco}}

Uso interno — Fórmula magistral:

{{medicamentos}}

Posologia e orientações:
{{orientacoes}}

Data: {{data_extenso}}',
    TRUE, TRUE, TRUE,
    to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'),
    to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
WHERE NOT EXISTS (SELECT 1 FROM document_templates WHERE id = '00000000-0000-4000-8000-000000003009');
