# OdontoClinic Pro — Arquitetura

## Visão geral

Aplicativo desktop **portátil e offline-first** para clínicas odontológicas, feito em **Tauri 2 + Rust** (backend) e
**React + TypeScript + Vite + Tailwind** (frontend). Toda regra de negócio, segurança, permissão e cálculo financeiro vive no
backend Rust; o frontend é apenas apresentação e coleta de dados.

```
┌─────────────────────────────────────────────────────────────────────┐
│  OdontoClinic Pro (janela Tauri / WebView2)                         │
│  React + TS + Vite + Tailwind (apps/desktop/src)                    │
│        │  invoke() — DTOs JSON via IPC (#[tauri::command])          │
│        ▼                                                            │
│  apps/desktop/src-tauri — comandos finos + AppState                 │
│        │                                                            │
│        ▼                                                            │
│  crates/application — AppCore (casos de uso, sessão, RBAC, cofre)   │
│        │  ports (StoragePort, Clock)                                │
│        ▼                                                            │
│  crates/infrastructure — SqliteStorage (SQLCipher), backup, lock,   │
│                          logs rotativos, caminhos portáteis         │
│        │                                                            │
│        ▼                                                            │
│  data/odontoclinic.db (SQLCipher) + data/vault.json + data/backups  │
└─────────────────────────────────────────────────────────────────────┘
```

## Camadas do workspace Rust

| Crate | Papel | Regra |
|---|---|---|
| `crates/shared` | `AppError`/`codes`, DTOs IPC (`dto.rs`), tempo UTC/`America/Sao_Paulo`, formatação BRL, validações básicas, cor/contraste WCAG (`color.rs`: `normalize_hex_color`, `ensure_contrast`), normalização de texto sem acentos (`text.rs`: `fold_search_text`, `names_equivalent`), artes de PDF (`document_art.rs`: 5 presets, `ArtTheme`, sobrescritas por tipo, snapshot `ArtThemeSnapshot`, validação de marcadores `{{...}}`, avisos WCAG/opacidade > 12%) | Sem dependências de negócio; contrato entre backend e frontend |
| `crates/domain` | Entidades, objetos de valor (`Money`, `PercentageBps`, CPF, telefone, dente FDI), matriz RBAC (`Role`/`Permission`), ações de auditoria, traits de porta (`Clock`) | Puro, sem I/O; dinheiro em centavos `i64`, percentuais em pontos-base `i64` |
| `crates/application` | `AppCore`: setup, login, bloqueio, heartbeat, recuperação, troca de senha, preferências locais + `update_appearance`, auditoria, backup/restauração, remoção segura; cadastros base (`cadastros.rs`: clínica, dentistas, cadeiras, usuários, pacientes + alertas, tabelas de preço, procedimentos, resumo do painel); agenda interativa (`agenda.rs`: agendamentos, conflitos/encaixe, status, histórico, bloqueios, link WhatsApp); clínica (`anamnesis.rs`, `odontogram.rs`, `budgets.rs`, `evolutions.rs`, `clinico_util.rs`: anamnese imutável com hash/assinatura/alergias, odontograma com supersessão e vínculo a orçamento, orçamentos com planos/snapshots/aprovação transacional, evolução com trava de 24 h e adendos); documentos (`pdf.rs`, `documents.rs`, `cfo_pdf.rs`, `budget_pdf.rs`: motor PDF 1.4 offline com modo temático, modelos e emissão imutável, anexos CFO, PDF do orçamento com miniaturas odontológicas, WhatsApp); artes (`document_art.rs`, `logo.rs`: estúdio de artes, travas legais CFO, snapshot por emissão, upload/sanitização de logo PNG/JPG/WebP/SVG com `resvg` + `roxmltree`); financeiro (`finance.rs`: contas a receber, pagamentos/estornos, despesas, caixa, comissões/repasses/extratos, PDFs financeiros, artefatos PDF e série do painel) e estoque (`inventory.rs`: itens, kardex, custo médio ponderado, alertas de estoque/validade); criptografia (Argon2id, XChaCha20-Poly1305) e formato do cofre (`vault.json`) | Orquestra tudo; define `StoragePort` |
| `crates/infrastructure` | `SqliteStorage` (SQLCipher + arquivos), migrações embutidas (`migrations/sqlite/0001_foundation.sql` a `0016_artes_branding_pdf.sql`; espelho em `migrations/postgres/`), persistência dos cadastros (`storage_cadastros.rs`), da agenda (`storage_agenda.rs`), clínica (`storage_clinico.rs`), documentos (`storage_documents.rs`), artes/branding (`storage_branding.rs`), financeiro (`storage_finance.rs`) e estoque (`storage_inventory.rs`), abertura externa de links WhatsApp validados (`system.rs`), container `.ocbackup` v2 (com `data/assets/branding/`) com leitura retrocompatível de v1, `InstanceLock` (Windows), logs diários, ejeção de volume, `PortablePaths` | Implementa portas; nenhuma regra de negócio |
| `apps/desktop/src-tauri` | Janela Tauri, `AppState { AppCore, InstanceLock }`, comandos `async` via `spawn_blocking`, `shutdown` no fechamento | Sem regra de negócio; apenas adapta IPC ↔ `AppCore` |

## Princípios obrigatórios

1. **Fonte de verdade no backend.** Nenhuma regra financeira, de segurança ou de permissão é aplicada apenas no React. O frontend
   esconde botões por conveniência, mas o backend sempre revalida (`require_permission`).
2. **Dinheiro em centavos `i64`; percentuais em pontos-base `i64`.** Proibido `f64`/`f32` para valores monetários ou
   percentuais. Formatação `Intl.NumberFormat('pt-BR')` no frontend; `parse_brl_to_cents`/`format_brl` no backend.
3. **Datas em UTC ISO-8601** no armazenamento; exibição em `America/Sao_Paulo`, `DD/MM/AAAA`.
4. **Idioma:** interface e mensagens em PT-BR.
5. **Portabilidade:** nenhum caminho absoluto fixo; tudo relativo ao diretório do executável.
6. **Gate de fase:** `cargo check`, `cargo test`, `cargo clippy`, `tsc --noEmit` e build do frontend verdes antes de avançar.

## Estrutura de pastas do produto portátil

```
OdontoClinicPro/
├─ OdontoClinicPro.exe
├─ runtime/                       (opcional: WebView2 Fixed Version Runtime)
├─ data/
│  ├─ odontoclinic.db             banco SQLCipher
│  ├─ vault.json                  cofre de chaves (slots de senha e recuperação)
│  ├─ settings.json               preferências locais (não sensíveis)
│  ├─ assets/                     imagens da clínica, logotipos, assinaturas
│  ├─ documents/                  documentos/PDFs salvos pelo usuário (quando aplicável)
│  ├─ backups/                    containers .ocbackup
│  └─ .instance.lock              lock de instância única
├─ logs/
│  └─ app-YYYY-MM-DD.log          logs técnicos diários, sem PII/segredos
├─ README.txt                     guia rápido do usuário (packaging/README.txt)
└─ SHA256SUMS.txt                 hashes SHA-256 do executável e do README (build-portable.ps1)
```

## Contrato IPC (Fase 1)

Comandos Tauri em `apps/desktop/src-tauri/src/commands/mod.rs`:

| Comando | Caso de uso | Permissão |
|---|---|---|
| `app_bootstrap` | `bootstrap_status` | pública (lista usuários públicos do cofre) |
| `app_info` | `app_info` | pública (caminhos e versão) |
| `auth_setup` | `setup` | permitida só antes da inicialização |
| `auth_login` | `login` | pública |
| `auth_lock` | `lock` | idempotente |
| `auth_heartbeat` | `heartbeat` | sessão (valida inatividade) |
| `auth_touch` | `touch_activity` | sessão (renova atividade) |
| `session_current` | `current_session` | sessão |
| `auth_recover` | `recover_access` | apenas sem sessão ativa, admin |
| `auth_change_password` | `change_password` | sessão (própria senha) |
| `settings_update_local` | `update_local_settings` | `settings.backup_manage` |
| `audit_list` | `list_audit` | `audit.view` |
| `backup_create` / `backup_list` / `backup_restore` | backup e restauração | `settings.backup_manage` |
| `safe_removal_prepare` | `prepare_safe_removal` + libera lock + tenta ejetar | `settings.backup_manage` |

Erros retornam `AppError { code, message, details }`; o frontend converte em `IpcError`.

## Contrato IPC (Fase 2)

Comandos adicionados em `apps/desktop/src-tauri/src/commands/mod.rs` e registrados em `lib.rs` (além dos 16 da Fase 1):

