# Auditoria e Melhorias — OdontoClinic Pro

> Registro vivo da auditoria por módulo sob as perspectivas **Dentista**, **Recepcionista** e **Técnico/QA**.
> Regra: cada achado recebe ID, módulo, perspectiva, severidade, problema, ação/correção e status.
> Alterações estruturais ou decisões de negócio ambíguas permanecem como **Proposta** para decisão do usuário.

## Resumo executivo

- **Lote 1 (Prontuário/Alertas/Nome social/Rascunhos/Autossave)** — implementado e validado.
- **Lote 2 (Documentos/CFO — P0/P1/P2)** — implementado e validado (Lotes 5 e 8: Notificação B em 2 vias, catálogo de medicamentos, validações de atestado/TCLE, prévia real de PDF, filtros de emitidos, sanitização WinAnsi/quebra de linha, cópia auditada com finalidade LGPD).
- **Lote 3 (Recepção/Agenda/RBAC/Financeiro)** — implementado e validado (Lotes 7 e 9: RBAC dedicado de estorno/cancelamento/sangria, confirmação de WhatsApp auditada, filtros/faltas na agenda, desconto no balcão, caixa operador, aniversariantes/pendências/ações rápidas, nome social, acessibilidade e mensagens PT-BR).
- **Lote 4 (Clínico/Orçamentos/CFO)** — implementado e validado (Lotes 6 e 9: faces MOD, PA/FC com alertas, alergias seletivas, `allSettled`, trilha do dentista por pacientes vinculados, orçamentos/parcelas/concorrência, evolução vinculada à agenda e signatário por capacidade, perfil Técnico/QA e diagnósticos). “Materiais estruturados” da evolução permanece como proposta (exige decisão de schema).
- **Lotes 5–10** — executados em 2026-12-30: Documentos/PDFs/CFO/LGPD, Clínico, Recepção/Agenda/Financeiro/Caixa, Catálogo de medicamentos, Perfil Técnico/QA e RBAC, Acessibilidade/UX/documentação.
- Validação global: `tsc --noEmit`, `vitest`, Vite build, `cargo check --workspace --all-targets`, `cargo test --workspace` e `clippy --workspace --all-targets -- -D warnings` (ver `docs/PROGRESS.md`).

## Legenda de status

- **Concluído** — corrigido e coberto por teste/validação.
- **Parcial** — correção segura aplicada; parte depende de decisão de negócio ou refatoração maior.
- **Proposta** — decisão de negócio/estrutural pendente de aprovação do usuário.
- **Pendente** — reproduzido e ainda não corrigido.

---

## Lote 1 — Prontuário, alertas, nome social, rascunhos e autossave

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L1-01 | Prontuário | Dentista | P1 | Alertas críticos não ficavam sempre visíveis ao trocar de aba | Barra fixa vermelha de alertas críticos no topo do prontuário em todas as abas | Concluído |
| L1-02 | Cadastro/Prontuário | Dentista/Recepção | P1 | Nome social não era exposto em DTOs, busca, cadastro e ficha | Coluna `nome_social` propagada em `PatientInput`/`PatientDto`/`PatientSummaryDto`, SQL, validações, `PatientsPage` e cabeçalho clínico | Concluído |
| L1-03 | Prontuário | Dentista | P1 | Idade/capacidade civil, contato de emergência e último atendimento dispersos | Cabeçalho clínico com capacidade civil, contato de emergência e último atendimento | Concluído |
| L1-04 | Prontuário | Dentista | P2 | Falta de atalhos rápidos para evolução, prescrição, atestado, orçamento, TCLE e encaminhamento | Atalhos no cabeçalho abrindo abas/ações (`requestedAction`/`requestedAnnex`) | Concluído |
| L1-05 | Exame clínico | Dentista | P1 | PA/FC sem validação e alterações sem destaque | Validação de PA/FC e destaque de alterações em `PhysicalExamTab` | Concluído |
| L1-06 | Rascunhos | Técnico/QA | P1 | Perda de dados ao desservir tela/bloqueio | `useDraft`/`useDraftSnapshot` em `sessionStorage` (`ocp.draft.v1:*`), registro de formulários sujos, aviso de navegação e limpeza ao salvar/descartar | Concluído |
| L1-07 | Bloqueio de sessão | Técnico/QA | P1 | Bloqueio automático sem aviso prévio | Aviso flutuante em ≤30 s com contagem regressiva e "Continuar sessão" (`api.touch`) | Concluído |
| L1-08 | Anamnese/Exame/Diagnóstico/Anexos | Dentista | P1 | Rascunhos clínicos perdidos ao fechar editor | `DraftBanner` e rascunho por chave em `AnamnesisCfoForm`, `EvolutionsTab`, `PhysicalExamTab`, `ClinicalDiagnosisTab`, `CfoAnnexesTab` | Concluído |

