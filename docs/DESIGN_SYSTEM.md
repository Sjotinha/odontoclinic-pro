# OdontoClinic Pro — Design System

Status: **Fase 2 implementada** (tokens dinâmicos, 6 paletas nomeadas + personalizada com contraste WCAG, fontes locais,
densidade, raio, movimento configurável, shell com sidebar retrátil, command palette e componentes das páginas de cadastro).

## Princípios

- **Clínico e acolhedor:** azul (confiança) + teal (saúde) com superfícies claras, cantos arredondados (8–24 px conforme o
  raio escolhido), sombras suaves e tipografia legível.
- **Calmo, não chamativo:** movimento discreto (springs curtos, fade/slide de 100–280 ms), sem confete ou distrações.
- **Acessível:** foco visível (`:focus-visible`), contraste AA (≥ 4,5:1 para texto sobre branco), alvos de toque ≥ 36 px,
  `aria-label` em ícones, `role="alert"` em erros, `prefers-reduced-motion` respeitado globalmente.
- **PT-BR sempre:** datas `DD/MM/AAAA`, fuso `America/Sao_Paulo`; moeda com `Intl.NumberFormat("pt-BR")`; números tabulares
  (`.tnum`) em valores e horários.
- **Backend é a fonte de verdade:** a validação de contraste/cores, enums e limites é revalidada em Rust (`update_appearance`);
  o frontend apenas pré-visualiza e dá feedback imediato.

## Tokens dinâmicos

Os tokens CSS vivem em `apps/desktop/src/styles/index.css` e são controlados por atributos no elemento `<html>`:

```html
<html data-theme="light|dark" data-palette="azul-clinico|verde-saude|roxo-bemestar|coral-odonto|grafite|areia|personalizada"
      data-font="inter|plus-jakarta|dm-sans" data-density="comfortable|compact" data-radius="sm|md|lg"
      data-motion="full|subtle|off" style="--custom-primary:#2563EB;--custom-accent:#0F766E">
```

`applyAppearance` / `applyAppearanceAnimated` (`src/lib/appearance.ts`) aplicam esses atributos; o tema `system` resolve
para `light`/`dark` por `prefers-color-scheme` e reage a mudanças do Windows. A troca de tema usa a View Transition API
quando disponível e o modo de movimento não está desligado.

### Superfícies, texto e semânticas (paleta padrão Azul Clínico)

| Token | Claro | Escuro | Uso |
|---|---|---|---|
| `--bg` | `#f3f5fa` | `#0a1020` | fundo da janela |
| `--bg-glow-1` / `--bg-glow-2` | `rgba(primary)` / `rgba(accent)` | idem mais intenso | halos de fundo |
| `--surface` / `--surface-2` / `--surface-3` | `#ffffff` / `#f8fafc` / `#eef2f8` | `#111a2e` / `#16213a` / `#1d2a45` | cartões, faixas, hover |
| `--border` / `--border-strong` | `#e3e8f0` / `#cbd5e1` | `#22304c` / `#33456b` | bordas de 1 px |
| `--ink` / `--ink-soft` / `--muted` | `#0f172a` / `#334155` / `#64748b` | `#f1f5f9` / `#cbd5e1` / `#94a3b8` | hierarquia de texto |
| `--primary` / `--primary-600` / `--primary-50` | `#2563eb` / `#1d4ed8` / `#eff6ff` | `#60a5fa` / `#3b82f6` / rgba | ações primárias, foco |
| `--accent` / `--accent-600` / `--accent-50` | `#0f766e` / `#115e59` / `#f0fdfa` | `#2dd4bf` / `#14b8a6` / rgba | saúde, confirmações, selos |
| `--on-primary` | `#ffffff` | `#06101f` | texto sobre cor primária |
| `--danger` / `--danger-600` / `--danger-50` / `--danger-border` | `#dc2626` / `#b91c1c` / `#fef2f2` / `#fecaca` | `#f87171` / `#ef4444` / rgba | erros, ações destrutivas |
| `--success` / `--success-50` | `#059669` / `#ecfdf5` | `#34d399` / rgba | sucesso |
| `--warning` / `--warning-50` / `--warning-border` | `#b45309` / `#fffbeb` / `#fde68a` | `#fbbf24` / rgba | avisos, alertas |
| `--ring` | `rgba(37, 99, 235, 0.35)` | `rgba(96, 165, 250, 0.4)` | anéis de foco/erro |
| `--brand-1/2/3` | tons da paleta | tons escuros | painel de marca do login/wizard |