| Comando | Caso de uso (`AppCore`) | Permissão / regra |
|---|---|---|
| `appearance_update` | `update_appearance` | sessão autenticada (qualquer perfil); valida enums, normaliza hex, exige contraste ≥ 4,5:1 vs. `#FFFFFF` na paleta `personalizada`, sanitiza/reordena `dashboard_widgets`; retorna `LocalSettingsDto` completo |
| `clinic_get` | `get_clinic_settings` | sessão autenticada |
| `clinic_update` | `update_clinic_settings` | `settings.clinic_manage` (admin); sincroniza `vault.clinic_name` e a sessão em memória quando muda `nome_fantasia` |
| `dentists_list` | `list_dentists` | sessão autenticada |
| `dentist_save` | `save_dentist` | `settings.clinic_manage` (admin) |
| `chairs_list` | `list_chairs` | sessão autenticada |
| `chair_save` | `save_chair` | `settings.clinic_manage` (admin) |
| `users_list` | `list_users` | `settings.users_manage` (admin) |
| `user_create` | `create_user` | `settings.users_manage` (admin); DENTISTA exige dentista ativo; senha 8–128 com letra e número; cria slot no cofre |
| `user_update` | `update_user` | `settings.users_manage` (admin); desativar remove o slot do cofre, reativar exige `new_password`, bloqueia autodesativação/auto-rebaixamento/último admin; editar a si atualiza a sessão em memória |
| `patients_list` | `list_patients` | `patients.view_admin` ou `patients.view_clinical` (todos os perfis têm `view_admin`); filtro `status` `active`/`archived`/`all` e busca (em Rust, `fold_search_text`) por nome/e-mail sem diferenciar acentos/maiúsculas e por dígitos de CPF/telefone/WhatsApp |
| `patient_get` | `get_patient` | `patients.view_admin` ou `patients.view_clinical` |
| `patient_save` | `save_patient` | `patients.manage`; CPF validado (armazenado só com dígitos, duplicado → `CONFLICT`); arquivado não pode ser editado |
| `patient_set_archived` | `set_patient_archived` | `patients.archive` (somente admin) |
| `patient_alert_save` | `save_patient_alert` | admin/dentista (`require_clinical_editor`); recepção → `FORBIDDEN`; paciente arquivado rejeitado |
| `patient_alert_set_active` | `set_patient_alert_active` | admin/dentista (`require_clinical_editor`) |
| `price_tables_list` | `list_price_tables` | `price_tables.view` (admin/dentista) |
| `price_table_get` | `get_price_table` | `price_tables.view` |
| `price_table_save` | `save_price_table` | `price_tables.manage` (admin); nome único sem diferenciar acentos/maiúsculas (`names_equivalent`), tipo `PARTICULAR`/`CONVENIO`, padrão não pode ser desativada |
| `price_table_set_default` | `set_default_price_table` | `price_tables.manage`; exige tabela ativa |
| `price_table_item_upsert` | `upsert_price_table_item` | `price_tables.manage`; preço/laboratório 0..1.000.000,00; comissão 0..10000 bps; procedimento inativo rejeitado |
| `price_table_item_remove` | `remove_price_table_item` | `price_tables.manage` |
| `procedures_list` | `list_procedures` | `price_tables.view` |
| `procedure_save` | `save_procedure` | `price_tables.manage`; nome único na categoria sem diferenciar acentos/maiúsculas, duração 5..600 min, código ≤ 20 (maiúsculo) |
| `dashboard_summary` | `dashboard_summary` | `dashboard.view` (todos os perfis); contadores de pacientes, alertas críticos ativos, dentistas, cadeiras, usuários, procedimentos e tabelas ativas + consultas do dia (0 na Fase 2) |

RBAC resumido na Fase 2: **ADMINISTRADOR** tem todas as permissões; **DENTISTA** tem `price_tables.view` (somente leitura) e
pode gerenciar alertas clínicos (`patients.manage` + `view_clinical`); **RECEPÇÃO** gerencia pacientes e o próprio acesso,
mas não tem `price_tables.view`, `audit.view`, `settings.*`, não vê alertas clínicos editáveis (`FORBIDDEN` no backend).
A matriz completa vive em `crates/domain` (`Role`/`Permission`) e é revalidada em `cadastros.rs`.

## Contrato IPC (Fase 3)

Comandos adicionados em `apps/desktop/src-tauri/src/commands/mod.rs` e registrados em `lib.rs` (além dos 41 das Fases 1–2; total de 49 comandos):

| Comando | Caso de uso (`AppCore`) | Permissão / regra |
|---|---|---|
| `agenda_list` | `list_agenda` | `agenda.view` (todos os perfis); filtro `AgendaFilter { from_date, to_date, dentist_id?, chair_id? }` em datas civis `America/Sao_Paulo`; intervalo máximo de 62 dias (`AGENDA_MAX_QUERY_RANGE_DAYS`); retorna `AgendaListDto { appointments, blocks, meta }` — `meta` traz expediente/intervalo (`ClinicAgendaDto.break_start/break_end`), `today`, `server_time`, dentistas/cadeiras ativos, procedimentos ativos e `can_manage`; cada `AppointmentDto.has_conflict` é calculado no backend |
| `appointment_save` | `save_appointment` | `agenda.manage`; criação (`id: null`, status inicial padrão `AGENDADO`) ou edição (preserva o status atual; `CONCLUIDO`/`CANCELADO` são finais e não editam); valida paciente/dentista/cadeira/procedimento ativos, duração 5–600 múltipla de 5, data/hora locais e observações ≤ 500; conflitos: paciente sobreposto e bloqueio de agenda são rígidos (`CONFLICT`), sobreposição de dentista/cadeira e horário fora do expediente/intervalo/dia sem expediente retornam `CONFLICT` com mensagem contendo “encaixe”, resolvível com `fit_in: true` (retorna `SaveAppointmentResult { appointment, conflicts }`); grava histórico (`CREATED`/`UPDATED`/`RESCHEDULED`) e auditoria sem PII |
| `appointment_set_status` | `set_appointment_status` | `agenda.manage`; transições válidas (`AGENDADO`/`CONFIRMADO`/`AGUARDANDO`/`EM_ATENDIMENTO` → …, `EM_ATENDIMENTO → CONCLUIDO`, `FALTOU → AGENDADO`, cancelamento com motivo opcional ≤ 300); `CONCLUIDO`/`CANCELADO` não mudam mais; registra `STATUS_CHANGED`/`CANCELLED` no histórico |
| `appointment_history_list` | `list_appointment_history` | `agenda.view`; retorna `Vec<AppointmentHistoryDto>` em ordem cronológica (tabela append-only com triggers que bloqueiam UPDATE/DELETE) |
| `schedule_block_save` | `save_schedule_block` | `agenda.manage`; bloqueio por dentista e/ou cadeira (ambos nulos = clínica inteira), título 1–120, período de até 7 dias, término posterior ao início, recorrência apenas `NONE`; grava histórico/auditoria |
| `schedule_block_delete` | `delete_schedule_block` | `agenda.manage`; remove o bloqueio e audita; consultas existentes não são alteradas |
| `whatsapp_link` | `whatsapp_link` | `whatsapp.use` (todos os perfis); monta `https://wa.me/<ddi+ddd+numero>?text=<mensagem>` com percent-encoding (`WhatsappLinkDto`), normaliza telefone 10/11 dígitos prefixando `55` e valida mensagem 1–1000 caracteres |
| `whatsapp_open` | `open_external_whatsapp_url` | `whatsapp.use`; revalida o link e só abre URLs `https://wa.me/` ou `https://api.whatsapp.com/` no navegador padrão do Windows (`rundll32.exe url.dll,FileProtocolHandler`) |

Regras de negócio da agenda (fonte de verdade em `crates/application/src/agenda.rs`): status `AGENDADO, CONFIRMADO, AGUARDANDO,
EM_ATENDIMENTO, CONCLUIDO, FALTOU, CANCELADO`; `CANCELADO`/`FALTOU` não ocupam horário; bloqueios que alcançam dentista/cadeira
(`block_applies`) e choque com outra consulta do mesmo paciente são rígidos mesmo com encaixe; dia sem expediente, fora do
expediente ou dentro do intervalo (`break_start`–`break_end`) exigem `fit_in`. O painel (`dashboard_summary`) ignora
`CANCELADO`/`FALTOU` na contagem de consultas do dia. Bancos criados por versões anteriores recebem migrações pendentes ao
serem abertos (`open_database` → `run_migrations`).

## Contrato IPC (Fase 4)

Comandos adicionados em `apps/desktop/src-tauri/src/commands/mod.rs` e registrados em `lib.rs` (além dos 49 das Fases 1–3; total de 69 comandos):

