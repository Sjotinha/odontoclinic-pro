-- OdontoClinic Pro - espelho PostgreSQL da migracao 0008 (nao executado no runtime SQLite).
ALTER TABLE clinic_settings
    ADD COLUMN IF NOT EXISTS entity_type TEXT NOT NULL DEFAULT 'PJ' CHECK (entity_type IN ('PF', 'PJ')),
    ADD COLUMN IF NOT EXISTS professional_name TEXT,
    ADD COLUMN IF NOT EXISTS professional_cro_numero TEXT,
    ADD COLUMN IF NOT EXISTS professional_cro_uf TEXT,
    ADD COLUMN IF NOT EXISTS epao_cro_registration TEXT,
    ADD COLUMN IF NOT EXISTS cnes TEXT,
    ADD COLUMN IF NOT EXISTS rt_name TEXT,
    ADD COLUMN IF NOT EXISTS rt_cro_numero TEXT,
    ADD COLUMN IF NOT EXISTS rt_cro_uf TEXT,
    ADD COLUMN IF NOT EXISTS cfo_json JSONB NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE dentists ADD COLUMN IF NOT EXISTS especialidades_registradas TEXT;
ALTER TABLE patients
    ADD COLUMN IF NOT EXISTS nome_social TEXT,
    ADD COLUMN IF NOT EXISTS cfo_json JSONB NOT NULL DEFAULT '{}'::jsonb;
ALTER TABLE anamnesis_records
    ADD COLUMN IF NOT EXISTS mode TEXT NOT NULL DEFAULT 'COMPLETE' CHECK (mode IN ('COMPLETE', 'SUMMARY')),
    ADD COLUMN IF NOT EXISTS blocks_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS inventory_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS declaration_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS signature_meta_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS prefilled_by_patient BOOLEAN NOT NULL DEFAULT FALSE;

CREATE TABLE IF NOT EXISTS physical_exams (
    id UUID PRIMARY KEY,
    patient_id UUID NOT NULL REFERENCES patients (id),
    dentist_id UUID REFERENCES dentists (id) ON DELETE SET NULL,
    exam_date TIMESTAMPTZ NOT NULL,
    biotype TEXT,
    heart_rate_bpm INTEGER CHECK (heart_rate_bpm IS NULL OR heart_rate_bpm BETWEEN 20 AND 260),
    blood_pressure TEXT,
    ambulation TEXT,
    emotional_state TEXT,
    facial_symmetry TEXT,
    lymph_nodes TEXT,
    extraoral TEXT,
    intraoral TEXT,
    occlusion_angle TEXT,
    anterior_guidance TEXT,
    laterality TEXT,
    occlusal_interferences TEXT,
    dtm TEXT,
    diagnosis TEXT NOT NULL DEFAULT '',
    notes TEXT,
    cfo_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_physical_exams_patient ON physical_exams (patient_id, exam_date);

CREATE TABLE IF NOT EXISTS clinical_diagnoses (
    id UUID PRIMARY KEY,
    patient_id UUID NOT NULL REFERENCES patients (id),
    physical_exam_id UUID REFERENCES physical_exams (id) ON DELETE SET NULL,
    dentist_id UUID REFERENCES dentists (id) ON DELETE SET NULL,
    description TEXT NOT NULL,
    cid TEXT,
    suspected_lesion BOOLEAN NOT NULL DEFAULT FALSE,
    referral_required BOOLEAN NOT NULL DEFAULT FALSE,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_clinical_diagnoses_patient ON clinical_diagnoses (patient_id, created_at);

ALTER TABLE clinical_evolutions
    ADD COLUMN IF NOT EXISTS tooth_region TEXT,
    ADD COLUMN IF NOT EXISTS procedures_performed TEXT,
    ADD COLUMN IF NOT EXISTS intercurrences TEXT,
    ADD COLUMN IF NOT EXISTS guidance TEXT,
    ADD COLUMN IF NOT EXISTS exams_requested TEXT,
    ADD COLUMN IF NOT EXISTS justified_absence BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS unjustified_absence BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS patient_signature_mode TEXT NOT NULL DEFAULT 'NONE'
        CHECK (patient_signature_mode IN ('NONE', 'PAPER', 'SCREEN')),
    ADD COLUMN IF NOT EXISTS patient_signature_data TEXT,
    ADD COLUMN IF NOT EXISTS patient_signer_type TEXT NOT NULL DEFAULT 'PATIENT'
        CHECK (patient_signer_type IN ('PATIENT', 'RESPONSIBLE', 'PATIENT_RESPONSIBLE', 'A_ROGO')),
    ADD COLUMN IF NOT EXISTS assistant_visto TEXT,
    ADD COLUMN IF NOT EXISTS retification_reason TEXT,
    ADD COLUMN IF NOT EXISTS cfo_json JSONB NOT NULL DEFAULT '{}'::jsonb;
CREATE INDEX IF NOT EXISTS idx_evolutions_parent ON clinical_evolutions (parent_evolution_id);