Tokens expostos ao Tailwind v4 com `@theme inline` (renomeados para evitar colisão): `bg-bg`, `bg-surface`, `bg-surface-2`,
`bg-surface-3`, `border-border`, `border-border-strong`, `text-ink`, `text-ink-soft`, `text-muted`, `bg-primary`,
`text-on-primary`, `bg-primary-50`, `bg-primary-600`, `bg-accent`, `bg-accent-50`, `text-accent-600`, `bg-danger`,
`bg-danger-50`, `border-danger-border`, `bg-success-50`, `text-success`, `bg-warning-50`, `text-warning`, etc. O tema expõe
`--color-*` e mapeia `--font-sans: var(--app-font-sans)`; as variáveis internas usam nomes próprios (`--app-font-sans`,
`--radius` para cartões, `--r-sm` para controles/blocos e `--radius-control` para inputs/botões) para não colidir com o
namespace do Tailwind.

### Paletas nomeadas (contraste ≥ 4,5:1 sobre `#FFFFFF` no tema claro)

| id | Nome | Primária | Destaque | Observação |
|---|---|---|---|---|
| `azul-clinico` | Azul Clínico (padrão) | `#2563EB` | `#0F766E` | accent-600 `#115E59`; a cor de destaque foi ajustada de `#0D9488` para `#0F766E` para atingir AA |
| `verde-saude` | Verde Saúde | `#047857` | `#0F766E` | |
| `roxo-bemestar` | Roxo Bem-estar | `#6D28D9` | `#BE185D` | |
| `coral-odonto` | Coral Odonto | `#BE123C` | `#C2410C` | |
| `grafite` | Grafite | `#1F2937` | `#0F766E` | |
| `areia` | Areia | `#B45309` | `#0F766E` | superfícies quentes (`#fffdf9`/`#f7f4ee`) |
| `personalizada` | Personalizada | definida pelo usuário | definida pelo usuário | validada em contraste ≥ 4,5:1 sobre branco vs. `#FFFFFF`; derivados via `color-mix()` |

Cada paleta tem variante escura própria (`[data-theme="dark"][data-palette="..."]`) com superfícies, texto, primária e
destaque ajustados para contraste em fundo escuro.

### Tipografia, densidade, raio e movimento

- **Fontes locais (embutidas via `@fontsource-variable`, sem rede):** `inter` (padrão, `--app-font-sans`), `plus-jakarta`
  (`Plus Jakarta Sans Variable`), `dm-sans` (`DM Sans Variable`).
- **Densidade:** `comfortable` (padrão) → `--field-h: 44px`, `--btn-h-sm/md/lg: 32/40/44px`, `--page-pad: 24px`,
  `--row-py: 10px`; `compact` → `36px`, `28/34/38px`, `16px`, `5px`.
- **Raio:** `md` (padrão) → cartões `18px`, controles `12px`; `sm` → `12px`/`8px`; `lg` → `24px`/`16px`
  (`--radius`, `--r-sm`, `--radius-control`).
- **Movimento (`MotionProvider`, `src/lib/motion.tsx`):**
  - `full` (Completa): transições de 180–280 ms, spring `stiffness 520 / damping 34`, entrada `y: 8px`.
  - `subtle` (Sutil): 100 ms, spring `700 / 44`, entrada `y: 3px`.
  - `off` (Desativada): durações 0, sem deslocamento; `[data-motion="off"]` zera animações/transições CSS.
  - `prefers-reduced-motion` do Windows sempre prevalece (força `off`).