| Comando | Caso de uso (`AppCore`) | Permissão / regra |
|---|---|---|
| `anamnesis_list` | `list_anamnesis` | `anamnesis.view`; histórico imutável do paciente (mais recente primeiro) |
| `anamnesis_save` | `save_anamnesis` | `anamnesis.manage`; paciente ativo; dentista opcional (fallback `actor.dentist_id`); append-only (triggers `trg_anamnesis_no_update/no_delete`); respostas normalizadas com 15 booleanos + 5 textos (todas as chaves persistidas; chaves desconhecidas rejeitadas); pares boolean→descrição obrigatórios (`alergias`, `medicamentos_em_uso`, `doencas_sistemicas`, `cirurgias_previas`); `signed_mode` `NONE` (rascunho, sem `signed_at`), `PAPER` (sem imagem) ou `SCREEN` (exige PNG `data:image/png;base64,`, ≤ 800.000 chars e ≤ 500.000 bytes); `snapshot_json` `schema: "anamnesis-v1"` e `content_sha256 = sha256(snapshot_json)`; sincroniza alertas: desativa `source='ANAMNESE'` ativos e, se `alergias=true`, cria `ALERGIA`/`CRITICO`/`ANAMNESE`; auditoria sem PII |
| `odontogram_get` | `odontogram_get` | `odontogram.view`; registros `TOOTH` atuais e históricos do paciente + vínculos de orçamento (`linked_items`) |
| `odontogram_add` | `odontogram_add` | `odontogram.manage`; paciente ativo; FDI válido (`ToothCode`); face opcional (`V, P, L, M, D, O, I`; vazio = dente inteiro); novo registro supersede o atual do mesmo (paciente, dente, face/`WHOLE`) gravando o novo primeiro e marcando o antigo `is_current=0, superseded_by_id`; conflito se a condição atual for a mesma na mesma face; vínculo opcional `source_budget_item_id` |
| `odontogram_apply_budget_item` | `odontogram_apply_budget_item` | `odontogram.manage`; exige orçamento `APROVADO_TOTAL`/`APROVADO_PARCIAL` e item `APPROVED`; cria um registro por face (ou dente inteiro se sem faces) com `source_budget_item_id`, pré-valida conflitos, supersede anteriores; vincula `budget_items.odontogram_entry_id` ao primeiro registro (`COALESCE`); evento `ODONTOGRAM_LINKED` |
| `budgets_list` | `list_budgets` | `budgets.view`; filtro `BudgetFilter { patient_id?, status? }`; retorna `BudgetSummaryDto` (totais e total aprovado) |
| `budget_get` | `get_budget` | `budgets.view`; `BudgetDto` com planos, itens, histórico e flags `can_edit`/`can_approve`/`can_manage`/`can_odontogram` |
| `budget_save` | `save_budget` | `budgets.manage`; criação em `RASCUNHO` com código `ORC-{ano_local}-{seq_global:04}` ou edição de cabeçalho somente em `RASCUNHO`; dentista ativo (obrigatório no cabeçalho); validade opcional; desconto global `NONE`/`FIXED`/`PERCENT` (centavos/bps) |
| `budget_plan_save` / `budget_plan_remove` / `budget_plan_select` | `save_budget_plan` / `remove_budget_plan` / `select_budget_plan` | `budgets.manage`; somente em `RASCUNHO`; planos alternativos com desconto `FIXED`/`PERCENT` e parcelas 1..60; remover plano exclui itens; selecionar marca `is_selected` |
| `budget_item_save` / `budget_item_remove` | `save_budget_item` / `remove_budget_item` | `budgets.manage`; somente em `RASCUNHO`; procedimento ativo (edição mantém o atual), dentista opcional (fallback do orçamento), dente FDI + faces opcionais, valor unitário opcional (em branco usa a tabela do orçamento), desconto do item ≤ unitário; snapshots de nome/código/preço/custo laboratorial; `tooth_scope` = `"Dente 16 (M, O)"` (faces ordenadas por `ODONTOGRAM_SURFACES`) |
| `budget_item_set_execution` | `set_budget_item_execution` | `budgets.manage`; orçamento aprovado + item `APPROVED`; `PENDING → IN_PROGRESS → COMPLETED/CANCELLED` (finais não retornam) |
| `budget_status_set` | `set_budget_status` | `budgets.manage`; `RASCUNHO → ENVIADO` (exige ao menos um item e validade), `ENVIADO → RASCUNHO` (limpa `sent_at`), `ENVIADO → RECUSADO` ou `EXPIRADO`; demais transições rejeitadas |
| `budget_approve` | `approve_budget` | `budgets.approve`; somente `ENVIADO`, validade não expirada, decisões para todos os itens do plano escolhido e nenhuma de fora, ao menos um `APPROVED`; transação `approve_budget_tx`; status `APROVADO_TOTAL`/`APROVADO_PARCIAL`; desconto global aplicado por plano e total aprovado proporcional `scale_proportional(final_total, approved_net, subtotal)` (`mul_div_round_half_away`) |
| `evolutions_list` | `list_evolutions` | `evolutions.view`; raízes (mais recentes primeiro) com `addendums` em ordem cronológica e flags `can_edit`/`can_add_addendum` |
| `evolution_save` | `save_evolution` | `evolutions.manage`; paciente ativo; dentista ativo (input ou `actor.dentist_id`); `appointment_id` opcional do paciente; `locked_after_at = created_at + 24h` |
| `evolution_update` | `update_evolution` | `evolutions.manage`; apenas registro raiz e `now < locked_after_at` |
| `evolution_addendum_add` | `add_evolution_addendum` | `evolutions.manage`; adendo apenas em registro raiz; herda paciente, dentista, consulta e `tooth_scope`; imutável (sem edição/exclusão) |

Regras clínicas (fonte de verdade em `crates/application/src/{anamnesis,odontogram,budgets,evolutions,clinico_util}.rs`):
anamnese e evolução são append-only (triggers no SQLite); dinheiro em centavos `i64` e percentuais em pontos-base `i64` com helpers de
`crates/domain/src/money.rs` (`compute_discount`, `split_installments`, `allocate_discount_proportionally`, `mul_div_round_half_away`);
parcelas usam `base + remainder` na primeira (`installment_value_cents`) e `last_installment_cents`; o trigger
`trg_clinical_evolutions_lock_after` usa `julianday('now')` (relógio real) como reforço, enquanto a regra de 24 h é validada no
`AppCore` com o `Clock` injetado. RBAC da Fase 4: **ADMINISTRADOR** tem todas; **DENTISTA** tem `anamnesis.*`, `odontogram.*`,
`evolutions.*`, `budgets.view/manage/approve`; **RECEPÇÃO** tem apenas `budgets.view` (vê orçamentos do paciente sem editar/aprovar/aplicar;
anamnese, odontograma e evolução retornam `FORBIDDEN` no backend). A migração `0004_clinica.sql` é aplicada automaticamente em bancos
legados ao abrir (`run_migrations`), coberto pelo teste de upgrade `[1,2,3,4]`.

## Contrato IPC (Fase 5)

Comandos adicionados em `apps/desktop/src-tauri/src/commands/mod.rs` e registrados em `lib.rs` (além dos 69 das Fases 1–4; total de 83 comandos):

| Comando | Caso de uso (`AppCore`) | Permissão / regra |
|---|---|---|
| `document_templates_list` | `list_document_templates` | `documents.view`, `documents.issue` ou `document_templates.manage`; filtro opcional `category` (`DOCUMENT_CATEGORIES`: `POST_OP`, `CONSENT_GENERAL`, `CONSENT_SPECIFIC`, `PRESCRIPTION`, `PRESCRIPTION_CONTROLLED`, `CERTIFICATE`, `DECLARATION`, `EXAM_ORDER`); `include_inactive` só é honrado com `document_templates.manage`; retorna `DocumentTemplateDto[]` com `placeholders` e `free_placeholders` detectados no corpo |
| `document_template_save` | `save_document_template` | `document_templates.manage`; título ≤ 120, especialidade ≤ 80 (opcional), corpo ≤ 8000; todo `{{nome}}` precisa existir em `DOCUMENT_ALL_PLACEHOLDERS` (23 automáticos + 9 livres: `procedimento`, `dentes`, `orientacoes`, `conteudo`, `medicamentos`, `cid`, `diagnostico`, `afastamento`, `observacoes`), rejeitando chaves desconhecidas, vazias ou sem fechamento; `is_default` desmarca o padrão anterior da categoria (`unset_default_document_templates`); modelo inativo não pode ser padrão; auditoria `CREATE`/`UPDATE` sem PII |
| `document_preview` | `preview_document` | `documents.issue`; paciente ativo, modelo ativo; dentista informado ou `actor.dentist_id`; placeholders automáticos (paciente, clínica, dentista, data/hora por extenso em `America/Sao_Paulo`) + `variables` restritas às chaves livres (≤ 4000 cada); retorna `rendered_content`, `allergy_alerts` (alertas ativos `ALERGIA`), `requires_allergy_ack` (verdadeiro em prescrições com alergia ativa) e `free_placeholders` |
| `document_issue` | `issue_document` | `documents.issue`; exige modelo/paciente ativos e dentista ativo; assinatura `NONE`/`PAPER`/`SCREEN` (`requires_signature` exige `PAPER` ou `SCREEN`; `SCREEN` exige PNG `data:image/png;base64,` ≤ 800.000 chars e ≤ 500.000 bytes); prescrições (`PRESCRIPTION`/`PRESCRIPTION_CONTROLLED`) com alergia ativa exigem `allergy_acknowledged: true` senão `CONFLICT`, e o PDF imprime a caixa “ALERTA DE ALERGIA”; gera PDF 1.4, persiste `issued_documents` imutável (`pdf_blob`, `metadata_json` `document-v1` com `allergy_alerts`, `allergy_acknowledged`, `page_count`, `variables`, `pdf_sha256`, `content_sha256`, `signed_at`), audita `EXPORT_PDF` em `issued_document` |
| `document_issue_anamnesis` | `issue_anamnesis_pdf` | `documents.issue` + `anamnesis.view`; gera “Ficha de anamnese” (categoria `ANAMNESIS`) a partir do snapshot imutável da anamnese (respostas, alerta de alergia declarada, assinatura registrada e hash SHA-256 do conteúdo) e armazena o PDF como documento emitido |
| `documents_list` | `list_issued_documents` | `documents.view`; filtro `DocumentFilter { patient_id?, category? }` (inclui `ANAMNESIS`); documentos `ANAMNESIS` são filtrados da listagem sem `anamnesis.view` |
| `document_get` / `document_pdf` | `get_issued_document` / `document_pdf` | `documents.view`; `ANAMNESIS` exige `anamnesis.view`; `document_get` retorna o conteúdo renderizado e metadados; `document_pdf` retorna `IssuedDocumentPdfDto` (base64, `file_name`, `page_count`, `pdf_sha256`) para o visualizador interno |
| `document_save_copy` / `document_print` | `save_document_copy` / `prepare_document_print` | `documents.view`; `document_save_copy` grava atômica e seguramente a cópia em `data/documents/<categoria>-<slug>-<data>-<hash8>.pdf`; `document_print` salva a cópia e chama `print_pdf_file` (`ShellExecuteW("print")`), que só aceita `.pdf` canônico dentro de `data/documents`, auditando `PRINT` |
| `whatsapp_templates_list` | `list_whatsapp_templates` | `whatsapp.use` ou `whatsapp_templates.manage`; `include_inactive` só é honrado com `whatsapp_templates.manage` |
| `whatsapp_template_save` | `save_whatsapp_template` | `whatsapp_templates.manage`; categorias `CONFIRMACAO`, `LEMBRETE`, `REAGENDAMENTO`, `ORCAMENTO`, `POS_OPERATORIO`, `GERAL`; título ≤ 80, mensagem ≤ 1000, placeholders de `WHATSAPP_PLACEHOLDERS` (12: `paciente`, `clinica`, `dentista`, `procedimento`, `data`, `hora`, `endereco`, `telefone`, `whatsapp`, `email`, `data_extenso`, `valor`), `sort_order` 0..=9999; auditoria sem PII |
| `whatsapp_template_render` | `render_whatsapp_template` | `whatsapp.use`; usa `template_id` (modelo ativo) ou `body` personalizado; `patient_id` obrigatório; telefone explícito `phone` ou, se vazio, WhatsApp/telefone do paciente, validado e normalizado por `PhoneBr::parse_whatsapp` (`55DDDNNNNNNNNN`); placeholders preenchidos com paciente/clínica/dentista/variáveis e mensagem sanitizada (≤ 1000, sem espaços/quebras excessivas); retorna `message`, `phone` e `url` `https://wa.me/...` |

