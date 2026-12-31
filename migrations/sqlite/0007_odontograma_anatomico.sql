-- OdontoClinic Pro - migracao 0007 (Fase 8: odontograma anatomico em camadas)
-- Mantem os registros legados (Fase 4) como INITIAL/PRESENCE e adiciona os eixos
-- fase, camada, alvo, material, estado do implante e origem.

ALTER TABLE odontogram_entries ADD COLUMN phase TEXT NOT NULL DEFAULT 'INITIAL'
    CHECK (phase IN ('INITIAL', 'PLANNED', 'EXECUTED'));
ALTER TABLE odontogram_entries ADD COLUMN layer TEXT NOT NULL DEFAULT 'PRESENCE'
    CHECK (layer IN ('PRESENCE', 'ROOT_ENDO', 'IMPLANT', 'CORONAL_FACE', 'PROSTHESIS', 'ORTHO_PERIO'));
ALTER TABLE odontogram_entries ADD COLUMN target_part TEXT NOT NULL DEFAULT 'WHOLE'
    CHECK (target_part IN (
        'WHOLE', 'V', 'L', 'P', 'M', 'D', 'O', 'I', 'CERVICAL',
        'ROOT_MV', 'ROOT_DV', 'ROOT_P', 'ROOT_M', 'ROOT_D', 'ROOT_V', 'ROOT_L', 'ROOT_ALL'));
ALTER TABLE odontogram_entries ADD COLUMN material TEXT;
ALTER TABLE odontogram_entries ADD COLUMN implant_state TEXT
    CHECK (implant_state IS NULL OR implant_state IN (
        'PLANNED', 'SUBMERGED', 'HEALING_ABUTMENT', 'PROVISIONAL_CROWN', 'FINAL_CROWN', 'PROTOCOL'));
ALTER TABLE odontogram_entries ADD COLUMN origin TEXT NOT NULL DEFAULT 'CLINIC'
    CHECK (origin IN ('THIRD_PARTY', 'CLINIC'));
ALTER TABLE odontogram_entries ADD COLUMN metadata_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE odontogram_entries ADD COLUMN source_evolution_id TEXT;
ALTER TABLE odontogram_entries ADD COLUMN entry_kind TEXT NOT NULL DEFAULT 'BASE'
    CHECK (entry_kind IN ('BASE', 'ADDENDUM'));
ALTER TABLE odontogram_entries ADD COLUMN amends_entry_id TEXT;
ALTER TABLE odontogram_entries ADD COLUMN reason TEXT;

-- Converte os registros legados para a camada correspondente a condicao.
UPDATE odontogram_entries SET layer = 'CORONAL_FACE'
 WHERE condition IN ('CARIE', 'RESTAURACAO', 'RESTAURACAO_PROVISORIA', 'SELANTE', 'FRATURA');
UPDATE odontogram_entries SET layer = 'ROOT_ENDO' WHERE condition = 'ENDODONTIA';
UPDATE odontogram_entries SET layer = 'IMPLANT' WHERE condition = 'IMPLANTE';
UPDATE odontogram_entries SET layer = 'PROSTHESIS' WHERE condition = 'COROA';
UPDATE odontogram_entries SET layer = 'ORTHO_PERIO' WHERE condition = 'EXODONTIA_INDICADA';
UPDATE odontogram_entries SET target_part = 'ROOT_ALL' WHERE layer = 'ROOT_ENDO' AND target_part = 'WHOLE';
UPDATE odontogram_entries SET target_part = 'ROOT_ALL' WHERE layer = 'IMPLANT' AND target_part = 'WHOLE';
UPDATE odontogram_entries SET target_part = COALESCE(surface, 'WHOLE')
 WHERE layer = 'CORONAL_FACE';

CREATE INDEX IF NOT EXISTS idx_odontogram_patient_phase ON odontogram_entries (patient_id, phase, is_current);
CREATE INDEX IF NOT EXISTS idx_odontogram_layer ON odontogram_entries (patient_id, tooth_code, phase, layer);
CREATE INDEX IF NOT EXISTS idx_odontogram_evolution ON odontogram_entries (source_evolution_id);

-- Congelamento do odontograma inicial: depois de congelado, novas linhas INITIAL
-- so podem entrar como ADDENDUM auditado; os registros originais permanecem.
CREATE TABLE IF NOT EXISTS odontogram_freezes (
    patient_id      TEXT PRIMARY KEY REFERENCES patients (id) ON DELETE CASCADE,
    frozen_at       TEXT NOT NULL,
    frozen_by       TEXT REFERENCES users (id) ON DELETE SET NULL,
    frozen_by_name  TEXT,
    content_sha256  TEXT NOT NULL,
    snapshot_json   TEXT NOT NULL
);

CREATE TRIGGER IF NOT EXISTS trg_odontogram_entries_no_delete
BEFORE DELETE ON odontogram_entries
BEGIN
    SELECT RAISE(ABORT, 'odontogram_entries: exclusao proibida; use adendo ou novo registro');
END;

CREATE TRIGGER IF NOT EXISTS trg_odontogram_entries_immutable_content
BEFORE UPDATE ON odontogram_entries
WHEN NEW.patient_id IS NOT OLD.patient_id
  OR NEW.dentition IS NOT OLD.dentition
  OR NEW.scope IS NOT OLD.scope
  OR NEW.tooth_code IS NOT OLD.tooth_code
  OR NEW.region_code IS NOT OLD.region_code
  OR NEW.surface IS NOT OLD.surface
  OR NEW.condition IS NOT OLD.condition
  OR NEW.notes IS NOT OLD.notes
  OR NEW.recorded_by IS NOT OLD.recorded_by
  OR NEW.recorded_at IS NOT OLD.recorded_at
  OR NEW.phase IS NOT OLD.phase
  OR NEW.layer IS NOT OLD.layer
  OR NEW.target_part IS NOT OLD.target_part
  OR NEW.material IS NOT OLD.material
  OR NEW.implant_state IS NOT OLD.implant_state
  OR NEW.origin IS NOT OLD.origin
  OR NEW.metadata_json IS NOT OLD.metadata_json
  OR NEW.source_budget_item_id IS NOT OLD.source_budget_item_id
  OR NEW.source_evolution_id IS NOT OLD.source_evolution_id
  OR NEW.entry_kind IS NOT OLD.entry_kind
  OR NEW.amends_entry_id IS NOT OLD.amends_entry_id
  OR NEW.reason IS NOT OLD.reason
BEGIN
    SELECT RAISE(ABORT, 'odontogram_entries: conteudo clinico imutavel; crie um adendo');
END;

CREATE TRIGGER IF NOT EXISTS trg_odontogram_initial_frozen
BEFORE INSERT ON odontogram_entries
WHEN NEW.phase = 'INITIAL'
  AND NEW.entry_kind <> 'ADDENDUM'
  AND EXISTS (SELECT 1 FROM odontogram_freezes WHERE patient_id = NEW.patient_id)
BEGIN
    SELECT RAISE(ABORT, 'odontograma inicial congelado; registre um adendo auditado');
END;

CREATE TABLE IF NOT EXISTS odontogram_descriptive (
    patient_id      TEXT PRIMARY KEY REFERENCES patients (id) ON DELETE CASCADE,
    text            TEXT NOT NULL,
    updated_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    updated_at      TEXT NOT NULL
);