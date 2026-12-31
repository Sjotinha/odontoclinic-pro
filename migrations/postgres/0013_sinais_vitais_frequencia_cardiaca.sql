-- OdontoClinic Pro - migracao 0013 (PostgreSQL, espelho da versao SQLite)
-- Frequencia cardiaca (bpm) na anamnese legada (campo opcional; 20 a 260 bpm).
-- Aditiva: registros antigos permanecem com NULL.

ALTER TABLE anamnesis_records ADD COLUMN IF NOT EXISTS heart_rate_bpm INTEGER;