Regras de documentos e WhatsApp (fonte de verdade em `crates/application/src/{documents,pdf}.rs` e `crates/infrastructure/src/{storage_documents,system}.rs`):
o motor de PDF é próprio, offline e puro em Rust (`pdf.rs`: PDF 1.4, A4 retrato, Helvetica/Helvetica-Bold/Helvetica-Oblique, WinAnsi, quebra/paginação de texto, cabeçalho da clínica, rodapé com `rodape_pdf`/cor e “Página X de Y”, aviso de revisão profissional, `callout` de alerta, assinatura `SCREEN` com PNG RGB obtido por `png` + `flate2`/`FlateDecode` ou linha de assinatura em `PAPER`); PDFs emitidos são armazenados no banco criptografado com `pdf_sha256` e `content_sha256`, e `issued_documents` é append-only (sem edição/exclusão); a migração `0005_documentos.sql` cria índices em `issued_documents` e semeia 8 modelos de documento (um por categoria) e 6 modelos de WhatsApp, todos sugestões iniciais sujeitas a revisão profissional; o upgrade cobre `[1,2,3,4,5]`. RBAC da Fase 5: **ADMINISTRADOR** tem todas as permissões (`documents.view/issue`, `document_templates.manage`, `whatsapp.use`, `whatsapp_templates.manage`); **DENTISTA** tem `documents.view`, `documents.issue` e `whatsapp.use` (sem gerenciar modelos); **RECEPÇÃO** tem `documents.view` e `whatsapp.use` (vê documentos emitidos não-anamnese, sem emitir nem gerenciar modelos, e a anamnese é negada pelo backend). O visualizador interno usa iframe `data:application/pdf;base64,...#page=N&zoom=Z`; por isso a CSP (`tauri.conf.json`) permite `frame-src`/`object-src` com `data:` e `blob:`.

## Contrato IPC (Fase 6)

Comandos adicionados em `apps/desktop/src-tauri/src/commands/mod.rs` e registrados em `lib.rs` (além dos 82 das Fases 1–5; total de 113 comandos):

| Comando | Caso de uso (`AppCore`) | Permissão / regra |
|---|---|---|
| `payment_methods_list` | `list_payment_methods` | `financial.view`; métodos ativos com taxa (`fee_bps`) ordenados |
| `receivables_list` | `list_receivables` | `financial.view`; filtro `ReceivableFilter { patient_id?, budget_id?, status?, from_due?, to_due? }`; status `PENDING`/`PARTIAL`/`PAID`/`CANCELLED` com `OVERDUE` efetivo quando `PENDING` e vencimento anterior a hoje (`America/Sao_Paulo`) |
| `receivable_save` | `save_receivable` | `financial.manage_payments`; conta a receber manual (com parcelas via `split_installments`: primeiras recebem +1 centavo e vencimentos mensais) ou edição de parcela manual pendente e sem pagamento; valor > 0; descrição obrigatória |
| `receivable_cancel` | `cancel_receivable` | `financial.manage_payments`; somente sem pagamentos alocados (senão `CONFLICT`); audita sem PII |
| `receivables_generate_from_budget` | `generate_receivables_from_budget` | `financial.manage_payments`; orçamento `APROVADO_TOTAL`/`APROVADO_PARCIAL`; gera parcelas do total aprovado a partir do plano aprovado; bloqueia duplicidade por orçamento (`CONFLICT`) |
| `payments_list` | `list_payments` | `financial.view`; filtro `PaymentFilter { patient_id?, session_id?, from_date?, to_date? }`; inclui estornos (valores negativos) e alocações |
| `payment_create` | `create_payment` | `financial.manage_payments`; exige caixa ABERTO; alocações de parcelas do mesmo paciente, sem duplicatas, entre 1 e o saldo em aberto de cada uma; taxa override `0..=10000` bps ou `method.fee_bps`; `fee_cents = mul_div_round_half_away(total, fee_bps, 10000)`; gera recibo sequencial `REC-{ano}-{seq:04}` (`document_sequences` `receipt_{ano}`); atômico com comissões de caixa (`CASH`) para orçamento aprovado |
| `payment_reverse` | `reverse_payment` | `financial.manage_payments`; exige caixa ABERTO; cria pagamento negativo com alocações negativas e recibo próprio, reverte `paid_cents`/status das parcelas, marca `reversed_by_payment_id` no original e ajusta comissões (READY/PENDING → `CANCELLED`; PAID → lançamentos negativos READY) |
| `payment_receipt_pdf` | `payment_receipt_pdf` | `financial.view`; recibo `recibo-{receipt}.pdf` via motor PDF da Fase 5 (`PdfArtifactDto`); audita `EXPORT_PDF` |
| `expenses_list` / `expense_save` | `list_expenses` / `save_expense` | `financial.view` / `financial.manage_expenses`; despesas com categoria, valor, vencimento e status `PENDING`/`PAID`/`CANCELLED`; edição/cancelamento só de `PENDING` |
| `expense_pay` | `pay_expense` | `financial.manage_expenses`; exige caixa ABERTO; marca `PAID` com data e `cash_session_id` |
| `expense_cancel` | `cancel_expense` | `financial.manage_expenses`; somente `PENDING` |
| `cash_current` | `current_cash_session` | `financial.view`; sessão ABERTO atual (ou `null`) com totais (saldo inicial, recebido, dinheiro recebido, despesas em dinheiro, esperado, contado/diferença, listas de pagamentos e despesas) |
| `cash_open` | `open_cash_session` | `financial.manage_cash`; uma única sessão ABERTO (`CONFLICT`); saldo inicial ≥ 0 |
| `cash_close` | `close_cash_session` | `financial.manage_cash`; grava esperado (saldo inicial + pagamentos em `Dinheiro` case-insensitive − despesas PAID em `Dinheiro`), contado, diferença e observações; retorna a sessão fechada |
| `cash_sessions_list` / `cash_session_get` | `list_cash_sessions` / `get_cash_session` | `financial.view`; histórico de sessões (mais recentes primeiro) e detalhe com pagamentos/despesas |
| `cash_session_pdf` | `cash_session_pdf` | `financial.view`; `fechamento-caixa-{YYYY-MM-DD}-{id8}.pdf` da sessão fechada; audita `EXPORT_PDF` |
| `commissions_list` | `list_commissions` | `commissions.manage` (qualquer dentista) ou `commissions.view_own` (somente o próprio `actor.dentist_id`; outro → `FORBIDDEN`); filtro `CommissionFilter { dentist_id?, status?, from_date?, to_date? }` |
| `commission_summary` | `commission_summary` | mesmas regras de escopo; totais por status (`READY`/`PENDING`/`PAID`/`CANCELLED`) |
| `commission_payout_create` | `create_commission_payout` | `commissions.manage`; exige dentista; agrupa comissões `READY` do dentista com `created_at` no período `[início 00:00 SP, fim+1 00:00 SP)`, total > 0, marca `PAID` com `payout_id`; retorna o repasse e o extrato (`PdfArtifactDto`) |
| `commission_payouts_list` | `list_commission_payouts` | escopo de comissões (admin ou próprio dentista); histórico de repasses |
| `commission_statement_pdf` | `commission_statement_pdf` | escopo de comissões; extrato `extrato-comissoes-{YYYYMMDD}-{YYYYMMDD}-{dentist8}.pdf`; audita `EXPORT_PDF` |
| `inventory_items_list` | `list_inventory_items` | `inventory.view`; filtros `InventoryItemFilter { search?, only_low?, only_expired?, include_inactive? }`; flags `is_low` (ativo e `current_qty <= min_qty`), `is_expired` (`days < 0`) e `is_expiring_soon` (`0..=30` dias) |
| `inventory_item_save` | `save_inventory_item` | `inventory.manage`; nome único, unidade, estoque mínimo, custo unitário em centavos, validade opcional (data civil), lote/fornecedor/observações; auditoria sem PII |
| `inventory_movements_list` | `list_inventory_movements` | `inventory.view`; kardex imutável (triggers bloqueiam UPDATE/DELETE) do item em ordem cronológica inversa |
| `inventory_movement_create` | `create_inventory_movement` | `inventory.manage`; `IN` (custo médio ponderado), `OUT`/`EXPIRED` (quantidade positiva ≤ saldo; senão `CONFLICT`), `ADJUST` (delta assinado ≠ 0 com saldo final ≥ 0); grava `qty` assinado e custo no kardex |
| `pdf_artifact_save` / `pdf_artifact_print` | `save_pdf_artifact` / `print_pdf_artifact` | sessão autenticada; valida nome `.pdf` (sem caminho) e assinatura `%PDF-` do base64, grava cópia atômica em `data/documents` e audita `EXPORT_PDF`/`PRINT` |
| `dashboard_finance_series` | `dashboard_finance_series` | `dashboard.view`; série dos últimos 6 meses (horário de Brasília) com recebido líquido (pagamentos − estornos) e despesas pagas por mês |

