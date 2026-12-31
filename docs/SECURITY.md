# OdontoClinic Pro — Segurança

Este documento descreve os controles de segurança implementados nas Fases 1 a 7 e as regras que todas as fases seguintes devem manter.

## Modelo de ameaça (resumo)

- **Perda/roubo do pendrive ou do computador:** o arquivo do banco é inútil sem a chave. O `vault.json` também é inútil sem a
  senha (ou código de recuperação) do administrador, pois a chave-mestra do banco nunca é gravada em claro.
- **Outro processo na mesma máquina:** o lock de instância impede duas instâncias simultâneas; os dados em repouso permanecem
  criptografados; em memória, a chave só existe durante a sessão destravada.
- **Uso indevido por perfil:** RBAC aplicado no backend; recepção e dentista não conseguem chamar operações administrativas nem
  acessar auditoria/backups.
- **Adulteração de registros:** auditoria, movimentos de estoque e documentos emitidos são protegidos por triggers no banco.
- **Vazamento por logs:** logs técnicos nunca contêm senha, código de recuperação, CPF, nomes de pacientes ou qualquer PII.

## Criptografia em repouso

### Banco de dados — SQLCipher
- Compilado com `bundled-sqlcipher-vendored-openssl` (OpenSSL estático); `PRAGMA cipher_version` é obrigatório na abertura
  (se ausente, a aplicação recusa abrir o banco).
- Chave aplicada por `PRAGMA key = "x'<hex>'"` com a **DEK** (chave de dados aleatória de 256 bits) antes de qualquer leitura.
- PRAGMAs obrigatórios: `foreign_keys=ON`, `busy_timeout=5000`, `journal_mode=DELETE`, `synchronous=FULL`, `secure_delete=ON`,
  `temp_store=MEMORY`. Sem `-wal`/`-shm` (mídia removível).

### Envelope encryption (`data/vault.json`)
- **DEK:** 32 bytes aleatórios do CSPRNG do sistema (`OsRng`), gerada no setup; nunca é gravada em claro.
- **KEK:** derivada de senha ou código de recuperação por **Argon2id** — produção: 64 MiB, 3 iterações, paralelismo 1, salt
  16 bytes aleatório por slot; testes: 1 MiB, 1 iteração, 1 paralelismo.
- **Wrap:** **XChaCha20-Poly1305** (nonce 24 bytes aleatório por gravação) envolvendo a DEK.
- `vault.json` contém apenas: versão, nome da clínica, e slots `PASSWORD` e `RECOVERY` com `id` do usuário, `username`,
  `display_name`, `role`, sal, parâmetros e ciphertext. Nunca contém senha, código ou DEK.
- **Código de recuperação:** 20 bytes aleatórios → 40 caracteres hexadecimais exibidos em 10 grupos de 4 (`XXXX-XXXX-...`) **uma
  única vez** (setup e recuperação). A normalização aceita minúsculas, sem hífens ou com espaços.
- **Senhas:** hash Argon2id adicional na tabela `users` (defesa em profundidade; verificado após abrir o banco). A autenticação
  criptográfica real é o unwrap da DEK.
- **Troca de senha:** re-envolve a mesma DEK com novo salt/KEK e grava o cofre atomicamente (temp + `sync_all` + rename); o hash
  do banco é atualizado em seguida (rollback do cofre em caso de falha).
- **Recuperação de acesso:** disponível apenas para o usuário administrador vinculado ao slot de recuperação e sem sessão ativa;
  redefine senha, rotaciona o código de recuperação (o antigo é invalidado) e fecha o banco ao final.

> Em memória, a DEK é mantida em `Zeroizing<[u8; 32]>`. Ao bloquear, encerrar ou remover, a conexão é fechada e a chave é
> descartada/zerizada. Rust não garante eliminação física de cópias em swap, mas não há gravação em disco da chave em claro.

## Sessão, bloqueio e encerramento

- `AppCore` mantém `session` em memória; toda operação protegida chama `require_authenticated`, que verifica o timeout de
  inatividade **antes** de executar.
- `auto_lock_minutes` (1, 3, 5, 10, 15 ou 30 min; padrão 5) fica em `data/settings.json` e é aplicado no backend.
- Bloqueio (manual via botão/`Ctrl+L`, por inatividade no `heartbeat`, ou expiração percebida em qualquer comando): audita `LOCK`
  com o usuário, fecha o banco, descarta a DEK e limpa a sessão.