## Lote 2 — Documentos, PDFs e CFO

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L2-01 | CFO/Receita | Dentista | P0 | `issue_cfo_annex` não verificava alergia ativa nem imprimia alerta em `PRESCRIPTION` | `allergy_acknowledged` em `CfoAnnexIssueInput`; backend bloqueia prescrição sem ciência, imprime callout de alerta no PDF e registra metadados; UI exige checkbox | Concluído |
| L2-02 | CFO/Assinaturas | Dentista/Técnico | P0 | Assinaturas `SCREEN` não eram embutidas em CONTRACT, IMAGE_AUTHORIZATION, REFERRAL, COMPLEMENTARY_EXAMS e IMAGING | `write_*` passam a receber `AnnexSign`; assinatura/imagem do paciente e profissional aplicadas; testemunhas vazias ignoradas | Concluído |
| L2-03 | CFO/Emissão final | Técnico/QA | P0 | Emissão final com `signed_mode="NONE"` permitida | Backend exige assinatura em papel ou tela para qualquer anexo CFO; opção removida da UI (`SIGNED_MODE_OPTIONS`) | Concluído |
| L2-04 | Documentos/PDF | Técnico/QA | P1 | `REVIEW_NOTICE` ("sujeito a revisão profissional") impresso em todo PDF final | Nota removida dos rodapés de documentos e anexos CFO; teste atualizado para garantir ausência | Concluído |
| L2-05 | Documentos/CFO | Dentista | P1 | "Local e data" com `______` e cidade descartada | Cidade do `endereco_json` da clínica (ou `place` do payload) usada quando disponível; sublinhado apenas como fallback real | Concluído |
| L2-06 | Documentos/CFO | Técnico/QA | P1 | Emissão sem validar CRO do responsável | Backend valida CRO em anexos CFO assinados e em documentos assinados do módulo Documentos | Concluído |
| L2-07 | LGPD/Auditoria | Técnico/QA | P1 | Visualização/PDF de documentos emitidos e anexos CFO sem log de acesso ao paciente | `log_patient_access` em `get_cfo_annex`, `get_issued_document` e `document_pdf` (VIEW) | Concluído |
| L2-08 | CFO/PDF | Dentista | P1 | Cabeçalho de anexos CFO sem dados da clínica (RT, EPAO, CNES) | Cabeçalho de anexos inclui RT (com CRO), EPAO e CNES quando cadastrados | Concluído |
| L2-09 | Documentos/PDF | Técnico/QA | P1 | CPF da clínica (PF) era rotulado como "CNPJ" | `clinic_pdf_subtitle` formata CPF (11 dígitos) como `CPF`, CNPJ (14) como `CNPJ` | Concluído |
| L2-10 | Notificação B / 2 vias | Dentista/Recepção | P1 | Receituário de controle especial sem Notificação B e "2ª via" fixa em via única | Notificação B em 2 vias para receituário de controle especial, com layout próprio e recibo/2ª via somente onde aplicável; modelo sem textão de “2ª via” em via única | Concluído |
| L2-11 | Catálogo de medicamentos | Dentista | P2 | Sem catálogo/busca de medicamentos nem extenso de receita | Catálogo local editável (migração 0010, CRUD e aba Medicamentos) integrado ao receituário/CFO; extenso da receita, apresentação e endereço obrigatório conforme tipo de receita | Concluído |
| L2-12 | Atestado/Declaração | Dentista | P2 | Atestado sem extenso, coerência de finalidade e CID obrigatório; modelos com "para os devidos fins" e CID vazio | Atestado de afastamento exige CID e extenso; declaração sem CID; texto “para os devidos fins” removido (migração 0011); validações no backend e na UI | Concluído |
| L2-13 | TCLE/Assinatura | Dentista/Técnico | P2 | TCLE imprime textos padrão quando vazio; "ciente" não capturado em `SCREEN` para atestado/recibo | TCLE específico exige descrição/riscos/orientações e nunca usa texto padrão; ciência explícita na assinatura de tela registrada em metadados | Concluído |
| L2-14 | PDF/Impressão | Técnico/QA | P2 | Fallbacks `____`, sinais/acentos WinAnsi viram `?`, truncamento em 236pt e espaços colapsados | Sanitização WinAnsi/ligaduras, fallbacks tipográficos, `wrap_text` respeitando recuo/espaços e largura variável; testes unitários de sanitização/wrap | Concluído |
| L2-15 | Cópias PDF em disco | Técnico/QA | P2 | Cópia salva em pasta em texto claro fora do banco | Mantida a cópia em `data/documents`, mas agora exige finalidade (LGPD), confirmação explícita na UI e auditoria `EXPORT_PDF` com finalidade/caminho/“fora do banco criptografado” | Concluído |
| L2-16 | Prévia de PDF | Dentista | P2 | Sem prévia real antes de emitir | `preview_document_pdf` renderiza o PDF real com marca “PRÉVIA” sem persistir emissão; botão “Prévia em PDF” no emitir | Concluído |
| L2-17 | Filtros de emitidos | Recepção | P2 | Filtros/rótulos de documentos emitidos incompletos | Filtros por paciente, categoria, período (`date_from`/`date_to`) e situação de assinatura (`signed_mode`), com validação de datas e rótulos PT-BR | Concluído |
| L2-18 | Observação editorial no odontograma | Dentista | P2 | Texto editorial duplicado no PDF do odontograma | Texto reduzido para registro clínico elaborado pelo cirurgião-dentista | Concluído |

