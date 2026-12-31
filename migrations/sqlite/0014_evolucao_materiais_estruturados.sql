-- Materiais utilizados na evolucao clinica em formato estruturado (JSON).
-- Aditiva: registros antigos permanecem com NULL e continuam usando materials_used.

ALTER TABLE clinical_evolutions ADD COLUMN materials_json TEXT;
