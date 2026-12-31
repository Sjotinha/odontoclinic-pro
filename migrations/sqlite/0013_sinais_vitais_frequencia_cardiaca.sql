-- Frequência cardíaca (bpm) na anamnese legada (campo opcional; 20 a 260 bpm).
-- Aditiva: registros antigos permanecem com NULL.

ALTER TABLE anamnesis_records ADD COLUMN heart_rate_bpm INTEGER;