## Lote 3 — Recepção, Agenda, Financeiro e RBAC

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L3-01 | Agenda | Recepção | P1 | Reagendar/redimensionar mantinha status `CONFIRMADO` | Salvamento de agendamento existente com mudança de horário/duração/dentista/cadeira volta para `AGENDADO` e registra histórico de status | Concluído |
| L3-02 | Agenda/Status | Técnico/QA | P1 | Transições de status validadas só no frontend | Backend valida máquina de estados `AGENDADO → CONFIRMADO → AGUARDANDO → EM_ATENDIMENTO → CONCLUIDO/CANCELADO` e reabertura de `FALTOU` | Concluído |
| L3-03 | RBAC/Prontuário | Recepção | P1 | Recepção visualizava e abria "Prontuário" (abria em Anexos CFO) | Menu clínico, atalhos e abas passam a exigir `patients.view_clinical`; recepção mantém apenas agenda/cadastro/financeiro | Concluído |
| L3-04 | RBAC/Alertas | Recepção | P1 | `get_patient` retornava todos os alertas clínicos | Backend filtra alertas: acesso clínico vê todos; recepção vê apenas alertas ativos críticos; VIEW auditado | Concluído |
| L3-05 | RBAC/CFO | Técnico/QA | P1 | Recepção podia gravar exame/diagnóstico/ficha CFO e listar/ler anexos CFO | Escritas clínicas exigem `patients.manage` + `patients.view_clinical`; anexos CFO exigem `documents.view` + `patients.view_clinical` | Concluído |
| L3-06 | Financeiro/Despesas | Recepção | P1 | Aba Despesas exposta à recepção | Aba e carga de despesas condicionadas a `financial.manage_expenses`; backend já restringe | Concluído |
| L3-07 | Financeiro/Estorno | Recepção | P1 | Recepção pode estornar pagamentos e cancelar recebíveis (`financial.manage_payments`) | Permissões dedicadas `financial.reverse` e `financial.cancel_receivable` (padrão Administrador, migração 0010); Recepção cria pagamentos, mas não estorna nem cancela recebíveis | Concluído |
| L3-08 | Ctrl+K | Recepção | P1 | Paleta sem busca de pacientes por nome/nome social/CPF/telefone | `Ctrl+K` carrega pacientes ativos (limite 2000) e inclui itens do grupo "Pacientes" com nome social, CPF, telefones, e-mail e alerta crítico; abre prontuário para perfil clínico ou ficha para recepção | Concluído |
| L3-09 | Cadastro | Recepção | P1 | Menor de idade sem responsável obrigatório; validações de CPF/data/telefone fracas | Backend exige nome e telefone do responsável para <18 anos; frontend valida dígitos de CPF, data real, futuro/idade e telefone | Concluído |
| L3-10 | Cadastro/Duplicidade | Recepção | P1 | Sem validação de CPF com dígitos verificadores e aviso de duplicidade | Backend valida CPF (dígitos verificadores) e duplicidade por CPF e por nome normalizado (caixa/acentos/espaços) + data de nascimento, excluindo o próprio registro; conflito exibido ao usuário; frontend valida CPF/documentos e `PatientsPage` já sinaliza documentos pendentes | Concluído |
| L3-11 | WhatsApp | Recepção | P2 | Envio de WhatsApp não marca `CONFIRMADO` nem audita | Ao copiar/abrir o link ou usar WhatsApp do paciente, a UI pergunta “Marcar consulta como confirmada?”; confirmação via `register_whatsapp_contact` muda o status e audita usuário/data/modelo; sem confirmação o status permanece manual | Concluído |
| L3-12 | Agenda/Filtros | Recepção | P2 | Sem filtro de status, busca por paciente e destaque de faltas consecutivas | Filtros de situação e busca sem acento na Agenda; `missed_streak` por paciente no DTO, badge/realce de faltas recorrentes na grade | Concluído |
| L3-13 | Nome social na agenda | Recepção | P2 | Agenda/DTOs/documentos ainda priorizam nome civil | `PatientRecord::display_name()`, SQL `COALESCE(nome_social, nome_completo)` em listagens/financeiro/documentos, DTOs de agenda/recibo e telas (Pacientes, Prontuário, Financeiro, Agenda) priorizam nome social mantendo nome civil como referência | Concluído |
| L3-14 | Balcão/Financeiro | Recepção | P2 | Pagamento lista todos os pacientes; sem desconto no balcão; totais calculados no cliente | Busca de paciente no pagamento; `financial.discount` (Administrador/Recepção) com desconto por pagamento e por alocação (`payments.discount_cents`/`payment_allocations.discount_cents`, migração 0012), rateio proporcional validado no backend, preview/totais conferidos no servidor, recibo mostra desconto/total quitado e estorno reverte ambos | Concluído |
| L3-15 | Caixa | Recepção | P2 | Caixa somente leitura para recepção; sem sangria/suprimento | `financial.cash_operator` (Recepção) para operar caixa; sangria e suprimento auditados (migração 0010) com permissão dedicada; fechamento/abertura continuam sob controle de permissões | Concluído |
| L3-16 | Cadastro/Ficha | Recepção | P2 | Sem aniversariantes, documentação pendente e ações rápidas na ficha | Painel “Aniversariantes do mês”, seção “Documentação do cadastro” com pendências e botão “Completar cadastro”; ações rápidas Agendar consulta, Financeiro e WhatsApp (com auditoria) | Concluído |
| L3-17 | UX/Diálogos | Técnico/QA | P2 | `window.confirm` e paleta sem focus trap | `ConfirmDialog` substitui confirmações nativas (rascunhos no Prontuário, navegação no Shell); `Modal` e `CommandPalette` com focus trap, foco inicial e restauração de foco | Concluído |
| L3-18 | Tabela de preço inativa | Recepção | P2 | Beco sem saída ao selecionar tabela inativa | Aviso com `Callout` e botão “Usar tabela padrão”; `aria-invalid` e hint no `Select` de tabela inativa | Concluído |
| L3-19 | Mensagens técnicas | Técnico/QA | P2 | Mensagens técnicas em inglês expostas ao usuário | `From<io::Error>`/`From<serde_json::Error>` com mensagem PT-BR e detalhe em `details`; `map_db_err` amigável; comando `blocking` genérico; `errorMessage` no IPC filtra textos técnicos/em inglês | Concluído |