- **Setup:** ao final não abre sessão; o usuário faz login em seguida. Se a gravação do cofre falhar, o banco é removido
  (rollback).
- **Falhas de login:** tentativa com usuário inexistente ou senha errada retorna sempre `INVALID_CREDENTIALS` (sem distinguir os
  casos). Falhas ocorridas com o banco fechado ficam em memória e são persistidas como `LOGIN_FAIL` no próximo login bem-sucedido
  (a auditoria nunca é gravada em claro fora do banco).
- **Encerramento seguro:** fechar a janela (`CloseRequested`) ou sair do app chama `AppCore::shutdown`: backup automático se
  `backup_on_exit` estiver ativo, auditoria `LOGOUT`, fecha banco, zera chaves e libera o `InstanceLock`.
- **Remoção segura:** `full_integrity_check` → backup opcional “pre-remocao” → auditoria `SAFE_REMOVE` → fecha banco/descarta
  chaves → libera o lock de instância → tenta `FSCTL_LOCK_VOLUME` / `FSCTL_DISMOUNT_VOLUME` / `IOCTL_STORAGE_EJECT_MEDIA` no
  volume. Em disco fixo/rede, apenas informa que não há mídia removível a ejetar.

## RBAC

Matriz em `crates/domain/src/role.rs`; aplicada por `AppCore::require_permission`.

| Recurso | ADMINISTRADOR | DENTISTA | RECEPCAO |
|---|---|---|---|
| Auditoria, backups, remoção segura, preferências locais, usuários, tabelas de preço (gestão), comissões (gestão), estoque (gestão), despesas/caixa (gestão), documentos (modelos), WhatsApp (modelos), configurações da clínica | sim | não | não |
| Anamnese, odontograma, evolução clínica, exame clínico, diagnóstico, orçamento (gerir/aprovar) | sim | sim | não (recepção só visualiza orçamentos) |
| Pacientes: dados clínicos e complementares CFO | sim | sim | não (apenas dados administrativos e alertas básicos) |
| Anexos CFO 2-10 e PDF do odontograma (ver / emitir, revogar) | ver e emitir | ver e emitir | somente ver anexos (sem emitir/revogar) |
| Cópia integral do prontuário (LGPD) | sim | sim (`documents.issue` + `patients.view_clinical`) | não |
| Trilha de acesso ao prontuário e retenção | auditoria só admin (`audit.view`); retenção clínica | somente retenção (sem trilha) | não |
| Dados CFO da clínica (CNPJ, CRO, EPAO, CNES, RT) | sim (`settings.clinic_manage`) | não | não |
| Agenda (ver/gerir), pacientes (gerir), documentos (ver), WhatsApp (usar) | sim | agenda/gerente conforme matriz | sim |
| Financeiro (ver; registrar pagamentos) | sim | somente ver | ver e registrar pagamentos |
| Caixa (ver; abrir/fechar; pagar despesas) | ver e gerir | somente ver | somente ver |
| Comissões (ver próprias; gerir/repasse/extrato) | ver e gerir | somente as próprias (`commissions.view_own`; outro dentista → `FORBIDDEN`) | não |
| Estoque (ver; cadastrar/movimentar) | ver e gerir | somente ver (`inventory.view`) | não |
| Trocar a própria senha | sim | sim | sim |

A interface esconde itens sem permissão, mas o backend sempre revalida — chamar um comando proibido retorna `FORBIDDEN` e a sessão
continua ativa. Comissões e extrato de um dentista só podem ser acessados por ele próprio ou pelo administrador (`commission_scope`).
Na Fase 8, `clinic_cfo_save` exige `settings.clinic_manage`; anexos CFO exigem `documents.view` (leitura) e `documents.issue`
(escrita/emissão/revogação); a cópia integral exige `documents.issue` + `patients.view_clinical`; a trilha de acesso ao prontuário
exige `audit.view` (administrador); o PDF do odontograma exige `documents.issue` + `odontogram.view`.

## Auditoria

- Tabela `audit_logs` append-only: triggers bloqueiam `UPDATE` e `DELETE` (erro “append-only”).
- Eventos da Fase 1: `SETUP`, `LOGIN`, `LOGIN_FAIL`, `LOGOUT`, `LOCK`, `CHANGE_PASSWORD`, `RECOVER_ACCESS`, `BACKUP`, `RESTORE`,
  `SAFE_REMOVE`, `UPDATE` (preferências locais), `UNLOCK` (reservado).