Regras financeiras e de estoque (fonte de verdade em `crates/application/src/{finance,inventory}.rs` e `crates/infrastructure/src/{storage_finance,storage_inventory}.rs`):
dinheiro em centavos `i64`, taxas/comissões em pontos-base `i64` (`mul_div_round_half_away`, `allocate_discount_proportionally`, `split_installments`), sem float; a migração `0006_financeiro.sql` adiciona `payments.receipt_number`, índices únicos/consulta e é aplicada automaticamente em bancos legados ao abrir (`run_migrations`, upgrade v5 → v6 coberto por teste e smoke); comissões `CASH` nascem no pagamento de alocações de orçamento aprovado (rateio proporcional de desconto, bps override/procedimento/padrão do dentista, deduções de laboratório/cartão, status `READY`), comissões `COMPETENCE` nascem na aprovação do orçamento (`budgets.rs::approve_budget` → `generate_competence_commissions_on_approval`); pagamentos, despesas pagas e fechamentos usam apenas `Dinheiro` (case-insensitive) no cálculo da gaveta; kardex é append-only e `OUT`/`EXPIRED`/`ADJUST` nunca deixam saldo negativo; auditoria registra entidades `payment`, `receivable`, `cash_session`, `expense`, `commission_payout`, `commission_statement`, `generated_pdf`, `inventory_item`, `inventory_movement` e `budget` sem PII. RBAC da Fase 6 (além do admin com todas): **DENTISTA** tem `financial.view`, `commissions.view_own` (vê apenas as próprias comissões/repasses/extratos; outro dentista → `FORBIDDEN`) e `inventory.view` (somente leitura, sem `inventory.manage`); **RECEPÇÃO** tem `financial.view` e `financial.manage_payments` (sem `financial.manage_cash`/`financial.manage_expenses`/`commissions.*`/`inventory.*`).

## Contrato IPC (Fase 8)

Comandos adicionados em `apps/desktop/src-tauri/src/commands/mod.rs` e registrados em `lib.rs` (além dos 113 das Fases 1-6; total de 137 comandos):

| Comando | Caso de uso (`AppCore`) | Permissão / regra |
|---|---|---|
| `clinic_cfo_get` / `clinic_cfo_save` | `clinic_cfo_get` / `clinic_cfo_save` | leitura autenticada / `settings.clinic_manage`; dados CFO da clínica (PF/PJ, CRO, EPAO, CNES, RT); UF com 2 caracteres |
| `patient_cfo_get` / `patient_cfo_save` | `patient_cfo_get` / `patient_cfo_save` | `patients.view_clinical` / `patients.manage`; nome social, contato de emergência, responsável, origem e observações clínicas (merge no DTO do paciente) |
| `patient_retention` | `patient_retention` | `patients.view_clinical`; política de assinatura por capacidade civil e prazo mínimo de guarda (Lei 13.787/2018: 20 anos; menores: 10 anos após os 18; recomendação de guarda vitalícia) |
| `odontogram_get` / `odontogram_add` / `odontogram_apply_budget_item` | legado | mantidos; registros antigos preservados com supersessão |
| `odontogram_add_layered` | `odontogram_add_layered` | `odontogram.manage`; camadas `PRESENCE`/`ROOT_ENDO`/`IMPLANT`/`CORONAL_FACE`/`PROSTHESIS`/`ORTHO_PERIO`, fases `INITIAL`/`PLANNED`/`EXECUTED`, alvo validado por dente/camada, material/implante/origem, vínculo a item de orçamento; duplicidade → `CONFLICT`; após congelamento somente `ADDENDUM` |
| `odontogram_add_addendum` | `odontogram_add_addendum` | `odontogram.manage`; motivo obrigatório, `amends_entry_id` opcional, registro original preservado |
| `odontogram_freeze` | `odontogram_freeze` | `odontogram.manage`; congela o odontograma inicial com `content_sha256`; segunda tentativa → `CONFLICT` |
| `odontogram_save_descriptive` | `odontogram_save_descriptive` | `odontogram.manage`; descritivo automático editável pelo profissional |
| `odontogram_pdf` | `odontogram_pdf` | `documents.issue` + `odontogram.view`; PDF vetorial arquivado/auditado com filtro de fase (`""` = todas) |
| `anamnesis_save_cfo` | `save_anamnesis_cfo` | `anamnesis.manage`; modo `COMPLETE`/`SUMMARY`, 17 blocos, inventário (7 chaves), declaração, assinatura por capacidade civil (`<16` só responsável; `16-18` paciente + responsável; `>=18` paciente; a rogo = impressão digital + testemunha); sincroniza alerta de alergia; hash de conteúdo |
| `evolutions_list` / `evolution_save` | `list_evolutions` / `save_evolution` | `evolutions.view` / `evolutions.manage`; evolução imutável; planejados do odontograma selecionados viram `EXECUTED` com `source_evolution_id`; assinatura do paciente por capacidade |
| `evolution_update` | `update_evolution` | sempre `CONFLICT` (FAQ 08: proibido editar/apagar registro salvo) |
| `evolution_addendum_add` / `evolution_retify` | `add_evolution_addendum` / `retify_evolution` | `evolutions.manage`; motivo obrigatório, data/autor/auditoria, vínculo ao original; retificação prefixada e marcada (`is_retification`) |
| `physical_exam_list` / `physical_exam_save` | `list_physical_exams` / `save_physical_exam` | `patients.view_clinical` / `patients.manage`; exame clínico completo (biotipo, sinais vitais, exame extra/intraoral, Angle, guia anterior, lateralidade, DTM, hipótese) |
| `clinical_diagnosis_list` / `clinical_diagnosis_add` | `list_clinical_diagnoses` / `add_clinical_diagnosis` | `patients.view_clinical` / `patients.manage`; diagnóstico com CID opcional, lesão suspeita e encaminhamento |
| `cfo_annex_templates` | `cfo_annex_templates` | `documents.view`; 9 modelos (Anexos 2-10) com campos e `editor_notes` (notas editoriais nunca vão ao PDF) |
| `cfo_annex_list` / `cfo_annex_get` / `cfo_annex_save` | `list_cfo_annexes` / `get_cfo_annex` / `save_cfo_annex` | `documents.view` / `documents.issue`; rascunho editável só em `DRAFT`; validação de payload por tipo de anexo; emitido não é editável (`CONFLICT`) |
| `cfo_annex_issue` | `issue_cfo_annex` | `documents.issue`; exige assinatura do paciente/responsável conforme capacidade e rubrica do profissional; duas vias (exceto recibo de entrega); gera PDF vetorial, snapshot, `pdf_sha256` e `content_sha256`; autorização de imagem vira `ACTIVE`; legenda `Assinatura do Responsável Legal` para menor |
| `cfo_annex_revoke` | `revoke_cfo_annex` | `documents.issue`; motivo obrigatório; status `REVOKED`, PDF emitido preservado e auditado |
| `patient_access_list` | `list_patient_access` | `audit.view` (admin); trilha `patient_record_access` do paciente (limite 1-500) |
| `patient_record_export` | `export_patient_record` | `documents.issue` + `patients.view_clinical`; finalidade obrigatória; gera cópia integral em PDF vetorial (7 seções), arquiva, audita `EXPORT_PDF` e registra acesso |

Regras do prontuário CFO (fonte de verdade em `crates/application/src/{cfo,odontogram,anamnesis,evolutions,cfo_pdf}.rs`): o catálogo único `shared/odontogram/anatomy.json` define os 52 dentes e suas raízes para o SVG e para o PDF vetorial; o odontograma é aditivo (nada é apagado; correções por adendo/retificação com motivo), o congelamento bloqueia novos achados iniciais, o orçamento aprovado importa itens como planejados e a evolução os converte em executados; toda evolução é imutável; a retenção segue a Lei 13.787/2018 e o Parecer CFO 125/92 para menores; os anexos CFO têm PDFs e snapshots imutáveis com hash, e a cópia integral e a trilha de acesso atendem à LGPD. A numeração do manual de referência (`docs/referencias/CFO_Manual_do_Prontuario_Ebook_v2.pdf`, apenas referência de desenvolvimento - não é empacotado) não corresponde à numeração impressa (PDF = impressa + 1).


## Frontend (apps/desktop)