## Lote 4 — Clínico, Odontograma, Orçamentos e CFO

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L4-01 | RBAC/Clínico | Técnico/QA | P0 | Recepção podia gravar exame clínico, diagnóstico e ficha CFO | Escritas passam a exigir `patients.manage` + `patients.view_clinical` (`require_clinical_editor`) | Concluído |
| L4-02 | Evolução | Dentista | P1 | `save_evolution` convertia PLANEJADO→EXECUTADO sem idempotência, duplicando executados | Detecta executados vigentes com `executed_from_planned_entry_id`; segunda conversão retorna `CONFLICT` preservando o planejado | Concluído |
| L4-03 | Odontograma | Dentista | P1 | Ferramenta "Dente" era ignorada quando havia face/raiz selecionada no clique | `defaultDrawerForm` prioriza ferramenta `TOOTH`/`ROOT` sobre a seleção anatômica | Concluído |
| L4-04 | CFO/Textos | Dentista | P1 | Acentos corrompidos (`?`) em `lib/cfo.ts` (inventário/declaração) | Textos PT-BR corrigidos | Concluído |
| L4-05 | Orçamentos | Dentista | P1 | Aprovação pré-selecionava `APPROVED` para todos os itens | Itens iniciam como `DEFERRED`; profissional aprova explicitamente item por item | Concluído |
| L4-06 | Evolução/Arquivado | Técnico/QA | P1 | Backend permitia adendo/retificação em paciente arquivado | Correção exige paciente ativo | Concluído |
| L4-07 | Odontograma/CFO | Dentista | P2 | Condições `EXODONTIA` e `EXODONTIA_INDICADA` sem camada `PRESENCE` correta | `EXODONTIA` adicionada ao catálogo (50 condições), camada `PRESENCE` para exodontia/ausentes/raiz/inclusos; renderização e cor de exodontia realizada no SVG/PDF | Concluído |
| L4-08 | Odontograma/Restauração | Dentista | P2 | Restauração MOD podia virar faces múltiplas indevidas | Normalização de faces por condição/dente (`parse_item_surfaces`, faces MOD) e `apply_budget_targets` cobrindo aplicação de itens no odontograma | Concluído |
| L4-09 | Anamnese legada | Dentista | P2 | Anamnese legada sem política CFO/PA sem validação/auto-abertura | Validação de PA (formato/faixa) e FC (20–260 bpm, migração 0013) no backend e na UI; alertas visuais de PA/FC na anamnese legada e CFO; FC incluída em DTO/snapshot/PDF | Concluído |
| L4-10 | Alergias | Dentista | P2 | Sincronização desativava todos os alertas `source=ANAMNESE` | Sincronização seletiva: desativa apenas alertas `ALERGIA/CRITICO/ANAMNESE` que não constam mais na lista atual; alertas manuais preservados | Concluído |
| L4-11 | Anexos CFO | Técnico/QA | P2 | `Promise.all` em `CfoAnnexesTab` falha inteira se `patientRetention` for negado | Carregamentos separados com `Promise.allSettled` e fallback por seção | Concluído |
| L4-12 | Trilha de auditoria | Dentista | P2 | Trilha incompleta/inacessível ao dentista | Permissão `audit.view_own_patients` e `AuditRetentionTab` exibindo ao dentista apenas eventos de pacientes vinculados aos seus atendimentos | Concluído |
| L4-13 | Orçamentos/Itens | Dentista | P2 | Parcelas/apply item/validação de orçamento e corridas de carregamento | Parcelas e aplicação de itens revalidadas no backend; guardas de concorrência/carregamento no frontend; testes de aprovação/execução | Concluído |
| L4-14 | Evolução/Signatário | Dentista | P2 | Evolução sem vínculo com agenda/signatário por capacidade/materiais estruturados | Evolução vinculada ao agendamento; signatário validado por capacidade civil (inclui `A_ROGO`); materiais estruturados (`materials_json` aditivo, migração 0014, DTO `EvolutionMaterialDto`, editor na `EvolutionsTab`, validação backend, resumo em `materials_used` com compatibilidade legada e uso no CFO) | Concluído |
| L4-15 | Perfis | Técnico/QA | P2 | Ausência de perfil Técnico/QA e permissões finas | Perfil `Role::Tecnico` com `audit.view`, diagnósticos e backups sem dados clínicos; permissões finas de financeiro/medicamentos/auditoria; diagnósticos do sistema (`system_diagnostics`) e tela dedicada | Concluído |