- **Utils CSS:** `.auth-backdrop` (halos radiais), `.brand-panel` (gradiente da paleta), `.card`, `.glass`, `.page-pad`,
  `.cell-y`, `.tnum`, `.skeleton` (shimmer), `.toast-progress`, `::view-transition-*` (220 ms).

### Tokens de aparência persistidos (`AppearanceSettings` em `settings.json`)

`theme` (`light`/`dark`/`system`), `palette` (7 opções), `custom_primary`/`custom_accent` (`#RRGGBB`), `font`, `density`,
`radius`, `motion`, `sidebar_collapsed` e `dashboard_widgets` (lista ordenada de `{ id, visible }`). O backend
(`update_appearance`) normaliza hex, valida enums, exige contraste ≥ 4,5:1 vs. `#FFFFFF` quando `palette == "personalizada"`,
descarta widgets desconhecidos/duplicados e acrescenta os ausentes visíveis no fim. O frontend usa a mesma normalização
(`normalizeAppearance`) ao ler `settings.json` de versões anteriores. `sidebar_collapsed` é salvo pela própria sidebar
retrátil do shell.

## Movimento

- Micro-interações de botão: `whileHover={{ y: -1 }}`, `whileTap={{ scale: 0.98 }}` conforme `MotionProvider`.
- Entrada de cartões/páginas: fade + `y`, curva `[0.22, 1, 0.36, 1]`.
- Modal: backdrop fade; diálogo spring (ver `components/ui.tsx`).
- Toasts: entrada spring, saída para a direita, barra de progresso de 4,6 s.
- Indicador de navegação ativa na sidebar com `layoutId="nav-active"`.
- Contadores do painel: `AnimatedNumber` interpola o valor conforme o movimento (instantâneo em `off`/reduced motion).
- Command palette (`Ctrl+K`): fade/scale curto, navegação por setas/Enter e busca sem acentos.

## Componentes (`src/components/ui.tsx` e afins)

| Componente | Variantes / notas |
|---|---|
| `Button` | `primary`, `secondary`, `ghost`, `danger`, `dark`; tamanhos `sm`/`md`/`lg` usando `--btn-h-*`; `loading` com spinner; desabilitado com opacidade 55% |
| `Field` | rótulo + controle + `error` (role=alert) ou `hint` |
| `Input` | altura `--field-h`, ícone `leading`, slot `trailing`, `invalid` com borda/anel vermelho; aceita `ref` (React 19) |
| `PasswordInput` | `Input` com alternância mostrar/ocultar (Eye/EyeOff, `aria-label`) |
| `Textarea` | área de texto com altura configurável, mesmo estilo de borda/foco do `Input` |
| `Select` | select nativo estilizado com chevron |
| `Checkbox` | rótulo rico em `ReactNode`, foco nativo com `accent-color` |
| `Switch` | botão `role="switch"` acessível com `label`, `description` e `srLabel` opcional |
| `SegmentedControl` | grupo de botões `role="radiogroup"` para filtros/abas (status, abas de preços) |
| `Badge` | tons `neutral`, `primary`, `success`, `warning`, `danger`, `accent` |
| `Callout` | caixa de aviso com ícone por tom, título opcional, conteúdo rico |
| `SectionCard` | cartão com ícone, título, subtítulo, tom, ações e `bodyClassName` (base das páginas de cadastro) |
| `EmptyState` | estado vazio com ícone, título, descrição e ação |
| `LoadingBlock` | bloco de carregamento com spinner e rótulo |
| `Modal` | portal, backdrop desfocado, fecha com Escape/backdrop, `role="dialog" aria-modal`; tamanhos `sm`/`md`/`lg`/`xl`; `footer` e `bodyClassName` |
| `AnimatedNumber` | contador inteiro animado (respeita `useMotionState`) |
| `CommandPalette` | paleta de comandos `Ctrl+K`: grupos “Ir para”, “Ações rápidas” e “Cadastrar”, seleção por teclado, filtro sem acentos |
| `ToastProvider` / `useToast` | até 4 toasts empilhados, `success`/`error`/`info`, `aria-live="polite"` |
| `Spinner` | `Loader2` animado |
| `BrandMark` / `BrandInline` / `ToothGlyph` | marca do produto (gradiente teal→azul + dente estilizado) |

