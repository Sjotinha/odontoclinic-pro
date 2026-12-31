-- Fase 5: sementes técnicas de modelos de documento e de WhatsApp.
-- Modelos são apenas sugestões iniciais, sujeitas a revisão profissional e editáveis pelo administrador.

CREATE INDEX IF NOT EXISTS idx_issued_documents_category ON issued_documents (category, issued_at);
CREATE INDEX IF NOT EXISTS idx_issued_documents_issued_at ON issued_documents (issued_at);

INSERT INTO document_templates (id, category, title, specialty, body_template, requires_signature, is_default, active, created_at, updated_at) VALUES
(
    '00000000-0000-4000-8000-000000003001',
    'POST_OP',
    'Orientações de pós-operatório',
    'Cirurgia',
    'Paciente: {{paciente}}

Procedimento realizado: {{procedimento}}

Orientações:
{{orientacoes}}

Recomendações gerais:
- Siga rigorosamente as orientações acima e as prescrições recebidas.
- Em caso de dor intensa, sangramento persistente, febre ou reação alérgica, procure atendimento imediatamente.
- Compareça ao retorno na data combinada para avaliação.

{{clinica}}
{{data}}',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003002',
    'CONSENT_GENERAL',
    'Termo de consentimento livre e esclarecido',
    'Geral',
    'Eu, {{paciente}}, portador(a) do CPF {{cpf}}, declaro que fui informado(a) pela equipe da {{clinica}}, pelo(a) profissional {{dentista}} (CRO {{cro}}), sobre o meu quadro clínico, os procedimentos indicados, seus benefícios, riscos e alternativas de tratamento.

Procedimento(s): {{procedimento}}
Dentes envolvidos: {{dentes}}

Estou ciente de que a odontologia não apresenta garantia absoluta de resultados e de que podem ocorrer intercorrências, sendo as mais frequentes: dor, edema, sangramento, infecção, alteração de sensibilidade e necessidade de tratamentos complementares.

Declaro que tive a oportunidade de esclarecer dúvidas e que autorizo a realização do(s) procedimento(s) indicado(s), estando ciente das orientações fornecidas por escrito.',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003003',
    'CONSENT_SPECIFIC',
    'Termo de consentimento específico',
    'Cirurgia',
    'Paciente: {{paciente}} — CPF {{cpf}}

Procedimento: {{procedimento}}
Local/dentes: {{dentes}}

Descrição e riscos específicos:
{{conteudo}}

Orientações adicionais:
{{orientacoes}}

Declaro que compreendi as informações acima, os riscos específicos e as alternativas de tratamento, e que autorizo a realização do procedimento pelo(a) profissional {{dentista}} (CRO {{cro}}).',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003004',
    'PRESCRIPTION',
    'Receituário',
    NULL,
    'Paciente: {{paciente}}
CPF: {{cpf}} — Nascimento: {{nascimento}}

Uso oral:

{{medicamentos}}

Orientações:
{{orientacoes}}

{{clinica}}
{{data}}',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003005',
    'PRESCRIPTION_CONTROLLED',
    'Receituário de controle especial',
    NULL,
    'RECEITUÁRIO DE CONTROLE ESPECIAL — 2ª via

Paciente: {{paciente}}
CPF: {{cpf}}
Endereço: {{endereco}}

Prescrição:

{{medicamentos}}

Orientações:
{{orientacoes}}

{{clinica}}
{{data}}',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003006',
    'CERTIFICATE',
    'Atestado odontológico',
    NULL,
    'Atesto, para os devidos fins, que {{paciente}}, portador(a) do CPF {{cpf}}, esteve sob meus cuidados profissionais nesta data, necessitando de afastamento de suas atividades laborais ou escolares por {{afastamento}}.

CID (opcional): {{cid}}

{{clinica}}, {{data_extenso}}.',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003007',
    'DECLARATION',
    'Declaração de comparecimento',
    NULL,
    'Declaro, para os devidos fins, que {{paciente}}, portador(a) do CPF {{cpf}}, compareceu a esta clínica em {{data}}, às {{hora}}, para atendimento odontológico.

{{clinica}}',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003008',
    'EXAM_ORDER',
    'Pedido de exames',
    'Diagnóstico',
    'Paciente: {{paciente}} — CPF {{cpf}}

Solicito a realização dos seguintes exames:
{{conteudo}}

Hipótese diagnóstica: {{diagnostico}}
CID: {{cid}}

Orientações:
{{orientacoes}}

{{clinica}}
{{data}}',
    1, 1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
);

INSERT INTO whatsapp_templates (id, category, title, body_template, active, sort_order, created_at, updated_at) VALUES
(
    '00000000-0000-4000-8000-000000003101',
    'CONFIRMACAO',
    'Confirmação de consulta',
    'Olá, {{paciente}}! Sua consulta na {{clinica}} está agendada para {{data}} às {{hora}}. Confirme sua presença respondendo esta mensagem. {{dentista}}',
    1, 1,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003102',
    'LEMBRETE',
    'Lembrete de consulta',
    'Olá, {{paciente}}! Passando para lembrar da sua consulta na {{clinica}} em {{data}} às {{hora}}. Até breve!',
    1, 2,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003103',
    'REAGENDAMENTO',
    'Reagendamento de consulta',
    'Olá, {{paciente}}! Precisamos reagendar sua consulta na {{clinica}}. Por favor, responda esta mensagem para escolhermos um novo horário.',
    1, 3,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003104',
    'ORCAMENTO',
    'Acompanhamento de orçamento',
    'Olá, {{paciente}}! Seu orçamento está disponível para avaliação na {{clinica}}. Qualquer dúvida, estamos à disposição. {{dentista}}',
    1, 4,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003105',
    'POS_OPERATORIO',
    'Acompanhamento pós-operatório',
    'Olá, {{paciente}}! Como você está após o procedimento ({{procedimento}})? Siga as orientações e, em caso de dúvidas ou desconforto, fale conosco. {{clinica}}',
    1, 5,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
),
(
    '00000000-0000-4000-8000-000000003106',
    'GERAL',
    'Mensagem geral',
    'Olá, {{paciente}}! Entramos em contato da {{clinica}}. Como podemos ajudar?',
    1, 6,
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
    strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
);