---

## Lote 5 — Documentos, PDFs, CFO e LGPD

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L5-01 | Receituário/CFO | Dentista | P1 | Controle especial sem Notificação B nem regra de 2 vias | Modelo Notificação B em 2 vias; 2ª via somente quando aplicável; validações de campos obrigatórios | Concluído |
| L5-02 | Receituário | Dentista | P1 | Sem catálogo de medicamentos nem extenso de receita | Catálogo local editável (migração 0010 + gestão de medicamentos), seleção no receituário/CFO e extenso preenchido | Concluído |
| L5-03 | Atestado/Declaração/TCLE | Dentista | P1 | Modelos jurídicos com texto genérico e regras fracas | Atestado de afastamento exige CID/extenso; declaração sem CID; remoção de “para os devidos fins” (migração 0011); TCLE específico exige descrição/riscos/orientações e nunca usa texto padrão | Concluído |
| L5-04 | Documentos/PDF | Dentista | P1 | Emissão sem prévia real do PDF | `preview_document_pdf` (PDF real marcado “PRÉVIA”, sem persistir) e botão de prévia | Concluído |
| L5-05 | LGPD/Cópias | Técnico/QA | P1 | Cópia em disco sem consentimento/finalidade rastreável | `save_document_copy_audited` exige finalidade, confirmação explícita na UI e audita `EXPORT_PDF` com detalhes LGPD | Concluído |
| L5-06 | CFO/PDF | Técnico/QA | P2 | WinAnsi/quebras de linha/truncamento e acentos em PDFs | Sanitização WinAnsi/ligaduras, fallbacks tipográficos, `wrap_text` por largura real e testes unitários | Concluído |
| L5-07 | Emitidos | Recepção | P2 | Filtros de emitidos incompletos | Filtros por categoria, paciente, período e situação de assinatura com validação e rótulos PT-BR | Concluído |