- Registros nunca contêm senhas, códigos de recuperação, chaves, CPF ou conteúdo clínico.
- Fase 7: `summary`/`before_json`/`after_json` não carregam nome/CPF de paciente, nome de profissional, motivo de cancelamento,
  observações/referências livres, descrição de despesa ou nome de item de estoque; usam ids, códigos, status, valores, contagens e
  recibos (ver “Logs técnicos”). O histórico clínico/financeiro do próprio registro continua guardando o conteúdo necessário.
- Fase 8: acessos ao prontuário são registrados em `audit_logs` com entidade `patient_record_access` e ações `VIEW`/`CREATE`/
  `UPDATE`/`EXPORT_PDF` (mais a finalidade da cópia integral, exigida pelo backend), auditadas também em `patient_access_audit` e
  `issued_document`; anexos CFO emitidos/revogados, odontograma congelado/em adendo, evolução retificada e PDFs gerados são auditados
  sem conteúdo clínico livre nas descrições.
- Consulta apenas por `audit.view` (administrador), com limite 1–500, ordenada do mais recente para o mais antigo.
- `restore_backup` audita `RESTORE` **após** a troca e a reabertura do banco; o backup contém o histórico até o momento em que
  foi gerado.

## Backups e restauração

- Container `.ocbackup`: magic `OCBKP1\0\0` + tamanho do cabeçalho (u32 LE) + manifesto JSON (`format`, `created_at`, `reason`,
  `app_version`, `db_sha256`, `db_size_bytes`, `clinic_name`) + bytes do banco SQLCipher.
- Criação: cópia online pela API de backup do SQLite/SQLCipher para arquivo temporário em `data/backups/`, validação abrindo a
  cópia com a DEK + `integrity_check` completo + leitura de `clinic_settings`, leitura dos bytes, cálculo de SHA-256, gravação
  atômica do container e revalidação; rotação mantém os N mais recentes (`backup_rotation`, 1–100).
- Restauração: valida nome do arquivo (sem caminho, `..`, caracteres estranhos), lê e valida container/SHA-256; extrai o banco
  para temporário em `data/`, verifica abertura com a DEK atual + integridade completa + presença de `clinic_settings`; cria
  backup “pre-restauracao”; captura os hashes de senha atuais, fecha a conexão, substitui o banco e sidecars, reabre, roda
  `quick_check` e ressincroniza os hashes de senha dos usuários existentes (o cofre atual permanece válido). Se qualquer validação
  falhar antes da troca, o banco atual não é tocado.

## Logs técnicos

- `logs/app-YYYY-MM-DD.log`, rotação diária, apenas eventos técnicos com códigos (`APP_START`, `MIGRATION_APPLIED`, `SETUP_OK`,
  `AUTH_LOGIN_OK`, `AUTH_RECOVER_OK`, `AUTH_CHANGE_PASSWORD_OK`, `BACKUP_OK`, `RESTORE_OK`, `SAFE_REMOVE_READY`,
  `APP_SHUTDOWN_CLEAN`, etc.).
- Nunca registrar: senha, código de recuperação, DEK/KEK, CPF, nome/telefone/e-mail de paciente, diagnóstico, anamnese. Usuário é
  referenciado apenas por papel (`role = "ADMINISTRADOR"`).
- Teste automatizado `crates/infrastructure/tests/logging_redaction.rs` cobre setup/login/troca de senha, backup, remoção segura
  e também operações das Fases 2 a 6 (dentista, paciente com CPF/e-mail/telefone, orçamento aprovado com comissão de competência,
  caixa, conta a receber, pagamento com recibo/PDF, despesa paga, fechamento de caixa e estoque), garantindo que segredos, nomes,
  CPF, e-mails, telefones, referências/observações e nomes de itens/orçamentos não aparecem nos logs.
- Revisão da Fase 7: não há `println!`/`eprintln!` de dados de negócio no código de produção (apenas o fallback de caixa de erro
  nativa em plataformas não-Windows e o `println!` de build script); o frontend não usa `console.*`.
