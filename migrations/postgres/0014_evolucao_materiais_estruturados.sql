-- OdontoClinic Pro - migracao 0014 (PostgreSQL, espelho da versao SQLite)
-- Materiais utilizados na evolucao clinica em formato estruturado (JSON).
-- Aditiva: registros antigos permanecem com NULL e continuam usando materials_used.

ALTER TABLE clinical_evolutions ADD COLUMN IF NOT EXISTS materials_json TEXT;
