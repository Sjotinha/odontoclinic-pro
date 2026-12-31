-- OdontoClinic Pro - migracao 0008 (Fase 8: prontuario conforme Manual CFO)
-- Amplia identificacao PF/PJ/EPAO+RT, ficha do paciente, anamnese, exame fisico,
-- diagnostico e evolucao bilateral. Campos extras ficam em JSON versionado.

ALTER TABLE clinic_settings ADD COLUMN entity_type TEXT NOT NULL DEFAULT 'PJ'
    CHECK (entity_type IN ('PF', 'PJ'));
ALTER TABLE clinic_settings ADD COLUMN professional_name TEXT;
ALTER TABLE clinic_settings ADD COLUMN professional_cro_numero TEXT;
ALTER TABLE clinic_settings ADD COLUMN professional_cro_uf TEXT;
ALTER TABLE clinic_settings ADD COLUMN epao_cro_registration TEXT;
ALTER TABLE clinic_settings ADD COLUMN cnes TEXT;
ALTER TABLE clinic_settings ADD COLUMN rt_name TEXT;
ALTER TABLE clinic_settings ADD COLUMN rt_cro_numero TEXT;
ALTER TABLE clinic_settings ADD COLUMN rt_cro_uf TEXT;
ALTER TABLE clinic_settings ADD COLUMN cfo_json TEXT NOT NULL DEFAULT '{}';

ALTER TABLE dentists ADD COLUMN especialidades_registradas TEXT;

ALTER TABLE patients ADD COLUMN nome_social TEXT;
ALTER TABLE patients ADD COLUMN cfo_json TEXT NOT NULL DEFAULT '{}';

ALTER TABLE anamnesis_records ADD COLUMN mode TEXT NOT NULL DEFAULT 'COMPLETE'
    CHECK (mode IN ('COMPLETE', 'SUMMARY'));
ALTER TABLE anamnesis_records ADD COLUMN blocks_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE anamnesis_records ADD COLUMN inventory_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE anamnesis_records ADD COLUMN declaration_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE anamnesis_records ADD COLUMN signature_meta_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE anamnesis_records ADD COLUMN prefilled_by_patient INTEGER NOT NULL DEFAULT 0
    CHECK (prefilled_by_patient IN (0, 1));

CREATE TABLE IF NOT EXISTS physical_exams (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    dentist_id              TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    exam_date               TEXT NOT NULL,
    biotype                 TEXT,
    heart_rate_bpm          INTEGER CHECK (heart_rate_bpm IS NULL OR (heart_rate_bpm BETWEEN 20 AND 260)),
    blood_pressure          TEXT,
    ambulation              TEXT,
    emotional_state         TEXT,
    facial_symmetry         TEXT,
    lymph_nodes             TEXT,
    extraoral               TEXT,
    intraoral               TEXT,
    occlusion_angle         TEXT,
    anterior_guidance       TEXT,
    laterality              TEXT,
    occlusal_interferences  TEXT,
    dtm                      TEXT,
    diagnosis                TEXT NOT NULL DEFAULT '',
    notes                    TEXT,
    cfo_json                TEXT NOT NULL DEFAULT '{}',
    created_by              TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at              TEXT NOT NULL,
    updated_at              TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_physical_exams_patient ON physical_exams (patient_id, exam_date);

CREATE TABLE IF NOT EXISTS clinical_diagnoses (
    id                      TEXT PRIMARY KEY,
    patient_id              TEXT NOT NULL REFERENCES patients (id),
    physical_exam_id        TEXT REFERENCES physical_exams (id) ON DELETE SET NULL,
    dentist_id              TEXT REFERENCES dentists (id) ON DELETE SET NULL,
    description             TEXT NOT NULL,
    cid                     TEXT,
    suspected_lesion        INTEGER NOT NULL DEFAULT 0 CHECK (suspected_lesion IN (0, 1)),
    referral_required       INTEGER NOT NULL DEFAULT 0 CHECK (referral_required IN (0, 1)),
    created_by              TEXT REFERENCES users (id) ON DELETE SET NULL,
    created_at              TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_clinical_diagnoses_patient ON clinical_diagnoses (patient_id, created_at);

ALTER TABLE clinical_evolutions ADD COLUMN tooth_region TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN procedures_performed TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN intercurrences TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN guidance TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN exams_requested TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN justified_absence INTEGER NOT NULL DEFAULT 0
    CHECK (justified_absence IN (0, 1));
ALTER TABLE clinical_evolutions ADD COLUMN unjustified_absence INTEGER NOT NULL DEFAULT 0
    CHECK (unjustified_absence IN (0, 1));
ALTER TABLE clinical_evolutions ADD COLUMN patient_signature_mode TEXT NOT NULL DEFAULT 'NONE'
    CHECK (patient_signature_mode IN ('NONE', 'PAPER', 'SCREEN'));
ALTER TABLE clinical_evolutions ADD COLUMN patient_signature_data TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN patient_signer_type TEXT NOT NULL DEFAULT 'PATIENT'
    CHECK (patient_signer_type IN ('PATIENT', 'RESPONSIBLE', 'PATIENT_RESPONSIBLE', 'A_ROGO'));
ALTER TABLE clinical_evolutions ADD COLUMN assistant_visto TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN retification_reason TEXT;
ALTER TABLE clinical_evolutions ADD COLUMN cfo_json TEXT NOT NULL DEFAULT '{}';

CREATE INDEX IF NOT EXISTS idx_evolutions_parent ON clinical_evolutions (parent_evolution_id);