- **Auditoria sem PII (Fase 7):** as ações das Fases 2–6 foram revisadas e as trilhas deixaram de copiar dados pessoais/textos
  livres para `summary`/`before_json`/`after_json`: cadastro, edição, arquivamento e restauração de paciente; alertas; dentistas
  (nome removido, mantidos CRO/ativo/comissão); agendamentos e bloqueios (histórico clínico continua com nomes/motivo, mas a
  auditoria grava apenas data/hora, ids e status, com `has_cancel_reason` em vez do texto); estorno (motivo livre substituído por
  `has_reason`); despesas e estoque (categoria/unidade/quantidades em vez de descrição/nome do item); configuração inicial e
  dados da clínica (sem nome da clínica); usuários (sem `display_name`). A auditoria mantém `entity_id`, códigos, status, valores,
  contagens, recibos, ids de pagamento/caixa, nomes de catálogo (procedimento/tabela de preço) e o `username` para
  responsabilização. O smoke portátil confirma que `audit_list` não contém nome nem CPF do paciente criado/restaurado.

## Superfície desktop (Tauri)

- CSP restritiva em `tauri.conf.json` (produção): `default-src 'self'`, sem scripts remotos, sem `connect-src` externo; apenas
  `ipc:`/`http://ipc.localhost` e assets locais (`data:`/`blob:` para imagens/PDFs). A Fase 7 removeu as origens de
  desenvolvimento (`ws://localhost:1420`, `http://localhost:1420`) da CSP de produção e adicionou `base-uri 'self'`,
  `form-action 'none'` e `frame-ancestors 'none'`; o `devCsp` mantém o Vite/HMR apenas para desenvolvimento.
- Capabilities mínimas: `core:default` e `core:window:allow-close`; nenhum plugin de shell/fs/http exposto ao frontend.
- Comandos Tauri são finos e executam trabalho pesado em `spawn_blocking`, evitando travar a UI durante Argon2id/backup.
- WebView2: usa Evergreen por padrão; se houver Fixed Version em `runtime/`, `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` é definido
  antes de o Tauri iniciar.
- O aplicativo não faz requisições de rede: todo o tráfego é IPC local; a única abertura externa é o link `https://wa.me/...`
  (ou `https://api.whatsapp.com/...`) disparado explicitamente pelo usuário em `whatsapp_open`, após revalidação do prefixo.
- `pdf_artifact_save`/`pdf_artifact_print` aceitam apenas nomes `.pdf` simples (ASCII alfanumérico, `.`, `-`, `_`, ≤ 180 chars,
  sem caminho) e conteúdo que comece com `%PDF-` dentro do limite de tamanho, gravando em `data/documents` de forma atômica e
  auditando `EXPORT_PDF`/`PRINT`.

## LGPD e boas práticas operacionais

- **Dados armazenados localmente (sem nuvem, sem telemetria, sem sincronização):**
  - `data/odontoclinic.db` (SQLCipher/AES-256): cadastros de pacientes (nome, CPF, contatos, endereço, notas, dados
    complementares CFO), alertas clínicos, anamnese (estruturada e CFO), odontograma em camadas, evoluções, exame clínico,
    diagnósticos, orçamentos, anexos CFO (rascunhos/emitidos/revogados com PDF e snapshot), documentos emitidos (PDF em BLOB),
    agenda, financeiro (contas a receber, pagamentos, despesas, comissões), estoque/kardex e auditoria (incluindo a trilha
    `patient_record_access`). É o único local com dados pessoais/clínicos/financeiros e fica cifrado em repouso.
  - `data/vault.json`: nome da clínica e slots `PASSWORD`/`RECOVERY` com `id`, `username`, `display_name`, `role`, sal e
    ciphertext da DEK. Não contém senha, código de recuperação nem a DEK em claro.
  - `data/settings.json`: preferências não sensíveis (aparência, timeout, retenção de backup, backup ao sair).
  - `data/assets/`: logotipos e assinaturas de clínica/profissionais (imagens).
  - `data/documents/`: cópias de PDFs gerados (documentos, recibos, fechamentos, extratos) — **não são criptografados**; orientar
    o usuário a proteger a pasta/pendrive.
  - `data/backups/`: containers `.ocbackup` com o banco SQLCipher (protegido pela mesma DEK/cofre).
  - `logs/app-YYYY-MM-DD.log`: apenas códigos técnicos e ids, sem PII/segredos.
- **Minimização e finalidade:** os dados são usados apenas para operação clínica, financeira e legal da própria clínica; não há
  envio automático a terceiros. A abertura de WhatsApp é uma ação manual do usuário (o link contém mensagem e telefone e é
  aberto no navegador padrão).
- **Controle de acesso:** perfis individuais (não compartilhar login), senha forte, bloqueio automático (`1–30 min`), bloqueio
  manual (`Ctrl+L`), RBAC no backend, auditoria append-only das ações administrativas/financeiras. O código de recuperação deve
  ser guardado **fora** do pendrive, em local seguro.
