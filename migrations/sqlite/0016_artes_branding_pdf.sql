-- OdontoClinic Pro - migracao 0016
-- Artes/papelarias editaveis de PDF, logos de marca e snapshot de tema nos documentos emitidos.
-- 1) Tabelas branding_assets, document_art_profiles e document_type_art_overrides.
-- 2) Colunas aditivas theme_snapshot_json e logo_asset_sha256 em issued_documents.
-- 3) Amplia a categoria de document_templates para PRESCRIPTION_MAGISTRAL preservando modelos existentes.

CREATE TABLE IF NOT EXISTS branding_assets (
    id              TEXT PRIMARY KEY,
    file_name       TEXT NOT NULL UNIQUE,
    relative_path   TEXT NOT NULL UNIQUE,
    mime_type       TEXT NOT NULL CHECK (mime_type IN ('image/png', 'image/jpeg', 'image/webp', 'image/svg+xml')),
    width           INTEGER NOT NULL CHECK (width > 0),
    height          INTEGER NOT NULL CHECK (height > 0),
    sha256          TEXT NOT NULL,
    size_bytes      INTEGER NOT NULL CHECK (size_bytes > 0),
    created_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_branding_assets_created ON branding_assets (created_at);

CREATE TABLE IF NOT EXISTS document_art_profiles (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    theme_json      TEXT NOT NULL,
    active          INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    updated_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_document_art_single_active ON document_art_profiles (active) WHERE active = 1;

CREATE TABLE IF NOT EXISTS document_type_art_overrides (
    doc_type        TEXT PRIMARY KEY,
    override_json   TEXT NOT NULL,
    updated_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    updated_at      TEXT NOT NULL
);

ALTER TABLE issued_documents ADD COLUMN theme_snapshot_json TEXT;
ALTER TABLE issued_documents ADD COLUMN logo_asset_sha256 TEXT;

-- Reconstrucao de document_templates para ampliar o CHECK de categoria sem perder modelos.
CREATE TABLE document_templates_new (
    id                  TEXT PRIMARY KEY,
    category            TEXT NOT NULL CHECK (category IN (
                            'POST_OP', 'CONSENT_GENERAL', 'CONSENT_SPECIFIC', 'PRESCRIPTION',
                            'PRESCRIPTION_CONTROLLED', 'PRESCRIPTION_MAGISTRAL', 'CERTIFICATE',
                            'DECLARATION', 'EXAM_ORDER')),
    title               TEXT NOT NULL,
    specialty           TEXT,
    body_template       TEXT NOT NULL,
    requires_signature  INTEGER NOT NULL DEFAULT 1 CHECK (requires_signature IN (0, 1)),
    is_default          INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    active              INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);
INSERT INTO document_templates_new (id, category, title, specialty, body_template, requires_signature, is_default, active, created_at, updated_at)
SELECT id, category, title, specialty, body_template, requires_signature, is_default, active, created_at, updated_at FROM document_templates;
DROP TABLE document_templates;
ALTER TABLE document_templates_new RENAME TO document_templates;
CREATE INDEX IF NOT EXISTS idx_document_templates_category ON document_templates (category, active);

-- Modelo padrao de Receita Magistral (so e inserido se ainda nao existir).
INSERT OR IGNORE INTO document_templates (id, category, title, specialty, body_template, requires_signature, is_default, active, created_at, updated_at)
VALUES (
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
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
);