```
src/
├─ App.tsx                    máquina de estados de fases + MotionProvider/ToastProvider + estado global de aparência
├─ lib/                       ipc.ts (invoke tipado), types.ts (espelho dos DTOs), format.ts (Intl pt-BR + máscaras/parsers),
│                             appearance.ts (paletas, contraste WCAG, applyAppearance, DASHBOARD_WIDGETS com 7 widgets), motion.tsx (MotionProvider), cn.ts,
│                             agenda.ts (datas civis/fuso, snap, lanes, status, navegação),
│                             clinical.ts (perguntas de anamnese, FDI, condições/faces do odontograma, labels/tones de orçamento e desconto),
│                             documents.ts (rótulos de categorias/placeholders/assinatura, validação local de rascunhos de modelo,
│                             alertas de alergia e URL do visualizador PDF: página/zoom),
│                             finance.ts (rótulos/tones de status financeiros, opções, filtros, soma, `feeLabel` e séries de barras)
│                             cfo.ts (rótulos de fase/camada/implante/origem/alvo, capacidade/signatário, anexos CFO, modelos de
│                             atestado/declaração, opções de assinatura, 17 blocos e inventário da anamnese CFO)
├─ components/                Logo, ui.tsx (Button, Field, Input, PasswordInput, Textarea, Select, Checkbox, Switch,
│                             SegmentedControl, Badge, Callout, SectionCard, EmptyState, LoadingBlock, Modal, Spinner),
│                             Toast, AnimatedNumber, PdfArtifactModal (iframe data URL, zoom 50–200%, páginas, SHA-256,
│                             salvar cópia e imprimir via pdf_artifact_save/pdf_artifact_print)
├─ features/auth/             AuthLayout, SetupWizard, RecoveryCode, LoginScreen, RecoverScreen
├─ features/shell/            Shell (sidebar retrátil, grupos, topbar, heartbeat, atividade, Ctrl+L, Ctrl+K), CommandPalette
├─ features/agenda/           AgendaPage (toolbar, filtros, preferências persistidas), AgendaGrid (Dia/Semana/Equipe com lanes,
│                             bloqueios, intervalo, linha “agora”, DnD/redimensionar; Mês em grade 42 dias),
│                             AppointmentModal, AppointmentDetailsModal (status + histórico), BlockModal, WhatsappModal (modelos e
│                             prévia preenchida/sanitizada pelo backend), agendaUi
├─ features/finance/          FinancePage (abas A receber/Pagamentos/Despesas; modal de recebível manual/edição, gerar parcelas
│                             do orçamento, cancelar, pagamento parcial/agrupado com taxa override/ref/obs e abertura do recibo
│                             PDF, estorno; CRUD/pagar/cancelar despesa; intents `new-receivable`, `new-payment`, `new-expense`)
├─ features/cash/             CashPage (abrir/fechar caixa com PDF de fechamento, tiles da sessão, pagamentos/despesas,
│                             histórico com detalhes e PDF)
├─ features/commissions/      CommissionsPage (tiles de resumo, registrar repasse com prévia do disponível no período e
│                             extrato PDF, filtros de lançamentos, histórico de repasses com extrato; dentista vê só o próprio)
├─ features/inventory/        InventoryPage (tiles de indicadores, filtros busca/baixo/vencido/inativos, tabela com badges,
│                             modal de item, movimentação com pré-visualização de saldo e modal de kardex)
├─ features/dashboard/        DashboardPage (widgets ordenados/visíveis + contadores animados; widget `finance_overview` com tiles
│                             A receber/Vencidos/Recebido hoje/Despesas pendentes/Caixa/Comissões a repassar/Estoque baixo/
│                             Valor em estoque e gráfico de barras horizontais recebido x despesas; fallback restrito por perfil)
├─ features/appearance/       AppearancePage (prévia ao vivo, paletas/contraste, fonte/densidade/raio/movimento, widgets)
├─ features/clinic/           ClinicPage (dados da clínica, endereço, expediente, PDF)
├─ features/dentists/         DentistsPage
├─ features/chairs/           ChairsPage
├─ features/users/            UsersPage
├─ features/clinical/         ClinicalPage (busca de paciente, cabeçalho com alertas ativos, aviso de revisão profissional, abas
│                             filtradas por permissão), AnamnesisTab (histórico imutável, formulário, assinatura), OdontogramTab
│                             (SVG permanente/decíduo, regiões V/P/L/M/D + centro O/I, histórico substituído, vínculos),
│                             BudgetsTab + BudgetModals (cabeçalho, planos, itens, aprovação item a item, status, aplicar no
│                             odontograma, execução, histórico), EvolutionsTab (lista, edição, adendos), SignaturePad (canvas PNG);
│                             AnamnesisTab com “Gerar PDF” da versão da anamnese + visualizador
├─ features/odontogram/        anatomy.ts (catálogo anatômico via @shared), ToothSvg (coroa + raízes, 3 vistas, camadas),
│                             OdontogramPanel (arcadas permanente/decíduo, filtro de fases, camadas visíveis, zoom, editor de dente,
│                             adendo, congelamento, descritivo, legenda e PDF vetorial)
├─ features/documents/         DocumentsPage (abas Emitir/Emitidos/Modelos de documento/Modelos de WhatsApp filtradas por
│                             permissão, PageIntent `emit|issued|templates|whatsapp|patient:<id>`), EmitDocumentTab (paciente,
│                             categoria/modelo, dentista, campos livres, prévia do backend, alerta de alergia com ciência obrigatória,
│                             assinatura NONE/PAPER/SCREEN), IssuedDocumentsTab (filtros, Ver PDF/Salvar/Imprimir), DocumentViewerModal
│                             (iframe data URL, página/zoom 50–200%, salvar cópia, imprimir, SHA-256), DocumentTemplatesTab (CRUD,
│                             inserção de placeholders, padrão/ativo), WhatsappTemplatesTab (CRUD, ordem, placeholders)
├─ features/patients/         PatientsPage (busca/filtros, ficha, alertas clínicos, arquivar/restaurar, botão “Prontuário”)
├─ features/pricing/          PricingPage (tabelas de preço + itens + catálogo de procedimentos)
├─ features/audit/            AuditPage
├─ features/settings/         SettingsPage (preferências, backups, senha, remoção segura)
└─ styles/index.css           tokens dinâmicos (paletas, fontes, densidade, raio, movimento) + Tailwind v4
```

- **Sessão e auto-bloqueio:** `Shell` envia `auth_heartbeat` a cada 5 s e `auth_touch` no máximo a cada 8 s de atividade
  (pointerdown, keydown, wheel, pointermove). `Ctrl+L` ou o botão “Bloquear” chamam `auth_lock`. `Ctrl+K` abre a command
  palette (navegação, ações rápidas e atalhos de cadastro filtrados por permissão, via `PageIntent { action, nonce }`).
- **Aparência:** carregada de `settings.appearance` no boot/login e aplicada em `<html>` (`data-theme`, `data-palette`,
  `data-font`, `data-density`, `data-radius`, `data-motion` + `--custom-primary`/`--custom-accent`); tema `system` acompanha
  `prefers-color-scheme`. A sidebar retrátil persiste `sidebar_collapsed` por `appearance_update`.
- **Bloqueio:** banco fechado, chave descartada da memória, volta para a tela de login do usuário bloqueado (com opção de trocar
  de usuário ou recuperar acesso).
- **Agenda (Fase 3):** página no grupo Clínica (`agenda.view`, `ShellPage = "agenda"`), visões Dia, Semana (Seg–Dom), Mês
  (grade de 42 dias com chips e “+N”) e Equipe (uma coluna por dentista ativo no dia). Preferências leves em
  `localStorage` (`odontoclinic.agenda.prefs.v1`: `view`, `dentistId`, `chairId`). Grade vertical com hora de 72 px, snap de
  5 min, faixas (lanes) para sobreposições, sombreamento do intervalo, bloqueios listrados clicáveis, linha do horário atual
  e rolagem inicial até a hora atual. Clique em horário vazio cria (data, hora e dentista na visão Equipe); arrastar move
  (data/hora e, na visão Equipe, dentista) e a alça inferior redimensiona — status finais (`CONCLUIDO`/`CANCELADO`) e perfis
  sem `agenda.manage` não arrastam; conflito no destino → toast de erro e nenhuma alteração. O modal de agendamento busca
  pacientes ativos (`patients_list`), pré-preenche duração/descrição pelo procedimento e, diante de `CONFLICT` com “encaixe”
  na mensagem, oferece “Salvar como encaixe” (`fit_in: true`). Detalhes mostram badges (situação, encaixe, conflito, alertas),
  ações de status (`STATUS_FLOW`; cancelamento pede motivo), histórico (`appointment_history_list`), Editar e WhatsApp
  (modelos confirmação/lembrete/reagendamento, link validado pelo backend, cópia com fallback e abertura externa). A command
  palette ganha “Novo agendamento” e “Novo bloqueio de agenda” (`PageIntent` `"new"` / `"new-block"`).
- **Prontuário (Fase 4):** página no grupo Clínica (`ShellPage = "clinical"`, permissões `anamnesis.view`, `odontogram.view`,
  `budgets.view` ou `evolutions.view`) com busca de pacientes ativos (ou abertura direta pelo botão “Prontuário” na tabela/ficha de
  Pacientes: `PageIntent` `"patient:<id>"`). O cabeçalho do paciente exibe alertas ativos com destaque para críticos e o aviso de
  revisão profissional; as abas (Anamnese, Odontograma, Orçamentos, Evolução clínica) aparecem conforme as permissões do perfil
  (recepção vê apenas Orçamentos, somente leitura). Odontograma em SVG com arcos permanente e decíduo opcional (toggle), 5 regiões
  por dente + centro, legenda de condições e painel do dente selecionado (condições atuais, histórico substituído, vínculos com
  orçamento). Orçamentos exibem sempre os valores calculados pelo backend (`subtotal`, descontos do plano/global, total final,
  parcelas, total aprovado proporcional) e permitem editar apenas em rascunho, enviar/reabrir/recusar/expirar, aprovar item a item,
  registrar execução e aplicar itens aprovados no odontograma (recarrega a aba Odontograma via `reloadToken`). A command palette ganha
  “Prontuário — Anamnese/Odontograma/Orçamentos/Evolução clínica” (`PageIntent` `"tab:<aba>"`, preservada ao escolher o paciente).