- **Direitos do titular:** consulta e correção de dados via cadastro do paciente e prontuário; portabilidade/entrega de cópias
  via emissão/salvamento de PDFs, de documentos do paciente e da cópia integral do prontuário (`patient_record_export`, com
  finalidade obrigatória, PDF arquivado/auditado e registro na trilha de acesso); exclusão definitiva não é automática - arquivar o
  paciente remove-o da operação, mas registros clínicos e financeiros devem ser mantidos pelos prazos legais de guarda aplicáveis
  (prontuário e obrigações fiscais), com a auditoria preservada. Nenhum registro salvo pode ser apagado/ocultado: correções de
  evolução/odontograma são feitas somente por adendo ou retificação com motivo, data, autor e auditoria (FAQ 08 do manual CFO).
- **Retenção do prontuário:** Lei 13.787/2018 - mínimo de 20 anos a partir do último registro; pacientes menores de idade -
  mínimo de 10 anos após completar 18 anos (Parecer CFO 125/92), o que equivale a 28 anos da data de nascimento quando posterior
  ao prazo geral; postura recomendada: guarda vitalícia. O cálculo é feito pelo backend (`patient_retention`) e exibido na aba de
  auditoria/retenção. Avalie a base legal e os prazos com o responsável legal da clínica (DPO/advogado).
- **Resposta a incidentes (perda/roubo do pendrive, vazamento de arquivo exportado, suspeita de acesso indevido):** bloquear a
  sessão, trocar a senha do administrador (re-embrulha a DEK), rotacionar o código de recuperação, desativar usuários
  suspeitos, restaurar backup íntegro se necessário, revisar a Auditoria, preservar logs/backups e, quando aplicável, comunicar
  titulares/ANPD conforme a LGPD. Como o banco é cifrado e o cofre depende da senha/código, a perda do pendrive sem credenciais
  não expõe o conteúdo; PDFs copiados em `data/documents/` não são cifrados.
- **Recomendações operacionais:** backup frequente e cópia periódica da pasta `data/` (banco + `vault.json` + `backups/`) para
  outra mídia guardada em local seguro; não usar o mesmo usuário para várias pessoas; revisar periodicamente usuários ativos e
  permissões; verificar o `SHA256SUMS.txt` da distribuição portátil antes de instalar/copiar.
- Modelos clínicos exibem aviso de revisão profissional e não substituem julgamento clínico.

## Verificação automatizada (Fases 1 a 8)

- `crates/shared`, `crates/domain`, `crates/application` (cripto, cofre, dinheiro/percentual, CPF, telefone, dente, RBAC, tempo,
  motor PDF, validação de modelos/placeholders).
- `crates/infrastructure`: unidade (caminhos, lock, migrações v1–v6, container) e integração:
  - `tests/phase1_integration.rs`: setup criptografado, rollback, falhas de login auditadas, auditoria append-only, recuperação
    rotacionando código, troca de senha, auto-bloqueio por inatividade, RBAC bloqueando recepção, backup/restauração com
    adulteração rejeitada e credenciais preservadas, rotação de backups, remoção segura + shutdown, cofre corrompido, banco de
    outra instalação, preferências.
  - `tests/phase2_integration.rs` a `tests/phase5_integration.rs`: cadastros/RBAC/busca sem acentos, agenda/conflitos/encaixe,
    anamnese/odontograma/orçamentos/evolução, documentos/PDF/alergia/assinaturas/WhatsApp.
  - `tests/phase6_integration.rs`: contas a receber, pagamentos parciais/agrupados, estornos, caixa/despesas, comissões
    caixa x competência, repasses/extratos, estoque/kardex/alertas e RBAC financeiro/estoque, com auditoria sem PII.
  - `tests/phase8_cfo_integration.rs`: anamnese CFO (blocos, inventário, declaração, capacidade civil e a rogo, alerta de
    alergia), odontograma em camadas/congelamento/adendo/descritivo/PDF vetorial, orçamento → planejado → evolução → executado
    com imutabilidade/retificação, anexos CFO 2-10 (modelos, rascunho, emissão em PDF, duas vias, declarações de paciente x
    acompanhante, autorização de imagem de menor, revogação, recibo via única) e LGPD (retenção, trilha de acesso, exportação
    da cópia integral e RBAC).
  - `tests/logging_redaction.rs`: logs técnicos não contêm segredos/PII nem dados das operações das Fases 2 a 6.