## Lote 6 — Clínico, Odontograma e Orçamentos

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L6-01 | Anamnese | Dentista | P1 | PA sem validação e sem FC/alerta | PA/FC validadas no backend e UI; alertas clínicos; FC persistida (migração 0013) e impressa em narrativas/PDF | Concluído |
| L6-02 | Anamnese/Alergias | Dentista | P1 | Sincronização apagava alertas manuais | Apenas alertas `ALERGIA/CRITICO/ANAMNESE` ausentes da lista atual são desativados | Concluído |
| L6-03 | Odontograma | Dentista | P1 | Faces MOD e aplicação de itens de orçamento | Normalização de faces (`parse_item_surfaces`) e `apply_budget_targets` com testes | Concluído |
| L6-04 | Orçamentos | Dentista | P1 | Parcelas/aplicação/concorrência no carregamento | Validações e transações no backend; proteção de corridas no frontend | Concluído |
| L6-05 | Evolução | Dentista | P1 | Evolução sem agendamento e signatário sem regra de capacidade | Vínculo ao agendamento, signatário por capacidade civil (inclui `A_ROGO`); materiais estruturados permanecem proposta | Parcial |
| L6-06 | Anexos CFO | Técnico/QA | P2 | Falha única em `Promise.all` | `Promise.allSettled` com fallbacks independentes | Concluído |

## Lote 7 — Recepção, Agenda, Financeiro e Caixa

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L7-01 | Agenda | Recepção | P2 | Sem filtros de situação/busca/faltas | Filtros, contadores e `missed_streak` com destaque na grade | Concluído |
| L7-02 | WhatsApp | Recepção | P2 | Contato não confirmava consulta nem auditava | Pergunta de confirmação após copiar/abrir link; `register_whatsapp_contact` confirma e audita (usuário, data, modelo); status manual se não confirmar | Concluído |
| L7-03 | Cadastro/Ficha | Recepção | P2 | Sem aniversariantes, pendências e ações rápidas | Aniversariantes do mês, documentação pendente e atalhos Agendar/Financeiro/WhatsApp na ficha | Concluído |
| L7-04 | Nome social | Recepção | P2 | Nome civil prevalecia em listagens/financeiro/documentos | `display_name()`/`COALESCE` e uso do nome social em todas as telas/DTOs relevantes | Concluído |
| L7-05 | Financeiro/Balcão | Recepção | P2 | Pagamento listava todos e não tinha desconto | Busca de paciente, desconto por pagamento/alocação com `financial.discount`, rateio proporcional no backend, recibo com desconto/total quitado e estorno consistente | Concluído |
| L7-06 | Caixa | Recepção | P2 | Recepção sem operar caixa/sangria | `financial.cash_operator`; sangria/suprimento auditados; permissões dedicadas para estorno/cancelamento | Concluído |
| L7-07 | Cadastro | Recepção | P2 | Tabela de preço inativa sem saída | Aviso com botão “Usar tabela padrão” e estado acessível | Concluído |