- **Documentos (Fase 5):** página no grupo Clínica (`ShellPage = "documents"`, permissões `documents.view`, `documents.issue`,
  `document_templates.manage` ou `whatsapp_templates.manage`), com abas filtradas pelo perfil: **Emitir** (busca de paciente ativo,
  categoria/modelo ativo, dentista — padrão do usuário —, campos livres, prévia calculada pelo backend, alerta automático de alergia
  com ciência obrigatória em prescrições, assinatura em papel ou manuscrita em canvas e emissão imutável com abertura imediata do PDF),
  **Emitidos** (filtros por categoria/paciente, visualizar, salvar cópia em `data/documents`, imprimir), **Modelos de documento**
  (somente `document_templates.manage`; editor com chips de placeholders no cursor, padrão/ativo, validação local + backend) e
  **Modelos de WhatsApp** (somente `whatsapp_templates.manage`; categoria, ordem, placeholders, ativar/desativar). O
  `DocumentViewerModal` exibe o PDF em iframe `data:application/pdf;base64,...#page=N&zoom=Z` com navegação de páginas, zoom 50–200%,
  nome/tamanho/SHA-256, “Salvar cópia” e “Imprimir”. A `AnamnesisTab` ganha “Gerar PDF” por versão (abre o mesmo visualizador), o
  `WhatsappModal` da agenda carrega os modelos ativos, deixa editar a mensagem com placeholders e mostra a prévia preenchida/sanitizada
  pelo backend, normalização do telefone e link `wa.me` antes de copiar/abrir. A command palette ganha “Emitir documento clínico”,
  “Documentos emitidos”, “Modelos de documento” e “Modelos de WhatsApp” (`PageIntent` `"emit"`, `"issued"`, `"templates"`, `"whatsapp"`).
- **Financeiro, Caixa, Comissões e Estoque (Fase 6):** grupo “Financeiro” na sidebar (`ShellPage` `"finance" | "cash" | "commissions" | "inventory"`):
  **Financeiro** (`financial.view`; ações conforme `financial.manage_payments`/`financial.manage_expenses`), **Caixa** (`financial.view`; abrir/fechar
  apenas com `financial.manage_cash`), **Comissões** (`commissions.manage` ou `commissions.view_own`) e **Estoque** (`inventory.view`; cadastro/movimentação
  apenas com `inventory.manage`). A command palette ganha os comandos “Financeiro”, “Caixa”, “Registrar pagamento”, “Comissões” e “Estoque”
  (`PageIntent` `new-receivable`, `new-payment`, `new-expense`). O `PdfArtifactModal` é o visualizador genérico dos PDFs gerados pelo backend
  (recibo, fechamento de caixa e extrato de comissões), com zoom, páginas, SHA-256, salvar cópia e imprimir. O Painel ganha o widget
  `finance_overview` (sétimo widget em `DASHBOARD_WIDGETS`, após `indicators`), com tiles financeiros/estoque e gráfico mensal de
  recebimentos x despesas; perfis sem `financial.view` veem um resumo restrito (sem valores financeiros).
- **Sem plugins Tauri nesta fase:** apenas `core:default` + `core:window:allow-close`; CSP restritiva sem acesso externo, liberando
  `frame-src`/`object-src` com `data:` e `blob:` para o visualizador interno de PDF (iframe data URL).

- **Prontuário CFO (Fase 8):** `ClinicalPage` ganha 9 abas (`patient_cfo`, `anamnesis`, `odontogram`, `physical_exam`, `diagnosis`,
  `cfo_annexes`, `budgets`, `evolutions`, `audit_retention`) filtradas por permissão. O odontograma anatômico (`features/odontogram/`)
  desenha coroa e raízes dos 52 dentes em três vistas (vestibular, oclusal, lingual), com filtro de fases, camadas visíveis, zoom,
  editor por dente, adendo com motivo, congelamento, descritivo editável e PDF vetorial. A anamnese CFO tem modo simplificado e
  formulário completo em 17 blocos com inventário FDI e declaração; exame clínico e diagnóstico têm abas próprias; os anexos CFO
  (2-10) são editados, emitidos com assinatura por capacidade civil/duas vias/a rogo, revogados com motivo e visualizados em PDF;
  a aba de auditoria/retenção mostra o prazo de guarda, a trilha LGPD e exporta a cópia integral. A `ClinicPage` recebe
  `ClinicCfoSection` (dados CFO da clínica) e o `Shell` passa a sessão. Evolução é imutável, com adendo/retificação por motivo e
  conversão de planejados em executados. Aviso: o PDF do manual CFO não é empacotado no app portátil.

## Artes e papelarias de PDF (Lote 9)

Sistema completo de identidade visual dos PDFs, editável pelo cliente e com snapshot imutável por emissão (fonte de verdade
em `crates/shared/src/document_art.rs`, `crates/application/src/{document_art,logo,pdf,cfo_pdf,budget_pdf}.rs` e
`crates/infrastructure/src/storage_branding.rs`).

