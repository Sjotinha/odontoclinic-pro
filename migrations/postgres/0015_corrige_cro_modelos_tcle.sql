-- OdontoClinic Pro - migracao 0015 (PostgreSQL, espelho da versao SQLite)
-- Corrige a duplicidade "CRO {{cro}}" nos modelos padrao de TCLE; preserva
-- modelos editados pelo usuario.

UPDATE document_templates
SET body_template = replace(body_template, '(CRO {{cro}})', '({{cro}})'),
    updated_at = to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
WHERE id IN ('00000000-0000-4000-8000-000000003002', '00000000-0000-4000-8000-000000003003')
  AND updated_at = created_at
  AND body_template LIKE '%(CRO {{cro}})%';
