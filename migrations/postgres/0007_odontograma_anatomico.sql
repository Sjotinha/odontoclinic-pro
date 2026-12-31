-- OdontoClinic Pro - espelho PostgreSQL da migracao 0007 (nao executado no runtime SQLite).
ALTER TABLE odontogram_entries
    ADD COLUMN IF NOT EXISTS phase TEXT NOT NULL DEFAULT 'INITIAL'
        CHECK (phase IN ('INITIAL', 'PLANNED', 'EXECUTED')),
    ADD COLUMN IF NOT EXISTS layer TEXT NOT NULL DEFAULT 'PRESENCE'
        CHECK (layer IN ('PRESENCE', 'ROOT_ENDO', 'IMPLANT', 'CORONAL_FACE', 'PROSTHESIS', 'ORTHO_PERIO')),
    ADD COLUMN IF NOT EXISTS target_part TEXT NOT NULL DEFAULT 'WHOLE'
        CHECK (target_part IN ('WHOLE', 'V', 'L', 'P', 'M', 'D', 'O', 'I', 'CERVICAL',
            'ROOT_MV', 'ROOT_DV', 'ROOT_P', 'ROOT_M', 'ROOT_D', 'ROOT_V', 'ROOT_L', 'ROOT_ALL')),
    ADD COLUMN IF NOT EXISTS material TEXT,
    ADD COLUMN IF NOT EXISTS implant_state TEXT
        CHECK (implant_state IS NULL OR implant_state IN ('PLANNED', 'SUBMERGED', 'HEALING_ABUTMENT',
            'PROVISIONAL_CROWN', 'FINAL_CROWN', 'PROTOCOL')),
    ADD COLUMN IF NOT EXISTS origin TEXT NOT NULL DEFAULT 'CLINIC'
        CHECK (origin IN ('THIRD_PARTY', 'CLINIC')),
    ADD COLUMN IF NOT EXISTS metadata_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS source_evolution_id UUID,
    ADD COLUMN IF NOT EXISTS entry_kind TEXT NOT NULL DEFAULT 'BASE'
        CHECK (entry_kind IN ('BASE', 'ADDENDUM')),
    ADD COLUMN IF NOT EXISTS amends_entry_id UUID,
    ADD COLUMN IF NOT EXISTS reason TEXT;

UPDATE odontogram_entries SET layer = 'CORONAL_FACE'
 WHERE condition IN ('CARIE', 'RESTAURACAO', 'RESTAURACAO_PROVISORIA', 'SELANTE', 'FRATURA');
UPDATE odontogram_entries SET layer = 'ROOT_ENDO' WHERE condition = 'ENDODONTIA';
UPDATE odontogram_entries SET layer = 'IMPLANT' WHERE condition = 'IMPLANTE';
UPDATE odontogram_entries SET layer = 'PROSTHESIS' WHERE condition = 'COROA';
UPDATE odontogram_entries SET layer = 'ORTHO_PERIO' WHERE condition = 'EXODONTIA_INDICADA';
UPDATE odontogram_entries SET target_part = 'ROOT_ALL' WHERE layer = 'ROOT_ENDO' AND target_part = 'WHOLE';
UPDATE odontogram_entries SET target_part = 'ROOT_ALL' WHERE layer = 'IMPLANT' AND target_part = 'WHOLE';

CREATE INDEX IF NOT EXISTS idx_odontogram_patient_phase ON odontogram_entries (patient_id, phase, is_current);
CREATE INDEX IF NOT EXISTS idx_odontogram_layer ON odontogram_entries (patient_id, tooth_code, phase, layer);
CREATE INDEX IF NOT EXISTS idx_odontogram_evolution ON odontogram_entries (source_evolution_id);

CREATE TABLE IF NOT EXISTS odontogram_freezes (
    patient_id UUID PRIMARY KEY REFERENCES patients (id) ON DELETE CASCADE,
    frozen_at TIMESTAMPTZ NOT NULL,
    frozen_by UUID REFERENCES users (id) ON DELETE SET NULL,
    frozen_by_name TEXT,
    content_sha256 TEXT NOT NULL,
    snapshot_json JSONB NOT NULL
);

CREATE OR REPLACE FUNCTION odontogram_entries_guard() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'odontogram_entries: exclusao proibida; use adendo ou novo registro';
    END IF;
    IF TG_OP = 'INSERT' AND NEW.phase = 'INITIAL' AND NEW.entry_kind <> 'ADDENDUM'
       AND EXISTS (SELECT 1 FROM odontogram_freezes WHERE patient_id = NEW.patient_id) THEN
        RAISE EXCEPTION 'odontograma inicial congelado; registre um adendo auditado';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_odontogram_entries_guard ON odontogram_entries;
CREATE TRIGGER trg_odontogram_entries_guard BEFORE INSERT OR DELETE ON odontogram_entries
FOR EACH ROW EXECUTE FUNCTION odontogram_entries_guard();

CREATE TABLE IF NOT EXISTS odontogram_descriptive (
    patient_id UUID PRIMARY KEY REFERENCES patients (id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    updated_by UUID REFERENCES users (id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL
);