- **Tema e presets:** `ArtTheme` (9 cores hex, tipografia `SERIF|SANS`, tamanho base 8.5–13 pt, margens `COMPACT|STANDARD|WIDE`,
  continuação `FULL|COMPACT|FOOTER_ONLY`, cabeçalho com barra/curvas/divisor/moldura/logo/altura 32–96 px/alinhamento/fallback
  `EMBLEM|MONOGRAM`, marca d'água ligada/estilo `EMBLEM|LOGO`/opacidade 1–15%, cartão do paciente, rodapé com página/ID/contato/texto
  livre com marcadores, selo e rubrica). Presets: `editorial_clinico` (padrão “Editorial Clínico”: `#0F5257` etc., Georgia/Times +
  Segoe UI/Helvetica), `classico_institucional`, `botanico_suave`, `boutique_terracota` e `economico_pb` (sem barra, curvas, marca
  d'água nem divisor). O motor (`pdf.rs::with_art`) desenha em modo temático A4/A5, barra em gradiente, curvas SVG, divisor com
  losango, cartão, emblema odontológico/monograma, marca d'água com SMask, rodapé com contato/legal/página/ID e composição
  `A4_2UP` (duas vias A5 lado a lado em A4 paisagem).
- **Sobrescritas e 12 tipos:** `DocumentArtOverride` por `ArtDocType` (`RECEITA_SIMPLES`, `RECEITA_CONTROLE_ESPECIAL`,
  `NOTIFICACAO_B`, `RECEITA_MAGISTRAL`, `ATESTADOS_DECLARACOES`, `ORCAMENTO_PLANO`, `CONTRATO`, `TCLE`, `ENCAMINHAMENTOS`,
  `RECIBOS_ENTREGA`, `AUTORIZACAO_LGPD`, `FICHA_CLINICA`): formato, título, selo, marca d'água/opacidade, curvas, contato no
  cabeçalho/rodapé e textos padrão com marcadores `{{paciente.*}}`, `{{dentista.*}}`, `{{clinica.*}}`, `{{data.extenso}}` e
  `{{data.hoje}}`. Marcadores desconhecidos/malformados são rejeitados ao salvar; marcador obrigatório sem dado bloqueia a emissão
  (`VALIDATION`, nunca imprime `{{...}}`). `ArtTheme::warnings()` alerta contraste WCAG < 4.5:1 e opacidade de marca d'água > 12%
  (o salvamento é permitido com aviso; a normalização limita a 15%).
- **Travas legais não desabilitáveis (CFO 2026):** identificação PF/PJ + EPAO + RT/CRO-UF no cabeçalho; endereço em receitas;
  finalidade em atestados/declarações; rubricas “Rubrica Contratante”/“Rubrica Contratada” (115 px) em **todas** as páginas do
  Contrato; rótulos “1ª via - Retenção pela Farmácia”/“2ª via Paciente”; Notificação B sempre A4, 2 vias e paleta azul fixa
  (`#1E3A8A`/`#2563EB`/`#93C5FD`/`#EFF6FF`/`#DBEAFE`/`#BFDBFE`) com selo “NOTIFICAÇÃO DE RECEITA B” e aviso do talonário SNCR
  (ANVISA); TCLE sempre A4. As travas são aplicadas no backend em `resolve_art_for` (independentemente do preset/sobrescrita) e
  registradas em `legal_locks` no snapshot. O estúdio reflete as mesmas travas na prévia (`buildPreviewDoc`).
- **Logo e branding:** upload PNG/JPG/JPEG/WebP/SVG ≤ 5 MB com validação de MIME + magic bytes no backend; SVG sanitizado
  (`sanitize_svg`: remove `<script>`, `<foreignObject>`, atributos `on*`, `javascript:` e URLs externas `http`/`https` em
  `href`/`xlink:href`) e rasterizado com `resvg`. Arquivo gravado em `data/assets/branding/<uuid>.<ext>` com metadados em
  `branding_assets` (`id`, `file_name`, `relative_path`, `mime_type`, `width`, `height`, `sha256`, `size_bytes`, `created_at`).
  Logo principal + alternativo opcional (usado como marca d'água em escala de cinza quando o estilo é `LOGO`); sem logo usa
  emblema vetorial ou monograma. “Remover logo” limpa a seleção no perfil e mantém o asset para auditoria.
- **Persistência, snapshot e backup:** migração aditiva `0016_artes_branding_pdf.sql` (SQLite e Postgres) cria `branding_assets`,
  `document_art_profiles` (único perfil ativo, `theme_json` com `StoredArt { theme, logo_asset_id, logo_alt_asset_id }`),
  `document_type_art_overrides`, adiciona `theme_snapshot_json` e `logo_asset_sha256` em `issued_documents` e amplia o CHECK de
  categoria de `document_templates` para `PRESCRIPTION_MAGISTRAL` (semeando o 9º modelo padrão `...3009`, duas vias
  Farmácia/Paciente). Cada emissão (documentos, anamnese `FICHA_CLINICA`, anexos CFO, odontograma, cópia integral, orçamento)
  grava o snapshot `ArtThemeSnapshot` (schema 1, tema resolvido, formato, selo, título, travas legais, hashes dos logos, data UTC)
  e o hash do logo usado; o `pdf_blob`/`pdf_sha256` continuam imutáveis, então mudar tema/logo depois não altera emitidos nem
  reimpressões. O backup `.ocbackup` v2 (`OCBKP2\0\0`) embute `data/assets/branding/` (manifesto + SHA-256 por asset) e a
  restauração reextrai os arquivos; containers v1 continuam legíveis.
- **RBAC:** nova permissão `document_art.manage` concedida a **Administrador** e **Dentista** (upload/remoção de logo, salvar tema,
  sobrescritas, exportar/importar e PDF de teste). **Recepção** tem apenas `documents.view` (e `budgets.view`): vê a arte ativa em
  modo somente leitura, obtém `branding_asset_data_url`, imprime/baixa documentos emitidos com o snapshot e gera o PDF do orçamento,
  mas recebe `FORBIDDEN` em qualquer alteração. `generate_budget_pdf` exige `budgets.view`; `generate_document_art_test_pdf` exige
  `documents.issue`.
- **Estúdio no frontend:** `Configurações → Artes & Modelos de PDF` (`SettingsPage` com abas e `intent.action === "artes"`) e
  atalhos “Personalizar arte” em Documentos, Emitir documento, Prontuário/Orçamentos e botão “Gerar PDF” na `BudgetsTab`. O
  `DocumentArtStudio` tem painel esquerdo (Estilo global: presets, cores livres, tipografia, tamanho, margens, continuação,
  upload/remoção de logo, moldura, alinhamento, fallback, barra/curvas/divisor/moldura/marca d'água/opacidade/cartão/rodapé,
  ações Restaurar padrão, Exportar/Importar `.json`, Baixar modelo e Salvar arte; Por tipo de documento: 12 tipos, travas,
  sobrescrita, chips de marcadores, Salvar este tipo e Restaurar padrão) e prévia real `DocumentArtPreview` à direita (A4/A5/A4 2-up,
  seletor de documento exemplo, zoom 50–120%, páginas, selo de trava, avisos, `Gerar PDF de teste` com `PdfArtifactModal`), com papel
  sempre branco nos temas Claro/Escuro. A página `Clínica` deixou de editar cor/rodapé legados (`cor_pdf_hex`/`rodape_pdf`).
- **IPC (10 comandos novos, 155 no `invoke_handler`):** `document_art_state`, `document_art_save`, `document_art_override_save`,
  `document_art_override_reset`, `branding_logo_upload`, `branding_asset_data_url`, `document_art_export`, `document_art_import`,
  `document_art_test_pdf` e `budget_pdf`. O formato de exportação `.json` é `DocumentArtExportDto { file_name, theme_json,
  overrides_json, schema, exported_at }`; a importação descarta ids de logo inexistentes na instalação de destino.
- **Testes:** `phase9_document_art.rs` (8 testes de integração: sanitização SVG maliciosa/rejeições de upload; fallback
  emblema/monograma e remoção de logo; snapshot/PDF imutáveis após troca de tema/logo; Notificação B azul + SNCR + rótulos e
  rubricas de Contrato em todos os 5 presets; avisos de contraste/opacidade e bloqueio de marcadores; backup/restauração v2 com
  branding; RBAC Admin/Dentista/Recepção; 12 tipos, formatos, export/import e PDF do orçamento com miniaturas), testes unitários de
  `logo.rs`/`document_art.rs`/`pdf.rs` e `documentArt.test.ts` (12 testes vitest).


## Build, distribuição portátil e QA (Fase 7)

- **`scripts/build-portable.ps1`**: executa `tsc --noEmit`, `vitest`, `vite build` (salvo `-SkipFrontend`/`-SkipTests`), compila
  `cargo build --release -p odontoclinic-desktop --features custom-protocol` (funciona sem `cargo` no PATH) e monta
  `dist-portable/OdontoClinicPro/` com `OdontoClinicPro.exe`, `README.txt`, `SHA256SUMS.txt` e pastas vazias `data/`, `logs/`,
  `runtime/`. Nunca sobrescreve uma pasta de saída que já contenha `data/odontoclinic.db` ou `data/vault.json`. Opções:
  `-OutputDir`, `-WebView2FixedPath` (copia o Fixed Version Runtime para `runtime/<versão>/`; o app define
  `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` antes do Tauri iniciar), `-Zip` (gera `OdontoClinicPro-<versão>-portable.zip`).
- **CSP de produção endurecida:** `tauri.conf.json` remove `ws://localhost:1420`/`http://localhost:1420` da CSP de produção e
  adiciona `base-uri 'self'`, `form-action 'none'` e `frame-ancestors 'none'`; `devCsp` permanece só para o Vite/HMR. O app release
  foi validado com login, navegação, PDFs em iframe `data:` e zero requisições externas.
- **`scripts/test-portable.ps1` + `scripts/portable-smoke.mjs`**: bateria automatizada (CDP) contra a pasta limpa gerada pelo
  build, copiada para fora do repositório e montada em letras de unidade simuladas (`subst`). Cobre wizard/código de recuperação,
  offline (monitor de rede CDP sem origens externas), erros de console, paciente + backup + restauração + auditoria sem PII, troca
  de letra da unidade com persistência, instância única (`APP_INSTANCE_BLOCKED`), remoção segura (`integrity_ok`, `db_closed`,
  `instance_lock_released`, `SAFE_REMOVE_READY`) e liberação do `.instance.lock`.
- **Revisão visual/fluidez:** release executado em 1280x720, 1366x768 e 1920x1080 em todas as páginas (Painel, Agenda, Pacientes,
  Prontuário, Documentos, Tabelas de preço, Auditoria, Financeiro, Caixa, Comissões, Estoque, Clínica, Dentistas, Cadeiras,
  Usuários, Aparência, Configurações) sem overflow horizontal; temas claro/escuro, 6 paletas + personalizada, 3 fontes,
  densidades, raios, movimento (Completa/Sutil/Desativada), `prefers-reduced-motion`, tema `system` e `PdfArtifactModal` nos três
  tamanhos.

## Fases concluídas

- **Fase 2 (concluída):** design system completo (6 paletas + personalizada com contraste WCAG, MotionProvider, fontes,
  densidades), command palette, aparência persistida em `settings.json`, CRUD de clínica/dentistas/cadeiras/usuários/
  pacientes/tabelas de preço.
- **Fase 3 (concluída):** agenda interativa (dia/semana/mês/equipe, multi-dentista, bloqueios, encaixe, status e histórico,
  DnD e redimensionamento, conflitos calculados no backend, link WhatsApp).
- **Fase 4 (concluída):** prontuário do paciente com anamnese estruturada imutável (assinatura em papel/tela + hash + sincronização
  de alergias), odontograma SVG permanente/decíduo com histórico e vínculo bidirecional com orçamento, orçamentos com planos
  alternativos, snapshots, descontos/parcelas calculados no backend e aprovação parcial/total transacional, evolução clínica com
  trava de 24 h e adendos. (PDFs da anamnese ficam para o motor de PDF da Fase 5.)
- **Fase 5 (concluída):** motor de PDF offline próprio (PDF 1.4 com paginação, cabeçalho/rodapé da clínica, alerta de alergia e
  assinatura), documentos imutáveis com hash SHA-256 e auditoria, modelos de documento e de WhatsApp editáveis (8 + 6 semeados),
  PDF da anamnese, visualizador interno com zoom/páginas/salvar/imprimir e prévia de WhatsApp preenchida/sanitizada pelo backend.
- **Fase 6 (concluída):** financeiro (contas a receber, pagamentos parciais/agrupados, estornos, despesas e recibos), comissões por
  caixa/competência com repasses e extrato PDF, fechamento de caixa com PDF, estoque/kardex com alertas e widget/gráficos do Painel;
  visualização/impressão dos PDFs pelo motor da Fase 5 (`PdfArtifactModal`).
- **Fase 7 (concluída):** QA de segurança/LGPD e auditoria/logs sem PII, revisão visual/fluidez em 3 resoluções com temas,
  paletas, densidades e reduced motion, build/distribuição portátil (`scripts/build-portable.ps1`, `README.txt`, `SHA256SUMS.txt`,
  ZIP e WebView2 Fixed opcional) e bateria portátil automatizada (`scripts/test-portable.ps1` + `scripts/portable-smoke.mjs`).
- **Fase 8 (concluída):** odontograma anatômico completo (52 dentes, coroa + raízes, 3 vistas, camadas clínicas, fases
  inicial/planejado/executado, congelamento e adendo), prontuário conforme o Manual do Prontuário do Paciente (CFO, 1ª ed., 2026)
  com anamnese em 17 blocos, inventário, exame clínico, diagnóstico, evolução imutável, anexos 2-10 em PDF vetorial, assinatura
  por capacidade civil, retenção legal, trilha de acesso LGPD e cópia integral do prontuário.

Detalhamento de segurança em [`SECURITY.md`](SECURITY.md), portabilidade em [`PORTABILITY.md`](PORTABILITY.md), evolução para
nuvem em [`CLOUD_ROADMAP.md`](CLOUD_ROADMAP.md) e design em [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md).
