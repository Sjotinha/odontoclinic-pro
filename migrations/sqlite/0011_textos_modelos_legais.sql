-- Textos legais dos modelos padrão de documentos (atestado, declaração e
-- receituário de controle especial). Atualiza apenas modelos que ainda não
-- foram editados pelo usuário (updated_at = created_at); personalizações são
-- preservadas.

UPDATE document_templates
SET title = 'Receituário de controle especial',
    body_template = 'RECEITUÁRIO DE CONTROLE ESPECIAL

Paciente: {{paciente}}
CPF: {{cpf}}
Endereço: {{endereco}}

Prescrição:

{{medicamentos}}

Orientações:
{{orientacoes}}

{{clinica}}
{{data}}',
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
WHERE id = '00000000-0000-4000-8000-000000003005'
  AND updated_at = created_at;

UPDATE document_templates
SET body_template = 'Atesto que {{paciente}}, portador(a) do CPF {{cpf}}, esteve sob meus cuidados profissionais nesta data, necessitando de afastamento de suas atividades laborais ou escolares por {{afastamento}}.

CID: {{cid}}

{{clinica}}, {{data_extenso}}.',
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
WHERE id = '00000000-0000-4000-8000-000000003006'
  AND updated_at = created_at;

UPDATE document_templates
SET body_template = 'Declaro que {{paciente}}, portador(a) do CPF {{cpf}}, compareceu a esta clínica em {{data}}, às {{hora}}, para atendimento odontológico.

{{clinica}}',
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
WHERE id = '00000000-0000-4000-8000-000000003007'
  AND updated_at = created_at;
