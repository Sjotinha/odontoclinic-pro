-- Corrige a duplicidade "CRO {{cro}}" nos modelos padrao de TCLE (o marcador
-- {{cro}} ja inclui a sigla do conselho, ex.: CRO-SP 12345). Atualiza apenas
-- modelos que ainda nao foram editados pelo usuario (updated_at = created_at).

UPDATE document_templates
SET body_template = replace(body_template, '(CRO {{cro}})', '({{cro}})'),
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
WHERE id IN ('00000000-0000-4000-8000-000000003002', '00000000-0000-4000-8000-000000003003')
  AND updated_at = created_at
  AND body_template LIKE '%(CRO {{cro}})%';