## Padrões de tela (Fase 2)

- **Autenticação:** `AuthLayout` com painel de marca + área de formulário centralizada; passos: Primeiro acesso → Código de
  recuperação → Login; recuperação de acesso; tela de bloqueio.
- **Shell:** sidebar retrátil (largura cheia ~252 px; recolhida) com marca, nome da clínica, navegação em grupos:
  - **Clínica:** Painel, Pacientes, Tabelas de preço, Auditoria;
  - **Administração:** Clínica, Dentistas, Cadeiras, Usuários;
  - **Preferências:** Aparência, Configurações.
  Itens e ações da paleta de comandos aparecem conforme as permissões do perfil. Topbar com título/subtítulo da página,
  pílula de bloqueio automático, botão de tema rápido e “Bloquear”. O estado recolhido da sidebar persiste via
  `appearance_update`.
- **Command palette (`Ctrl+K`):** busca de páginas, ações rápidas (alternar tema, recolher/expandir menu, bloquear tela) e
  cadastros (novo paciente/dentista/cadeira/usuário/tabela/procedimento conforme permissão), abrindo a página com uma
  intenção (`PageIntent { action, nonce }`).
- **Painel (Dashboard):** widgets renderizados na ordem/visibilidade de `appearance.dashboard_widgets`: `welcome`,
  `indicators` (contadores animados de `dashboard_summary`), `quick_actions`, `recent_activity`, `patients_overview`,
  `device_data`. Estado vazio com atalho para Aparência quando todos os widgets estão ocultos.
- **Páginas de cadastro:** cabeçalho `SectionCard` com contadores em `Badge`, busca/filtros, listas/tabelas com divisórias
  finas, ações em linha (editar/desativar/arquivar) ocultas ou desabilitadas sem permissão, modais de formulário com
  validação local espelhando o backend e erros em `Callout tone="danger"`.
- **Aparência:** prévia ao vivo (aplicada em `<html>`), reversão automática ao sair sem salvar, editor de paleta
  personalizada com medidor de contraste (AA/AAA), seleção de fonte/densidade/raio/movimento, sidebar retrátil,
  reordenação (subir/descer) e visibilidade dos widgets, restaurar padrões/descartar/salvar.
- **Conteúdo:** largura máxima ampla no shell; cartões de indicadores em grade responsiva; tabelas com rolagem horizontal
  em telas estreitas (mínimo 1280×720).

## Regras de conteúdo

- Valores monetários: sempre `formatBRL(cents)` (entrada em centavos; nunca float). Entradas de preço usam
  `parseBRLToCents`/`formatCentsForInput`; percentuais usam `parsePercentToBps` (pontos-base, ex.: `33,5` → `3350`).
- Datas/horas: `formatDateBR("AAAA-MM-DD")` → `DD/MM/AAAA`; `formatDateTimeBR(isoUtc)` → `DD/MM/AAAA, HH:MM` em
  `America/Sao_Paulo`.
- Máscaras progressivas: `maskCpfInput`, `maskCnpjOrCpfInput`, `maskCepInput`, `maskPhoneInput`; exibição com `formatCpf`,
  `formatCnpjOrCpf`, `formatCep`, `formatPhone`.
- Tamanhos: `formatBytes`.
- Ações de auditoria, perfis, alertas, comissão e tipo de tabela traduzidos por `auditActionLabel`, `roleLabel`,
  `alertTypeLabel`, `alertSeverityLabel`, `commissionBasisLabel`, `priceTableTypeLabel`.
- Avisos clínicos: alertas do paciente são informativos e não substituem avaliação profissional; o catálogo inicial de
  procedimentos é sugestão a revisar.
- Nunca exibir senha, código de recuperação (exceto a tela única de exibição) ou chave em logs/console.
