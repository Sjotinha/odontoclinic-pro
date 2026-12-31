<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/assets/banner-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="./docs/assets/banner-light.svg">
  <img alt="OdontoClinic Pro — Gestão odontológica completa, offline-first e open-source em conformidade com o CFO" src="./docs/assets/banner-light.svg" width="100%" />
</picture>

**Gestão odontológica completa, offline-first e open-source — feita para a realidade das clínicas brasileiras.**

[![Versão](https://img.shields.io/badge/vers%C3%A3o-0.1.0-0F5257?style=flat-square)](docs/PROGRESS.md)
[![Status](https://img.shields.io/badge/status-em%20desenvolvimento%20ativo-1B7A80?style=flat-square)](docs/PROGRESS.md)
[![Plataforma](https://img.shields.io/badge/plataforma-Windows%20(port%C3%A1til)-0F5257?style=flat-square)](#como-rodar)
[![Núcleo](https://img.shields.io/badge/n%C3%BAcleo%20Rust-Linux%20%7C%20macOS%20%7C%20Windows-1B7A80?style=flat-square)](#como-rodar)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-000000?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![React 19](https://img.shields.io/badge/React-19-087EA4?style=flat-square&logo=react&logoColor=white)](apps/desktop/package.json)
[![LGPD](https://img.shields.io/badge/LGPD-privacidade%20desde%20a%20arquitetura-C8B496?style=flat-square)](#conformidade)
[![CFO](https://img.shields.io/badge/prontu%C3%A1rio-conformidade%20CFO-0F5257?style=flat-square)](#conformidade)
[![Offline](https://img.shields.io/badge/offline-first-sem%20telemetria-1B7A80?style=flat-square)](#-por-que-o-odontoclinic-pro)
[![Contribuições](https://img.shields.io/badge/contribui%C3%A7%C3%B5es-bem--vindas-0F5257?style=flat-square)](CONTRIBUTING.md)
[![Licença](https://img.shields.io/badge/licen%C3%A7a-MIT-0F5257?style=flat-square)](LICENSE)

[**Funcionalidades**](#funcionalidades) · [**Capturas de tela**](#capturas) · [**Arquitetura**](#arquitetura) · [**Como rodar**](#como-rodar) · [**Roadmap**](#roadmap) · [**Contribuir**](#como-contribuir) · [**Segurança**](#seguranca) · [**Conformidade**](#conformidade)

</div>

---

## 💡 Por que o OdontoClinic Pro?

O OdontoClinic Pro nasceu de uma ideia simples: **uma clínica odontológica não deveria depender de internet, de assinaturas mensais caras ou de servidores de terceiros para cuidar de prontuários, agenda e documentos legais dos seus pacientes.**

É um aplicativo **desktop portátil** (roda direto de uma pasta ou pendrive, sem instalação), com o banco de dados **criptografado no próprio dispositivo** e toda a lógica de negócio, permissões e conformidade vivendo no backend em Rust — não apenas escondida na interface.

- 🔌 **Offline de verdade:** funciona 100% sem conexão; não há telemetria, rastreamento nem chamadas de rede em tempo de execução.
- 🔐 **Privacidade por arquitetura:** banco SQLCipher com chave de 256 bits protegida por senha (Argon2id + XChaCha20-Poly1305), RBAC no backend, auditoria append-only e logs sem dados pessoais.
- 🦷 **Feito para o Brasil:** prontuário alinhado às exigências do **CFO**, travas legais nos PDFs, retenção conforme a **LGPD** e a Lei 13.787/2018, datas em `America/Sao_Paulo` e interface em PT-BR.
- 🎨 **Documentos com identidade:** estúdio de artes com 5 presets, logo próprio, marca d'água, 12 tipos de documento em A4/A5/A4 2-up — com PDFs emitidos **imutáveis** e snapshot de tema/logo.
- ✍️ **Aberto à comunidade:** código-fonte livre, contribuições de dentistas, recepcionistas, designers e desenvolvedores são bem-vindas.

> [!NOTE]
> O projeto está em **desenvolvimento ativo (v0.1.0)**. As Fases 1 a 8 e o Lote 9 (artes de PDF, branding e backup v2) já foram concluídos e validados pelo Gate 1 — veja o histórico completo em [`docs/PROGRESS.md`](docs/PROGRESS.md).

---

<a name="funcionalidades"></a>

## ✨ Funcionalidades

<table>
<tr>
<td valign="top" width="50%">

### 🔐 Acesso, segurança e portabilidade
- Assistente inicial: clínica, administrador, usuário e senha forte
- Código de recuperação (10 grupos de 4 caracteres) exibido uma única vez
- Cofre de chaves `vault.json` (DEK 256 bits, Argon2id, XChaCha20-Poly1305)
- RBAC no backend: **Administrador, Dentista, Recepção e Técnico/QA** (permissões dedicadas por ação)
- Bloqueio de tela manual (`Ctrl+L`), por inatividade (1–30 min) e aviso de bloqueio iminente
- Banco **SQLCipher** com `journal_mode=DELETE`, `synchronous=FULL`, `foreign_keys=ON`
- Auditoria **append-only** (triggers no banco) e trilha de acesso ao prontuário (LGPD)
- Backup `.ocbackup` v2 (banco + assets de branding, SHA-256 por arquivo) e restauração com backup de segurança pré-restauração
- **"Preparar para remover pendrive":** integridade, backup opcional, fecha o banco, libera o lock e tenta ejetar o volume
- Instância única por pasta portátil e caminhos relativos ao executável
- Diagnóstico do sistema (perfil Técnico/QA / Administrador)

</td>
<td valign="top" width="50%">

### 🎨 Aparência, painel e cadastros
- Tema **Claro, Escuro ou Sistema**, 6 paletas + personalizada, 3 fontes, densidade e raios
- Movimento reduzido (`prefers-reduced-motion`) respeitado em toda a interface
- Painel com widgets configuráveis (agenda do dia, indicadores, atalhos)
- Paleta de comandos (`Ctrl+K`) com busca de pacientes, navegação e ações
- Cadastro de pacientes com nome social, validação de CPF, alertas clínicos e aniversariantes do mês
- Cadastros de clínica, dentistas (CRO/UF), cadeiras, procedimentos, tabelas de preço e usuários
- Aba de **medicamentos** editável, integrada ao receituário e ao prontuário CFO

</td>
</tr>
<tr>
<td valign="top" width="50%">

### 📅 Agenda e recepção
- Agenda interativa por dia/semana, filtros por dentista, cadeira, situação e busca
- Arrastar/redimensionar consultas, encaixes e bloqueios
- Máquina de estados validada no backend (`AGENDADO`, `CONFIRMADO`, `AGUARDANDO`, `EM_ATENDIMENTO`, `CONCLUIDO`, `FALTOU`, `CANCELADO`)
- Alertas críticos visíveis na recepção (somente os permitidos pelo RBAC)
- Contato por **WhatsApp** com modelos de mensagem e registro na auditoria
- Faltas consecutivas (`missed_streak`) e pendências documentais na ficha

</td>
<td valign="top" width="50%">

### 💰 Financeiro, caixa e estoque
- Orçamentos com múltiplos planos, itens, aprovados e importação para o odontograma
- Tabelas de preço, procedimentos e formas de pagamento
- Pagamentos, parcelas, rateio de **desconto proporcional**, estornos e cancelamento com permissões dedicadas
- Recibos e PDFs financeiros temáticos
- Caixa (sessões, sangria e suprimento auditados) com perfil operador para a recepção
- Comissões por dentista e controle de **estoque**

</td>
</tr>
<tr>
<td valign="top" width="50%">

### 🦷 Prontuário clínico e CFO
- **Odontograma anatômico:** 52 dentes (32 permanentes + 20 decíduos), 3 vistas por dente, 6 camadas clínicas, fases inicial/planejado/executado, congelamento, adendos e PDF vetorial
- **Anamnese CFO em 17 blocos**, inventário dentário, declaração e alerta crítico de alergia sincronizado
- **Evolução clínica imutável** (correção só por adendo/retificação com motivo), materiais estruturados, sinais vitais validados (PA e FC)
- Exame clínico, diagnósticos e anexos **CFO 2–10** com PDF imutável e assinatura por capacidade civil
- **Retenção legal** (Lei 13.787/2018 — mínimo 20 anos) e **cópia integral do prontuário** em PDF
- Exclusão de prontuário bloqueada por triggers; correções sempre preservam o original

</td>
<td valign="top" width="50%">

### 🖨️ Documentos, PDFs e estúdio de artes
- 12 tipos de documento: receitas (simples, controle especial, magistral), atestados, declarações, TCLE, contrato, encaminhamentos, exames, dentre outros
- Presets do estúdio: **Editorial Clínico, Clássico Institucional, Botânico Suave, Boutique Terracota e Econômico P&B**
- Cores, tipografia, logo (PNG/JPG/WebP/SVG sanitizado), marca d'água, rodapé e cartão do paciente
- Formatos **A4, A5 e A4 2-up** (duas vias lado a lado)
- Prévia real com marca "PRÉVIA" sem persistir + emissão final arquivada
- Snapshot de tema e logo em cada emissão: reimpressões nunca mudam o PDF já emitido
- Exportar/importar arte em `.json` e gerar PDF de teste pelo próprio estúdio

</td>
</tr>
</table>

---

<a name="capturas"></a>

## 📸 Capturas de tela

> [!IMPORTANT]
> Todas as imagens abaixo foram capturadas do executável real do OdontoClinic Pro, com uma **clínica e profissionais 100% fictícios** (`Clínica Sorriso Modelo`, `Dra. Helena Martins • CRO-XX 00000`). **Nenhum dado pessoal de paciente é exibido:** nas capturas, os nomes foram substituídos por identificadores genéricos (`Paciente 01`, `Paciente 02`, …) e CPF, RG, data de nascimento, telefone e endereço aparecem mascarados com asteriscos. Os conteúdos clínicos mostrados são de demonstração.

| Painel — tema claro | Painel — tema escuro |
| :---: | :---: |
| ![Painel do OdontoClinic Pro no tema claro](./docs/assets/preview-dashboard-light.png) | ![Painel do OdontoClinic Pro no tema escuro](./docs/assets/preview-dashboard-dark.png) |
| **Visão geral da clínica:** indicadores, alertas críticos e visão financeira. | **Mesma tela no tema escuro**, com paleta e densidade configuráveis. |

| Agenda | Prontuário clínico |
| :---: | :---: |
| ![Agenda com consultas fictícias do dia](./docs/assets/preview-agenda.png) | ![Prontuário do paciente fictício com abas clínicas](./docs/assets/preview-prontuario.png) |
| **Agenda interativa:** situações, dentistas, cadeiras e filtros. | **Prontuário:** alertas do paciente, ficha CFO e abas clínicas. |

| Odontograma anatômico | Orçamentos |
| :---: | :---: |
| ![Odontograma anatômico com achados clínicos fictícios](./docs/assets/preview-odontograma.png) | ![Orçamento com itens, totais e opções de pagamento](./docs/assets/preview-orcamento.png) |
| **Odontograma:** 52 dentes, camadas clínicas, fases e legenda. | **Orçamentos:** planos, itens, totais e geração de PDF. |

| Estúdio de artes de PDF |
| :---: |
| ![Estúdio de artes com prévia do documento e o preset Editorial Clínico](./docs/assets/preview-pdf-editor.png) |
| **Estúdio de artes:** presets, logo, marca d'água e prévia real antes de emitir. |

---

<a name="arquitetura"></a>

## 🏗️ Arquitetura

O OdontoClinic Pro é organizado em **camadas com dependências unidirecionais**. Toda regra de negócio, permissão, cálculo e conformidade vive no backend Rust; o frontend React apenas apresenta os dados e coleta entradas. São **155 comandos IPC** no `invoke_handler`, todos finos, que delegam ao `AppCore`.

```mermaid
flowchart TB
    subgraph UI["Frontend — apps/desktop (React 19 + TypeScript + Vite + Tailwind)"]
        direction LR
        PAGES["Páginas e features<br/>(Painel, Agenda, Prontuário, Odontograma,<br/>Orçamentos, Documentos, Estúdio de Artes,<br/>Financeiro, Caixa, Estoque, Configurações)"]
        IPC["api / ipc.ts<br/>(window.__TAURI_INTERNALS__.invoke)"]
        PAGES --> IPC
    end

    subgraph TAURI["App desktop — apps/desktop/src-tauri (Tauri 2)"]
        CMD["commands/mod.rs<br/>155 comandos finos + validação de sessão"]
        STATE["state.rs — AppState<br/>(AppCore + sessão + portáteis)"]
        CMD --> STATE
    end

    subgraph APP["crates/application — casos de uso"]
        CORE["AppCore"]
        SVC["Serviços:<br/>auth · RBAC · cadastros · agenda · clínica ·<br/>odontograma · anamnese · evolução · orçamento ·<br/>documentos · CFO/PDF · artes · financeiro ·<br/>estoque · auditoria · backup"]
        CORE --> SVC
    end

    subgraph DOMAIN["crates/domain — regras puras"]
        RULES["Dinheiro em centavos i64 · percentuais em bps ·<br/>CPF · dentes FDI · anatomia · RBAC ·<br/>transições de agenda · auditoria"]
    end

    subgraph SHARED["crates/shared"]
        DTO["DTOs IPC · erros PT-BR · validações ·<br/>catálogo de anatomia · temas de arte · formatação"]
    end

    subgraph INFRA["crates/infrastructure"]
        STORE["SqliteStorage — SQLCipher<br/>(rusqlite bundled-sqlcipher-vendored-openssl)"]
        CRYPTO["Cofre: Argon2id + XChaCha20-Poly1305<br/>DEK 256 bits · código de recuperação"]
        PLAT["Caminhos portáteis · lock de instância ·<br/>logs com redação · backup .ocbackup v2 ·<br/>logo SVG sanitizado · ejeção segura"]
    end

    subgraph DISK["Armazenamento local (relativo ao executável)"]
        DB[("data/odontoclinic.db<br/>SQLCipher")]
        VAULT["data/vault.json"]
        BACKUPS["data/backups/*.ocbackup"]
        ASSETS["data/assets/branding/"]
        LOGS["logs/"]
        DOCS["data/documents/"]
    end

    IPC -->|"IPC Tauri"| CMD
    STATE --> CORE
    SVC --> DOMAIN
    SVC --> SHARED
    SVC --> STORE
    SVC --> CRYPTO
    SVC --> PLAT
    STORE --> DB
    CRYPTO --> VAULT
    PLAT --> BACKUPS
    PLAT --> ASSETS
    PLAT --> LOGS
    SVC --> DOCS
```

### Princípios que não são negociáveis

| Princípio | Como aparece no código |
|---|---|
| **Fonte de verdade no backend** | Regras, RBAC, cálculos e validações vivem em `crates/application` e `crates/domain`. Esconder um botão no React nunca substitui a verificação no Rust. |
| **Dinheiro sem ponto flutuante** | Valores em centavos `i64`; percentuais em pontos-base (`bps`) `i64`. Nada de `f32`/`f64` em finanças. |
| **Datas previsíveis** | Armazenamento em UTC ISO-8601; exibição e regras de agenda em `America/Sao_Paulo` (`DD/MM/AAAA`). |
| **Identidade sincronizável** | UUID v4 em texto; `AUTOINCREMENT` não é identidade de negócio. |
| **Prontuário à prova de exclusão** | Sem hard delete de dados clínicos: anamnese, evoluções e documentos emitidos são imutáveis; correções por adendo/retificação com motivo; triggers bloqueiam `DELETE` direto. |
| **Documento emitido é imutável** | Cada emissão guarda `pdf_blob`, `pdf_sha256`, `theme_snapshot_json` e `logo_asset_sha256`. Reimpressões reutilizam o PDF original. |
| **Travas legais CFO não desligáveis** | Aplicadas independentemente do preset de arte: Notificação B azul, A4 e com orientação do talonário SNCR; rubricas de Contrato em todas as páginas; TCLE sempre A4; identificação PF/PJ + EPAO + RT + CRO-UF; endereço nas receitas; finalidade nos atestados. |
| **Privacidade em logs e auditoria** | Logs técnicos e trilha de auditoria não carregam PII, senhas, códigos de recuperação nem conteúdo clínico. |
| **Migrações aditivas** | SQLite e Postgres evoluem juntos (`migrations/sqlite` e `migrations/postgres`); migrações publicadas nunca são editadas. |
| **Offline por padrão** | Nenhuma dependência de rede em tempo de execução; fontes empacotadas localmente (`@fontsource-variable`). |

📚 Detalhes completos: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) · [`docs/SECURITY.md`](docs/SECURITY.md) · [`docs/PORTABILITY.md`](docs/PORTABILITY.md) · [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) · [`docs/CLOUD_ROADMAP.md`](docs/CLOUD_ROADMAP.md) · [`docs/AUDITORIA_E_MELHORIAS.md`](docs/AUDITORIA_E_MELHORIAS.md).

---

## 🧰 Stack e estrutura do repositório

| Camada | Tecnologia |
|---|---|
| App desktop | Tauri 2, WebView2 (Windows; Fixed Version Runtime opcional) |
| Backend | Rust (edition 2021, `rust-version = 1.80`), workspace em 4 crates + app |
| Banco | SQLite via **SQLCipher** (`rusqlite` com `bundled-sqlcipher-vendored-openssl`), 16 migrações SQLite + espelho Postgres |
| Criptografia | Argon2id, XChaCha20-Poly1305, DEK 256 bits, `zeroize` |
| Frontend | React 19, TypeScript ~5.9, Vite 7, Tailwind CSS 4, `motion`, `lucide-react` |
| Testes | Vitest + Testing Library (frontend) e testes unitários/integração Rust (inclui `phase1`–`phase9`) |
| CI | GitHub Actions — Node 22 (typecheck, vitest, build) e Rust estável no Ubuntu (check, test, clippy) |

```text
.
├─ Cargo.toml                      workspace Rust
├─ rust-toolchain.toml             toolchain do alvo principal (Windows MSVC)
├─ crates/
│  ├─ shared/                      erros, DTOs IPC, validações, anatomia dos dentes, temas de arte
│  ├─ domain/                      dinheiro/bps, CPF, dentes FDI, RBAC, auditoria, regras puras
│  ├─ application/                 AppCore, casos de uso, criptografia, cofre, PDF, CFO, artes
│  └─ infrastructure/              SQLCipher, backup v2, lock, logs, caminhos portáteis, logo SVG
├─ migrations/
│  ├─ sqlite/                      0001_foundation.sql … 0016_artes_branding_pdf.sql
│  └─ postgres/                    espelho das migrações 0007 … 0016
├─ apps/desktop/                   frontend React/TS/Vite/Tailwind
│  ├─ src/                         features (appearance, clinical, odontogram, document-art, …)
│  └─ src-tauri/                   app Tauri 2 (comandos finos + estado)
├─ shared/odontogram/              anatomia.json — catálogo único dos 52 dentes
├─ docs/                           ARCHITECTURE, SECURITY, PORTABILITY, CLOUD_ROADMAP,
│  │                               DESIGN_SYSTEM, AUDITORIA_E_MELHORIAS, PROGRESS
│  └─ assets/                      banners SVG e capturas de tela do README
├─ packaging/README.txt            leia-me distribuído na pasta portátil
├─ scripts/                        cargo.cmd, tauri.cmd, gate1.ps1, build-portable.ps1,
│                                  test-portable.ps1, portable-smoke.mjs
├─ .github/                        workflows/ci.yml, ISSUE_TEMPLATE/, PULL_REQUEST_TEMPLATE.md
├─ CONTRIBUTING.md · CODE_OF_CONDUCT.md · SECURITY.md
└─ LICENSE
```

---

<a name="como-rodar"></a>

## 🚀 Como rodar

O alvo principal atual é **Windows** (executável portátil). O núcleo Rust e o frontend também são verificados em **Ubuntu** no CI.

### Opção A — Executável portátil (Windows, sem instalar nada)

O app foi projetado para rodar de qualquer pasta ou pendrive:

1. Baixe o pacote portátil mais recente em [**Releases**](../../releases) (ou gere o seu com `.\scripts\build-portable.ps1`).
2. Copie a pasta inteira `OdontoClinicPro/` para onde quiser (inclusive um pendrive).
3. Execute `OdontoClinicPro.exe` — o assistente inicial cria a clínica, o administrador e o código de recuperação.
4. Guarde o **código de recuperação** fora do pendrive/computador da clínica.

A pasta contém `data/`, `logs/`, `runtime/`, `README.txt` e `SHA256SUMS.txt`; para atualizar, substitua apenas o executável preservando `data/`. Para remover o pendrive com segurança, use o botão **"Preparar para remover pendrive"** no aplicativo.

### Opção B — Desenvolvimento (Windows)

**Pré-requisitos**

- **Visual Studio 2022 Build Tools** com a carga de trabalho **"Desenvolvimento com C++"** e o Windows SDK
- **Strawberry Perl** (inclui `nasm.exe`) — necessário para compilar OpenSSL/SQLCipher estaticamente
- **Rust** via [rustup](https://rustup.rs/) — o `rust-toolchain.toml` seleciona `stable-x86_64-pc-windows-msvc`
- **Node.js 20+** (o CI usa Node 22) e npm
- **Microsoft Edge WebView2** (já presente no Windows 10/11)

```powershell
# 1) Frontend
cd apps\desktop
npm ci
npm run typecheck     # tsc --noEmit
npm test              # vitest run
npm run build         # tsc --noEmit && vite build
npm run tauri dev     # janela Tauri em desenvolvimento

# 2) Backend (na raiz do repositório)
.\scripts\cargo.cmd check --workspace --all-targets
.\scripts\cargo.cmd test --workspace
.\scripts\cargo.cmd clippy --workspace --all-targets -- -D warnings

# 3) Gate 1 completo (frontend + Rust + build do app com custom-protocol)
.\scripts\gate1.ps1
```

> O primeiro build Rust compila SQLCipher e OpenSSL estaticamente e pode levar vários minutos.

Para gerar o pacote portátil:

```powershell
.\scripts\build-portable.ps1        # dist-portable\OdontoClinicPro\ (exe release + README + SHA256SUMS + pastas)
.\scripts\build-portable.ps1 -Zip   # gera também o ZIP portátil
```

### Opção C — Desenvolvimento no Linux (Ubuntu) e macOS

O CI compila e roda os testes do backend Rust em `ubuntu-latest`. Para a interface desktop, instale as dependências do Tauri 2:

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
  libxdo-dev libssl-dev patchelf build-essential curl wget file perl pkg-config

# O rust-toolchain.toml fixa o toolchain Windows; em Linux/macOS use o stable nativo:
export RUSTUP_TOOLCHAIN=stable
cargo check --workspace --all-targets
cargo test --workspace

cd apps/desktop
npm ci && npm run typecheck && npm test && npm run build
```

No **macOS** (Xcode Command Line Tools + Rust + Node 20+), o núcleo Rust e o frontend compilam com `RUSTUP_TOOLCHAIN=stable`; o empacotamento portátil com remoção segura de pendrive, WebView2 e impressão é específico do Windows.

> [!TIP]
> **Sem banco de demonstração embutido:** cada instalação nova cria `data/odontoclinic.db` e `data/vault.json` ao concluir o assistente. Para testar ou tirar prints, cadastre uma clínica e pacientes **fictícios**.

---

<a name="roadmap"></a>

## 🗺️ Roadmap

**Concluído e validado (Gate 1 verde):**

- [x] **Fase 1** — Fundação, portabilidade e segurança (cofre, RBAC, auditoria, backup, wizard)
- [x] **Fase 2** — Design system, shell, aparência e cadastros base
- [x] **Fase 3** — Agenda interativa
- [x] **Fase 4** — Anamnese, odontograma, orçamentos e evolução clínica
- [x] **Fase 5** — Motor PDF, documentos, assinaturas e WhatsApp
- [x] **Fase 6** — Financeiro, comissões, caixa e estoque
- [x] **Fase 7** — Qualidade, testes portáteis e distribuição
- [x] **Fase 8** — Odontograma anatômico e conformidade CFO (anamnese em 17 blocos, anexos 2–10, retenção LGPD)
- [x] **Auditoria por módulos (Lotes 1–11)** — correções P0/P1, RBAC refinado, perfil Técnico/QA, acessibilidade e revisão visual dos PDFs
- [x] **Lote 9** — Artes/papelarias de PDF editáveis, branding, logo sanitizado e backup v2

**Próximos passos e ideias em aberto:**

- [ ] **Sincronização opcional em nuvem** com criptografia ponta a ponta (princípios em [`docs/CLOUD_ROADMAP.md`](docs/CLOUD_ROADMAP.md))
- [ ] **Assinatura digital** com certificado ICP-Brasil (o projeto hoje não é certificado; assinaturas em tela são apenas manifestação gráfica)
- [ ] **Pacotes e testes automatizados em Linux/macOS** além do núcleo já verificado no CI
- [ ] **Novos presets e modelos de documentos** com validação da comunidade
- [ ] **Ampliar cobertura de testes** de UI e de fluxos clínicos ponta a ponta
- [ ] **Acessibilidade contínua** (navegação por teclado, leitores de tela, contraste)

Tem uma ideia? Abra uma Issue usando o formulário de sugestão ou inicie uma Discussão. Para contribuir com código, comece pelas Issues com o rótulo `good first issue`.

---

<a name="como-contribuir"></a>

## 🤝 Como contribuir

**Você não precisa saber programar para contribuir.** Cirurgiões-dentistas, recepcionistas, gestores de clínica, designers e desenvolvedores têm espaço aqui.

- 🦷 **Dentistas e recepcionistas:** relate fluxos reais, dificuldades de uso e ajustes de conformidade (CFO, LGPD, Anvisa) pelo formulário [**Sugestão clínica / CFO**](../../issues/new?template=melhoria_clinica.yml).
- 🎨 **Designers e conteúdo:** proponha melhorias de UX, acessibilidade, textos e artes de PDF.
- 💻 **Desenvolvedores:** leia o [**CONTRIBUTING.md**](CONTRIBUTING.md) (ambiente, regras arquiteturais, padrão de commits e checklist de PR) antes de abrir um Pull Request.

> [!WARNING]
> **Nunca publique dados reais de pacientes** em Issues, Discussões, Pull Requests, prints ou testes. Use apenas dados fictícios. Para vulnerabilidades de segurança, siga o canal privado descrito em [**SECURITY.md**](SECURITY.md) — não abra Issue pública.

Ao participar, você concorda com o [**Código de Conduta**](CODE_OF_CONDUCT.md).

- [x] Pull Requests são revisados com pelo menos uma aprovação e CI verde
- [x] Commits seguem Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `ci:`…)
- [x] Issues e Discussões devem ser respeitosas e sem dados pessoais

---

<a name="seguranca"></a>

## 🔐 Segurança

- **Canal privado:** relate vulnerabilidades pelo **GitHub Security Advisories** (aba **Security → Report a vulnerability** do repositório). Não abra Issues públicas para falhas de segurança.
- **Escopo e prazos:** detalhes em [**SECURITY.md**](SECURITY.md) e no modelo de ameaça em [`docs/SECURITY.md`](docs/SECURITY.md).
- **Versões suportadas:** linha atual `0.1.x` na `main`.
- O OdontoClinic Pro não possui bug bounty nem SLA comercial; é um projeto comunitário mantido por voluntários.

---

<a name="conformidade"></a>

## ⚖️ Conformidade CFO e LGPD

> [!IMPORTANT]
> O OdontoClinic Pro é um **software em desenvolvimento comunitário** e **não substitui** assessoria jurídica, consultoria regulatória, certificação ICP-Brasil/SBIS para assinatura eletrônica oficial nem validação do CRO/CFO. Cada clínica é a **controladora responsável** pelos dados que insere, pela base legal, pela guarda e pelos backups.

O que o software oferece como apoio técnico:

- **Prontuário CFO:** anamnese em 17 blocos, inventário dentário, exame clínico, diagnósticos, evoluções imutáveis com adendo/retificação motivada, anexos 2–10 com duas vias quando aplicável e assinatura por capacidade civil (paciente, responsável legal ou a rogo).
- **Travas legais nos PDFs:** Notificação de Receita B sempre azul, em A4, com orientação do talonário SNCR e duas vias; Contrato sempre com rubricas "Rubrica Contratante" e "Rubrica Contratada" em todas as páginas; TCLE sempre A4; identificação de PF/PJ + EPAO + RT + CRO-UF; endereço nas receitas; finalidade nos atestados.
- **LGPD:** banco criptografado em repouso, RBAC no backend, trilha de acesso ao prontuário, finalidade obrigatória e auditoria em exportações de PDF, retenção mínima de 20 anos (Lei 13.787/2018) e recomendação de guarda vitalícia.
- **Privacidade:** sem telemetria, sem rastreamento e sem chamadas externas em tempo de execução.
- **Materiais de terceiros:** o manual de referência do CFO usado em desenvolvimento **não** é redistribuído no repositório nem no aplicativo.

Recomendamos que cada clínica valide seus fluxos com um profissional habilitado e mantenha backups regulares `.ocbackup` e o código de recuperação guardado em local seguro.

---

<a name="licenca"></a>

## 📄 Licença

O OdontoClinic Pro é distribuído sob a **Licença MIT** — um software livre e de código aberto (OSI). Você pode usar, copiar, modificar, mesclar, publicar, distribuir, sublicenciar e vender cópias do software, inclusive em projetos comerciais e fechados, desde que o aviso de copyright e esta permissão sejam incluídos em todas as cópias ou partes substanciais.

```text
MIT License

Copyright (c) 2026 OdontoClinic Pro contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

O texto completo também está em [`LICENSE`](LICENSE). Em resumo:

- **Você pode:** usar em clínicas e projetos comerciais, modificar, redistribuir e incorporar em outros softwares (inclusive de código fechado).
- **Você deve:** manter o aviso de copyright e a cópia da licença em distribuições e derivados.
- **Sem garantias:** o software é fornecido "como está", sem garantia de adequação a finalidades específicas — para uso clínico real, valide os fluxos e mantenha backups.

Contribuições enviadas por Pull Requests são incorporadas sob a mesma licença MIT. Ao contribuir, você declara ter o direito de licenciar o material enviado.

---

<div align="center">

**OdontoClinic Pro** — feito com cuidado para a odontologia brasileira. 🦷💙

Se este projeto te ajudou, deixe uma ⭐ e conte para outros colegas!

[⬆ Voltar ao topo](#odontoclinic-pro) · [Funcionalidades](#funcionalidades) · [Como rodar](#como-rodar) · [Contribuir](#como-contribuir) · [Reportar vulnerabilidade](SECURITY.md)

</div>