## Lote 8 — Catálogo de medicamentos

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L8-01 | Medicamentos | Dentista/Recepção | P2 | Catálogo inexistente | Backend `medications` (CRUD, permissões `medications.view`/`medications.manage`, migração 0010), integração no receituário/CFO e aba `MedicationsTab` | Concluído |

## Lote 9 — Perfil Técnico/QA, RBAC e Diagnóstico

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L9-01 | RBAC | Técnico/QA | P1 | Sem perfil Técnico/QA nem permissões finas | `Role::Tecnico` com `audit.view`, diagnósticos/backups e sem dados clínicos; permissões dedicadas de financeiro/medicamentos/auditoria (migrações 0010/0011) | Concluído |
| L9-02 | Auditoria | Dentista | P2 | Dentista sem acesso à trilha dos próprios pacientes | `audit.view_own_patients` e trilha filtrada por vínculo na `AuditRetentionTab` | Concluído |
| L9-03 | Diagnóstico | Técnico/QA | P2 | Sem autodiagnóstico in-app | `SystemDiagnosticsDto`, `AppCore::system_diagnostics`, comando IPC e seção `DiagnosticsSection` | Concluído |

## Lote 10 — Acessibilidade, UX e documentação

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L10-01 | Diálogos | Técnico/QA | P2 | `window.confirm` e foco sem contenção em modais/paleta | `ConfirmDialog` (substitui confirmações nativas em Prontuário e Shell), `focus.ts`, focus trap/foco inicial/restauração em `Modal` e `CommandPalette` | Concluído |
| L10-02 | Mensagens/Erros | Técnico/QA | P2 | Erros técnicos/em inglês na UI | Conversões `io`/`serde_json` e `map_db_err` em PT-BR com detalhe em `details`; `errorMessage` filtra texto técnico no IPC; comando genérico amigável | Concluído |
| L10-03 | Documentação | Técnico/QA | P3 | Auditoria/progresso desatualizados | Registro dos lotes 5–10, decisões aprovadas e validações em `docs/AUDITORIA_E_MELHORIAS.md` e `docs/PROGRESS.md` | Concluído |

---

## Decisões de negócio aprovadas pelo usuário (2026-12-30)

1. **Estorno/cancelamento de recebíveis** — permissões dedicadas `financial.reverse` e `financial.cancel_receivable` (padrão Administrador); `financial.cash_operator` para a Recepção operar caixa, com sangria/suprimento auditados.
2. **Notificação B e duas vias** — Notificação B em 2 vias para receituário de controle especial.
3. **Catálogo de medicamentos** — catálogo local editável com princípio ativo, apresentação e extenso, integrado ao receituário.
4. **Cópias PDF em disco** — manter a cópia em `data/documents`, exigindo confirmação explícita de ciência LGPD/finalidade e auditoria da exportação.
5. **WhatsApp e confirmação** — perguntar “Marcar consulta como confirmada?” ao abrir/copiar a mensagem e auditar (usuário, data, modelo); status manual se não confirmar.
6. **Perfil Técnico/QA e trilha** — perfil `Tecnico` com auditoria, diagnósticos e backups sem dados clínicos; dentista acessa a trilha dos pacientes que atende.
7. **Caixa para recepção** — operador de caixa com sangria/suprimento auditados.
8. **Atestados/TCLE** — atestado de afastamento exige CID e extenso; declaração sem CID; remover “para os devidos fins”; TCLE específico exige descrição/riscos/orientações e nunca usa texto padrão.
9. **Materiais estruturados da evolução** — coluna aditiva `clinical_evolutions.materials_json` (NULL para legados), DTO `EvolutionMaterialDto { name, quantity, unit, notes }`, materiais em `EvolutionInput`/`EvolutionAddendumInput`/`EvolutionDto`; `materials_used` permanece texto e recebe resumo gerado (`Nome — qtd un (obs); ...`), combinado com complemento legado sem duplicar; validação backend 1–40 itens, nome ≤120, quantidade 1..=99999, unidade ≤20 (padrão `un`), observações ≤200.
10. **Duplicidade por nome e nascimento** — bloqueia cadastro/edição quando já existe paciente com nome equivalente (ignora caixa, acentos e espaços extras) e mesma `data_nascimento`, excluindo o próprio ID; CPF continua validado com dígitos verificadores e duplicidade.

