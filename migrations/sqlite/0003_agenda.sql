-- OdontoClinic Pro — migração 0003 (agenda interativa)
-- Convenções: UUID em TEXT, timestamps UTC ISO-8601 em TEXT, dinheiro em centavos (INTEGER).
-- A grade de expediente/intervalo continua em clinic_settings.agenda_json (America/Sao_Paulo).

-- ---------------------------------------------------------------------------
-- Agendamentos: vínculo com cadeira/procedimento, encaixe e cancelamento
-- ---------------------------------------------------------------------------
ALTER TABLE appointments ADD COLUMN chair_id TEXT REFERENCES chairs (id) ON DELETE SET NULL;
ALTER TABLE appointments ADD COLUMN procedure_id TEXT REFERENCES procedures (id) ON DELETE SET NULL;
ALTER TABLE appointments ADD COLUMN fit_in INTEGER NOT NULL DEFAULT 0 CHECK (fit_in IN (0, 1));
ALTER TABLE appointments ADD COLUMN cancel_reason TEXT;

CREATE INDEX idx_appointments_chair_start ON appointments (chair_id, start_at);
CREATE INDEX idx_appointments_status_start ON appointments (status, start_at);
CREATE INDEX idx_appointments_patient_start ON appointments (patient_id, start_at);

-- ---------------------------------------------------------------------------
-- Histórico de agendamento (append-only)
-- ---------------------------------------------------------------------------
CREATE TABLE appointment_history (
    id              TEXT PRIMARY KEY,
    appointment_id  TEXT NOT NULL REFERENCES appointments (id) ON DELETE CASCADE,
    action          TEXT NOT NULL CHECK (action IN (
                        'CREATED', 'UPDATED', 'RESCHEDULED', 'STATUS_CHANGED', 'CANCELLED')),
    from_status     TEXT,
    to_status       TEXT,
    summary         TEXT NOT NULL,
    changed_by      TEXT REFERENCES users (id) ON DELETE SET NULL,
    changed_by_name TEXT,
    created_at      TEXT NOT NULL
);
CREATE INDEX idx_appointment_history_appointment ON appointment_history (appointment_id, created_at);

CREATE TRIGGER trg_appointment_history_no_update
BEFORE UPDATE ON appointment_history
BEGIN
    SELECT RAISE(ABORT, 'Histórico de agendamento é somente leitura');
END;

CREATE TRIGGER trg_appointment_history_no_delete
BEFORE DELETE ON appointment_history
BEGIN
    SELECT RAISE(ABORT, 'Histórico de agendamento é somente leitura');
END;

-- ---------------------------------------------------------------------------
-- Bloqueios de agenda: alvo opcional por dentista e/ou cadeira
-- (ambos nulos = clínica inteira; dentista nulo + cadeira = cadeira específica)
-- ---------------------------------------------------------------------------
ALTER TABLE schedule_blocks ADD COLUMN chair_id TEXT REFERENCES chairs (id) ON DELETE SET NULL;
ALTER TABLE schedule_blocks ADD COLUMN notes TEXT;
ALTER TABLE schedule_blocks ADD COLUMN updated_at TEXT NOT NULL DEFAULT '';
UPDATE schedule_blocks SET updated_at = created_at WHERE updated_at = '';
UPDATE schedule_blocks SET recurrence = 'NONE' WHERE recurrence IS NULL OR trim(recurrence) = '';

CREATE INDEX idx_schedule_blocks_dentist_range ON schedule_blocks (dentist_id, start_at, end_at);
CREATE INDEX idx_schedule_blocks_chair_range ON schedule_blocks (chair_id, start_at, end_at);
