# Pull Request

## 📌 Objetivo

<!-- Descreva em 1–3 frases o que este PR resolve e por quê. Link a Issue: "Closes #123" -->

Closes #

## 🧩 O que mudou

<!-- Liste as principais alterações (arquivos/módulos e decisões relevantes). -->

- 

## 🏷️ Tipo de mudança

- [ ] `feat` — nova funcionalidade
- [ ] `fix` — correção de bug
- [ ] `docs` — documentação
- [ ] `refactor` — refatoração sem mudança de comportamento
- [ ] `test` — testes
- [ ] `ci` / `build` — CI, build ou dependências
- [ ] `chore` — manutenção

## 🖼️ Capturas de tela (obrigatório se alterar UI/PDF)

<!-- Anexe prints dos temas Claro e Escuro, A4/A5 e com/sem logo quando aplicável. Use SOMENTE dados fictícios — nunca pacientes reais. -->

- [ ] Não se aplica (sem mudança visual)
- [ ] Anexei capturas **com dados fictícios** (Claro/Escuro quando aplicável)

## ✅ Testes executados

- [ ] `cd apps/desktop && npm run typecheck`
- [ ] `cd apps/desktop && npm test` (vitest)
- [ ] `cd apps/desktop && npm run build`
- [ ] `cargo check --workspace --all-targets`
- [ ] `cargo test --workspace`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `.\scripts\gate1.ps1` (Windows) ou equivalente em Linux com `RUSTUP_TOOLCHAIN=stable`
- [ ] Testes novos/atualizados para o comportamento alterado

## 🔐 Checklist de privacidade, segurança e arquitetura

- [ ] **Sem dados reais:** nenhum nome, CPF, telefone, e-mail, endereço, foto, exame, prontuário, PDF real, banco `*.db`, `vault.json`, backup `.ocbackup`, senha, token ou `.env` foi incluído em código, testes, prints ou commits.
- [ ] **Sem material de terceiros:** não incluí `docs/referencias/`, PDFs/e-books protegidos, imagens ou trechos com direitos autorais.
- [ ] **Regras no backend:** toda regra de negócio, permissão e validação vive no Rust (o React não é fonte de verdade). 
- [ ] **Valores e datas:** dinheiro em centavos `i64`, percentuais em `bps`, UUIDs v4, timestamps UTC e exibição em `America/Sao_Paulo`.
- [ ] **Imutabilidade:** não introduzi hard delete de prontuário; documentos emitidos continuam imutáveis com `pdf_blob`, `theme_snapshot_json` e `logo_asset_sha256`.
- [ ] **Travas legais CFO:** Notificação B azul/A4/SNCR, rubricas de Contrato em toda página, TCLE A4 e demais travas permanecem intactas e testadas.
- [ ] **Migrações:** se houve mudança de schema, criei migração aditiva em `migrations/sqlite/` **e** `migrations/postgres/` e registrei em `crates/infrastructure/src/db.rs`.
- [ ] **RBAC/segurança:** novos comandos IPC/rotas têm verificação de permissão no backend e não ampliam a superfície sem necessidade.
- [ ] **Sem regressões de privacidade:** logs e auditoria continuam sem PII/segredos.
- [ ] **Documentação atualizada:** `README.md`, `docs/ARCHITECTURE.md`, `docs/PROGRESS.md` e/ou `docs/SECURITY.md` quando aplicável.

## 📝 Notas para revisão

<!-- Decisões de design, trade-offs, migrações, riscos, como testar manualmente. -->