## Lote 11 — Conferência visual dos PDFs e fechamento das pendências

| ID | Módulo | Perspectiva | Severidade | Problema | Ação/Correção | Status |
|---|---|---|---|---|---|---|
| L11-01 | Notificação B / 2 vias | Dentista/QA | P1 | Notificação de Receita B emitida com `two_copies` gerava 4 páginas (bloco de 2 vias repetido), duplicando as vias | Emissão de controle especial fixa exatamente 2 vias (1ª via — retenção pela farmácia; 2ª via — paciente), sem laço extra de cópias; `_issue.two_copies` = true; switch da UI travado em ligado com descrição própria; teste `cfo_controlled_prescription_emits_exactly_two_vias` (2 páginas, receita simples continua 1 página) | Concluído |
| L11-02 | PDF/Cabeçalho | Técnico/QA | P1 | Subtítulo longo do cabeçalho (CNPJ, endereço, contatos, profissional, RT, EPAO, CNES) era cortado na borda direita | `PdfBuilder::new_page` quebra o subtítulo com `wrap_text` na largura útil e desloca a linha de destaque e o topo do conteúdo | Concluído |
| L11-03 | Contrato CFO | Dentista/QA | P1 | Qualificação da CONTRATADA repetia o subtítulo inteiro da clínica (incluindo “Cirurgião-dentista” e contatos) como endereço | `format_clinic_address` (endereço apenas) usada no contrato | Concluído |
| L11-04 | TCLE específico | Dentista/QA | P2 | Numeração fixa das seções (1–8) pulava números quando algum campo opcional estava vazio | Numeração sequencial apenas das seções preenchidas | Concluído |
| L11-05 | Atestados/Declarações | Dentista/QA | P2 | Frases com “período ,” vazio, unidade de afastamento duplicada (“na forma de dias de afastamento”) e repouso em horas mesmo quando não informado | Cláusulas condicionais para período, unidade e repouso por horas | Concluído |
| L11-06 | Modelos TCLE | Técnico/QA | P2 | Modelos padrão de TCLE continham `(CRO {{cro}})` gerando “CRO-SP CRO-SP 12345” | Migração 0015 (SQLite/Postgres) corrige para `({{cro}})`, somente em modelos não editados pelo usuário (`updated_at = created_at`); preserva personalizações | Concluído |
| L11-07 | Conferência visual | Técnico/QA | P2 | Layouts dos PDFs nunca inspecionados visualmente | PDFs gerados pelos testes e renderizados em PNG (150 dpi) e conferidos: prévia, declaração, TCLE (padrão e específico), atestado (padrão, CID e anexo CFO), recibo com desconto, contrato em 2 vias, Notificação B (2 vias) e declaração de comparecimento — cabeçalho, margens, rodapé, rubrica, paginação e ausência de cortes/duplicações | Concluído |
| L11-08 | Contrato CFO | Dentista/QA | P2 | Numeração fixa das cláusulas pulava da 1ª para a 3ª quando a cláusula opcional de procedimentos estava vazia | Numeração sequencial das cláusulas do contrato (`numbered_clause`), com teste garantindo ausência de buracos | Concluído |

## Pendências remanescentes

Nenhuma pendência estrutural ou de negócio em aberto. Opcionalmente, o build portátil pode ser regenerado a qualquer momento com `scripts/build-portable.ps1`.
