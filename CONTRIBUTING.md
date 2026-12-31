# Contribuindo com o OdontoClinic Pro

Obrigado pelo interesse em ajudar! O OdontoClinic Pro é um projeto aberto para **desenvolvedores, designers, cirurgiões-dentistas, recepcionistas, gestores de clínica e qualquer pessoa** interessada em um software odontológico brasileiro, offline-first e que respeite a privacidade dos pacientes.

Você não precisa saber programar para contribuir — veja [Como contribuir sem programar](#como-contribuir-sem-programar).

Ao participar, você concorda em seguir o [Código de Conduta](CODE_OF_CONDUCT.md).

## ⚠️ Antes de qualquer coisa: privacidade e segurança

- **Nunca** publique dados reais de pacientes em Issues, Discussions, Pull Requests, testes, prints, commits ou exemplos: nomes, CPF, RG, telefones, e-mails, endereços, fotografias, exames, prontuários ou PDFs gerados com dados reais.
- **Nunca** envie `data/`, bancos `*.db`/`*.sqlite`, `vault.json`, backups `.ocbackup`, senhas, códigos de recuperação, chaves, tokens ou `.env`.
- **Vulnerabilidades de segurança não devem ser relatadas em Issues públicas.** Siga a [Política de Segurança](SECURITY.md) e use o canal privado do GitHub.
- Use apenas dados fictícios (por exemplo, `Maria da Silva`, `paciente@exemplo.com`, CPFs sintéticos válidos usados nos testes). Se um print mostrar dados de uma clínica real, refaça o print com o ambiente de demonstração.

## Como contribuir sem programar

### Cirurgiões-dentistas, recepcionistas e gestores

Sua experiência de rotina é tão valiosa quanto código. Você pode ajudar:

1. **Relatando fluxos reais** — use o formulário [Sugestão de dentista / recepcionista / conformidade CFO](https://github.com/Sjotinha/odontoclinic-pro/issues/new?template=melhoria_clinica.yml) (ou escolha o modelo na aba **Issues**). Descreva a rotina, o que atrapalha e o que ajudaria — sem dados de pacientes reais.
2. **Revisando termos e documentos** contra as resoluções vigentes do CFO, da Anvisa e a LGPD (ex.: clareza de TCLE, campos obrigatórios de atestado, orientações de receita). Indique a norma e o artigo, quando possível; não copie materiais protegidos por direitos autorais.
3. **Testando usabilidade** em telas e tamanhos diferentes, com tema claro/escuro e em situações reais (agenda cheia, paciente com alergia, orçamento com vários planos).
4. **Melhorando textos** da interface, mensagens de erro e documentação em português claro.
5. **Divulgando** o projeto para colegas e deixando uma ⭐ — isso ajuda outras pessoas a encontrarem o repositório.

### Designers e pessoas de conteúdo

- Propostas de melhoria de UX para fluxos clínicos e de recepção (envie prints/mockups **sem dados reais**).
- Acessibilidade: contraste, navegação por teclado, leitores de tela, `prefers-reduced-motion`.
- Artes de PDF e identidade visual: o estúdio de artes usa o tema padrão **Editorial Clínico** e presets em `crates/shared/src/document_art.rs`.
- Ícones, ilustrações e revisão de textos da documentação.

Abra uma Issue de sugestão ou envie um PR com a proposta (imagens em `docs/assets/`, sem marcas de terceiros).

## Ambiente de desenvolvimento

O alvo principal atual é **Windows** (pacote portátil com WebView2). O núcleo Rust e o frontend também são verificados em **Ubuntu** no CI.

### Pré-requisitos

**Windows (alvo principal)**

- **Visual Studio 2022 Build Tools** com a carga de trabalho **Desenvolvimento com C++** (`VCTools`) e o Windows SDK.
- **Strawberry Perl** (inclui `nasm.exe` em `C:\Strawberry\c\bin`) — necessário para compilar o OpenSSL/SQLCipher estaticamente.
- **Rust** via [rustup](https://rustup.rs/) — o arquivo `rust-toolchain.toml` seleciona `stable-x86_64-pc-windows-msvc` com `clippy` e `rustfmt`.
- **Node.js 20 ou superior** (o CI usa Node 22) e npm.
- **Microsoft Edge WebView2** (Evergreen já vem no Windows 10/11; o build portátil também aceita o Fixed Version Runtime).

**Linux (Ubuntu 22.04/24.04)**

O backend Rust compila e roda os testes no CI em `ubuntu-latest`. Para desenvolver a interface desktop é necessário WebKitGTK 4.1 e as bibliotecas do Tauri 2:

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
  libxdo-dev libssl-dev patchelf build-essential curl wget file perl pkg-config
```

> O `rust-toolchain.toml` fixa o toolchain para Windows (`stable-x86_64-pc-windows-msvc`). Em Linux/macOS use `RUSTUP_TOOLCHAIN=stable cargo ...` (ou instale o toolchain `stable` e exporte a variável) para sobrescrever a seleção.

**macOS**

- Xcode Command Line Tools (`xcode-select --install`), Rust via rustup e Node.js 20+. O suporte de empacotamento portátil (remoção segura de pendrive, impressão via Windows e WebView2) é específico do Windows; o restante do núcleo é multiplataforma.

### Instalação e comandos

Frontend:

```bash
cd apps/desktop
npm ci
npm run typecheck     # tsc --noEmit
npm test              # vitest run
npm run build         # tsc --noEmit && vite build
npm run tauri dev     # janela Tauri em desenvolvimento
```

Rust (a partir da raiz):

```powershell
# Windows: scripts\cargo.cmd carrega MSVC + Perl/NASM + Rust e chama o cargo
.\scripts\cargo.cmd check --workspace --all-targets
.\scripts\cargo.cmd test --workspace
.\scripts\cargo.cmd clippy --workspace --all-targets -- -D warnings

# Linux/macOS (com o toolchain stable disponível)
RUSTUP_TOOLCHAIN=stable cargo check --workspace --all-targets
RUSTUP_TOOLCHAIN=stable cargo test --workspace
RUSTUP_TOOLCHAIN=stable cargo clippy --workspace --all-targets -- -D warnings
```

Gate completo no Windows (frontend + Rust + build do app com `custom-protocol`):

```powershell
.\scripts\gate1.ps1
```

O primeiro build Rust compila SQLCipher e OpenSSL estaticamente e pode levar vários minutos.

### Rodando com dados de demonstração

O aplicativo não acompanha banco de dados pronto — cada instalação cria `data/odontoclinic.db` e `data/vault.json` ao concluir o assistente inicial. Para capturas e testes manuais:

1. Rode `npm run tauri dev` ou compile com `.\scripts\cargo.cmd build -p odontoclinic-desktop --features custom-protocol`.
2. Crie uma clínica fictícia no assistente (ex.: `Clínica Sorriso Modelo`, usuário `helena`, senha forte de teste).
3. Cadastre dentistas, pacientes com CPFs sintéticos, procedimentos, um orçamento e agendamentos do dia. O formulário de dados fictícios não é obrigatório para contribuir com código.

## Fluxo de contribuição com código

1. **Abra uma Issue** (ou comente em uma existente) antes de mudanças grandes, para alinhar o escopo. Para correções pequenas, pode ir direto ao PR.
2. Faça um **fork** e crie uma branch descritiva a partir da `main`:
   - `feat/agenda-encaixe`
   - `fix/pdf-rodape-paginas`
   - `docs/guia-instalacao`
3. Faça commits pequenos e focados. Use **Conventional Commits** (em português ou inglês, com acentos no corpo quando ajudar):
   - `feat: adiciona filtro por dentista na agenda`
   - `fix: corrige contagem de páginas em contrato de 2 vias`
   - `docs: atualiza guia de contribuição`
   - `test: cobre fallback de logo sem asset`
   - `refactor:`, `chore:`, `ci:` conforme o caso.
4. Rode as verificações locais (veja abaixo), abra o PR preenchendo o modelo e linked a Issue relacionada (`Closes #123`).
5. Aguarde a revisão. Pelo menos uma aprovação e o CI verde são necessários para o merge.

### Verificações antes de abrir o PR

- [ ] `npm run typecheck` (em `apps/desktop`)
- [ ] `npm test` (vitest)
- [ ] `npm run build`
- [ ] `cargo check --workspace --all-targets`
- [ ] `cargo test --workspace`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] Se mexeu em UI/PDF: conferência visual (temas claro e escuro, A4/A5, com e sem logo) e prints sem dados reais.
- [ ] Se mudou schema: migração nova aditiva em `migrations/sqlite/` **e** espelho em `migrations/postgres/`, registrada em `crates/infrastructure/src/db.rs`, sem alterar dados de usuários existentes.
- [ ] Documentação atualizada (`docs/PROGRESS.md`, `docs/ARCHITECTURE.md`, `README.md` quando aplicável).

## Regras arquiteturais do projeto

Estas regras não são estilo: são requisitos de segurança, conformidade e portabilidade. PRs que as violem não serão aceitos sem justificativa técnica forte.

1. **Fonte de verdade no backend Rust.** Regras de negócio, permissões (RBAC), cálculos financeiros, validações e conformidade vivem em `crates/application` / `crates/domain`. O React apenas apresenta e coleta dados; esconder um botão nunca substitui a verificação no backend.
2. **Dinheiro em centavos `i64`; percentuais em pontos-base (`bps`) `i64`.** Nunca use `f32`/`f64` para valores monetários ou percentuais. A formatação para `R$` fica no frontend (`Intl.NumberFormat('pt-BR')`) e em `format_brl` no backend.
3. **Datas e horários:** armazenamento em UTC ISO-8601; exibição e regras de agenda em `America/Sao_Paulo` (`DD/MM/AAAA`).
4. **Identidade:** UUID v4 em texto para registros sincronizáveis; nada de `AUTOINCREMENT` como identidade de negócio.
5. **SQLCipher sempre.** O banco só abre com a DEK embrulhada no cofre (`vault.json`, Argon2id + XChaCha20-Poly1305); PRAGMAs obrigatórios definidos em `crates/infrastructure/src/db.rs`; nunca use outro driver SQLite ou remova o `PRAGMA cipher_version` de verificação.
6. **Sem hard delete de prontuário.** Anamnese, evoluções, documentos emitidos e anexos CFO são imutáveis; correções acontecem por adendo/retificação com motivo e auditoria. `DELETE` direto em tabelas clínicas é bloqueado por triggers.
7. **Documentos emitidos são imutáveis e com snapshot.** Cada emissão grava `pdf_blob`, `pdf_sha256`, `theme_snapshot_json` e `logo_asset_sha256`. Reimpressões reutilizam o PDF armazenado — nunca regeram a partir do tema/logo atuais.
8. **Travas legais CFO 2026 não são desabilitáveis.** Notificação B sempre azul, A4 e com orientação do talonário SNCR; Contrato sempre com rubricas "Rubrica Contratante" e "Rubrica Contratada" em todas as páginas; TCLE sempre A4; identificação de PF/PJ + EPAO + RT + CRO-UF; endereço em receitas; finalidade em atestados.
9. **Privacidade:** logs técnicos, auditoria, backups de teste e exemplos nunca contêm PII, senhas, códigos de recuperação ou conteúdo clínico. Dados de pacientes são criptografados em repouso.
10. **Migrações aditivas e versionadas.** Nunca edite uma migração já publicada; crie a próxima (`0017_...`). SQLite e Postgres andam juntos. Testes usam bancos temporários.
11. **Backup/restauração:** `.ocbackup` v2 embute o banco SQLCipher e os assets de branding (`data/assets/branding/`) com SHA-256 por arquivo; mantenha leitura retrocompatível de backups v1.
12. **Frontend:** React + TypeScript + Vite + Tailwind; sem dependências de rede em tempo de execução (fontes empacotadas via `@fontsource-variable`); acessibilidade e `prefers-reduced-motion` respeitados; PT-BR na interface.
13. **Upload de logo:** apenas PNG/JPG/WebP/SVG até 5 MB, validados por MIME e magic bytes no backend; SVG é sanitizado antes de gravar (sem `<script>`, `<foreignObject>`, `on*`, `javascript:` ou URLs externas em `href`/`xlink:href`).
14. **Sem dados ou materiais de terceiros no repositório.** O manual de referência do CFO em `docs/referencias/` é ignorado pelo Git e não deve ser commitado; não inclua PDFs, e-books, imagens ou trechos protegidos.

## Testes e qualidade

- Testes Rust: unitários nos crates e integração em `crates/infrastructure/tests/phase*.rs` (incluindo `phase9_document_art.rs`). Use dados sintéticos e ambientes temporários.
- Testes de frontend: Vitest + Testing Library em `apps/desktop/src/**/*.test.ts(x)`.
- O CI (`.github/workflows/ci.yml`) roda frontend (Node 22) e backend Rust no Ubuntu com cache Cargo em todo PR e push na `main`.

## Licença

O OdontoClinic Pro é distribuído sob a **Licença MIT** (veja [`LICENSE`](LICENSE)). Ao enviar um Pull Request, você concorda que sua contribuição será incorporada sob a mesma licença e declara ter o direito de licenciá-la.

## Dúvidas?

Abra uma Issue de dúvida usando o formulário de **Sugestão de Funcionalidade / Melhoria Técnica** (seção própria para perguntas) ou inicie uma Discussão quando habilitada. Para segurança, use o canal privado descrito em [SECURITY.md](SECURITY.md).
