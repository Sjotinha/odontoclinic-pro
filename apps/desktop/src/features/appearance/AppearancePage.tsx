import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  LayoutDashboard,
  Monitor,
  Moon,
  Palette,
  PanelLeft,
  RotateCcw,
  Save,
  SlidersHorizontal,
  Sun,
  Type,
  Undo2,
} from "lucide-react";
import { Badge, Button, Callout, Field, Input, SectionCard, Spinner, Switch } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { cn } from "../../lib/cn";
import {
  ALL_PALETTES,
  applyAppearance,
  contrastRatio,
  CUSTOM_PALETTE,
  DASHBOARD_WIDGETS,
  DEFAULT_APPEARANCE,
  DEFAULT_WIDGETS,
  DENSITY_OPTIONS,
  FONT_OPTIONS,
  MIN_TEXT_CONTRAST,
  MOTION_OPTIONS,
  normalizeAppearance,
  normalizeHex,
  paletteDef,
  RADIUS_OPTIONS,
  THEME_OPTIONS,
  validateCustomColors,
  wcagLevel,
  type OptionDef,
} from "../../lib/appearance";
import type { AppearanceSettings, AppearanceTheme, DashboardWidgetId, LocalSettings } from "../../lib/types";

const THEME_ICONS: Record<AppearanceTheme, ReactNode> = {
  light: <Sun className="size-4" />,
  dark: <Moon className="size-4" />,
  system: <Monitor className="size-4" />,
};

const FONT_PREVIEW: Record<string, string> = {
  inter: '"Inter Variable", "Inter", sans-serif',
  "plus-jakarta": '"Plus Jakarta Sans Variable", "Plus Jakarta Sans", sans-serif',
  "dm-sans": '"DM Sans Variable", "DM Sans", sans-serif',
};

function OptionCard({
  active,
  onClick,
  title,
  description,
  icon,
  preview,
}: {
  active: boolean;
  onClick: () => void;
  title: string;
  description?: string;
  icon?: ReactNode;
  preview?: ReactNode;
}) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={active}
      onClick={onClick}
      className={cn(
        "relative flex w-full items-start gap-3 rounded-[var(--r-sm)] border p-3 text-left transition-all duration-150",
        active
          ? "border-primary bg-primary-50 shadow-[0_0_0_3px_var(--ring)]"
          : "border-border bg-surface hover:border-border-strong hover:bg-surface-2",
      )}
    >
      {icon ? (
        <span
          className={cn(
            "flex size-8 shrink-0 items-center justify-center rounded-lg",
            active ? "bg-primary text-on-primary" : "bg-surface-2 text-muted",
          )}
        >
          {icon}
        </span>
      ) : null}
      <span className="min-w-0 flex-1">
        <span className="flex items-center justify-between gap-2">
          <span className="text-[13px] font-semibold text-ink">{title}</span>
          {active ? <CheckCircle2 className="size-4 shrink-0 text-primary" aria-hidden="true" /> : null}
        </span>
        {description ? <span className="mt-0.5 block text-[11.5px] leading-relaxed text-muted">{description}</span> : null}
        {preview ? <span className="mt-2 block">{preview}</span> : null}
      </span>
    </button>
  );
}

function ColorPickerField({
  label,
  value,
  onChange,
  invalid,
  hint,
}: {
  label: string;
  value: string;
  onChange: (hex: string) => void;
  invalid?: boolean;
  hint?: ReactNode;
}) {
  const [raw, setRaw] = useState(value);
  useEffect(() => {
    setRaw(value);
  }, [value]);

  return (
    <Field label={label} hint={typeof hint === "string" ? hint : undefined} error={invalid ? "Informe uma cor no formato #RRGGBB." : undefined}>
      <div className="flex items-center gap-2.5">
        <input
          type="color"
          aria-label={`${label}: seletor de cor`}
          value={normalizeHex(value) ?? "#000000"}
          onChange={(e) => onChange(e.target.value.toUpperCase())}
          className="h-[var(--field-h)] w-12 shrink-0 cursor-pointer rounded-[var(--radius-control)] border border-border bg-surface p-1"
        />
        <Input
          value={raw}
          invalid={invalid}
          maxLength={7}
          spellCheck={false}
          aria-label={`${label}: código hexadecimal`}
          onChange={(e) => {
            const next = e.target.value.toUpperCase();
            setRaw(next);
            const norm = normalizeHex(next);
            if (norm) onChange(norm);
          }}
          onBlur={() => {
            const norm = normalizeHex(raw);
            if (norm) setRaw(norm);
            else setRaw(value);
          }}
          className="font-mono uppercase"
        />
      </div>
      {hint && typeof hint !== "string" ? <div className="mt-1.5 text-xs text-muted">{hint}</div> : null}
    </Field>
  );
}

function ContrastBadge({ ratio }: { ratio: number | null }) {
  if (ratio === null) return <Badge tone="danger">Cor inválida</Badge>;
  const level = wcagLevel(ratio, MIN_TEXT_CONTRAST);
  const tone = level === "AAA" || level === "AA" ? "success" : level === "AA-grande" ? "warning" : "danger";
  return (
    <Badge tone={tone}>
      {ratio.toFixed(2)}:1 · {level === "AA-grande" ? "insuficiente p/ texto" : level === "insuficiente" ? "insuficiente" : level}
    </Badge>
  );
}

export function AppearancePage({ settings, onSaved }: { settings: LocalSettings; onSaved: (updated: LocalSettings) => void }) {
  const toast = useToast();
  const persisted = useMemo(() => normalizeAppearance(settings.appearance), [settings.appearance]);
  const [draft, setDraft] = useState<AppearanceSettings>(() => normalizeAppearance(settings.appearance));
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const persistedRef = useRef(persisted);
  persistedRef.current = persisted;

  const normalizedDraft = useMemo(() => normalizeAppearance(draft), [draft]);
  const dirty = useMemo(() => JSON.stringify(normalizedDraft) !== JSON.stringify(persisted), [normalizedDraft, persisted]);

  const customValidation = useMemo(
    () => validateCustomColors(draft.custom_primary, draft.custom_accent),
    [draft.custom_primary, draft.custom_accent],
  );
  const customActive = draft.palette === "personalizada";
  const canSave = dirty && (!customActive || customValidation.ok) && !saving;

  // Pré-visualização ao vivo: aplica o rascunho no documento enquanto a página está aberta.
  useEffect(() => {
    applyAppearance(normalizeAppearance(draft));
  }, [draft]);

  // Ao sair da página sem salvar, restaura a aparência persistida.
  useEffect(() => {
    return () => {
      applyAppearance(persistedRef.current);
    };
  }, []);

  const update = useCallback(<K extends keyof AppearanceSettings>(key: K, value: AppearanceSettings[K]) => {
    setError(null);
    setDraft((prev) => ({ ...prev, [key]: value }));
  }, []);

  const selectPalette = useCallback((paletteId: AppearanceSettings["palette"]) => {
    setError(null);
    setDraft((prev) => {
      const next: AppearanceSettings = { ...prev, palette: paletteId };
      if (paletteId === "personalizada") {
        // Se as cores guardadas não passam no contraste mínimo, sugere cores seguras.
        const p = normalizeHex(prev.custom_primary);
        const a = normalizeHex(prev.custom_accent);
        const pRatio = p ? contrastRatio(p, "#FFFFFF") ?? 0 : 0;
        const aRatio = a ? contrastRatio(a, "#FFFFFF") ?? 0 : 0;
        if (!p || pRatio + 1e-9 < MIN_TEXT_CONTRAST) next.custom_primary = CUSTOM_PALETTE.primary;
        if (!a || aRatio + 1e-9 < MIN_TEXT_CONTRAST) next.custom_accent = CUSTOM_PALETTE.accent;
      }
      return next;
    });
  }, []);

  const moveWidget = (index: number, direction: -1 | 1) => {
    setError(null);
    setDraft((prev) => {
      const list = [...prev.dashboard_widgets];
      const target = index + direction;
      if (target < 0 || target >= list.length) return prev;
      [list[index], list[target]] = [list[target], list[index]];
      return { ...prev, dashboard_widgets: list };
    });
  };

  const setWidgetVisible = (id: DashboardWidgetId, visible: boolean) => {
    setError(null);
    setDraft((prev) => ({
      ...prev,
      dashboard_widgets: prev.dashboard_widgets.map((w) => (w.id === id ? { ...w, visible } : w)),
    }));
  };

  const handleDiscard = () => {
    setError(null);
    setDraft(normalizeAppearance(persisted));
  };

  const handleRestoreDefaults = () => {
    setError(null);
    setDraft(normalizeAppearance({ ...DEFAULT_APPEARANCE, dashboard_widgets: DEFAULT_WIDGETS }));
  };

  const handleSave = async () => {
    if (!canSave) return;
    if (customActive && !customValidation.ok) {
      setError(customValidation.errors.join(" "));
      return;
    }
    setSaving(true);
    setError(null);
    try {
      const updated = await api.appearanceUpdate(normalizedDraft);
      const next = normalizeAppearance(updated.appearance);
      setDraft(next);
      applyAppearance(next);
      onSaved(updated);
      toast.success("Aparência salva neste dispositivo.");
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const paletteSwatch = (id: string) => {
    if (id === "personalizada") {
      return { primary: normalizeHex(draft.custom_primary) ?? CUSTOM_PALETTE.primary, accent: normalizeHex(draft.custom_accent) ?? CUSTOM_PALETTE.accent };
    }
    const def = paletteDef(id);
    return { primary: def.primary, accent: def.accent };
  };

  const visibleCount = draft.dashboard_widgets.filter((w) => w.visible).length;

  return (
    <div className="space-y-5">
      <div className="card flex flex-wrap items-center justify-between gap-3 px-5 py-4">
        <div className="min-w-0">
          <div className="flex items-center gap-2 text-[13px] font-semibold text-ink">
            <Palette className="size-4 text-primary" aria-hidden="true" />
            Personalização da interface
          </div>
          <p className="mt-1 max-w-2xl text-[12.5px] leading-relaxed text-muted">
            As alterações são pré-visualizadas na hora e ficam salvas em <span className="font-medium text-ink-soft">data/settings.json</span>{" "}
            (preferência local deste computador ou pendrive).
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {dirty ? <Badge tone="warning">Alterações não salvas</Badge> : <Badge tone="success">Sincronizado</Badge>}
          <Button variant="secondary" size="sm" onClick={handleRestoreDefaults} disabled={saving}>
            <RotateCcw className="size-3.5" aria-hidden="true" />
            Restaurar padrões
          </Button>
          <Button variant="secondary" size="sm" onClick={handleDiscard} disabled={!dirty || saving}>
            <Undo2 className="size-3.5" aria-hidden="true" />
            Descartar
          </Button>
          <Button size="sm" onClick={() => void handleSave()} loading={saving} disabled={!canSave}>
            {!saving ? <Save className="size-3.5" aria-hidden="true" /> : null}
            Salvar alterações
          </Button>
        </div>
      </div>

      {error ? (
        <Callout tone="danger" title="Não foi possível salvar a aparência">
          {error}
        </Callout>
      ) : null}

      {/* Tema */}
      <SectionCard
        icon={<Sun className="size-[18px]" aria-hidden="true" />}
        title="Tema"
        subtitle="Claro, escuro ou acompanhando automaticamente o tema do Windows"
      >
        <div role="radiogroup" aria-label="Tema" className="grid gap-3 sm:grid-cols-3">
          {THEME_OPTIONS.map((opt) => (
            <OptionCard
              key={opt.id}
              active={draft.theme === opt.id}
              onClick={() => update("theme", opt.id)}
              title={opt.name}
              description={opt.description}
              icon={THEME_ICONS[opt.id]}
            />
          ))}
        </div>
      </SectionCard>

      {/* Paleta */}
      <SectionCard
        icon={<Palette className="size-[18px]" aria-hidden="true" />}
        title="Paleta de cores"
        subtitle="Seis paletas prontas com contraste validado ou crie a sua com cores personalizadas"
        tone="accent"
      >
        <div role="radiogroup" aria-label="Paleta de cores" className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {ALL_PALETTES.map((p) => {
            const sw = paletteSwatch(p.id);
            const active = draft.palette === p.id;
            return (
              <button
                key={p.id}
                type="button"
                role="radio"
                aria-checked={active}
                onClick={() => selectPalette(p.id)}
                className={cn(
                  "group relative flex items-center gap-3 rounded-[var(--r-sm)] border p-3 text-left transition-all duration-150",
                  active
                    ? "border-primary bg-primary-50 shadow-[0_0_0_3px_var(--ring)]"
                    : "border-border bg-surface hover:border-border-strong hover:bg-surface-2",
                )}
              >
                <span
                  className="flex size-11 shrink-0 items-center justify-center rounded-xl text-white shadow-inner ring-1 ring-black/5"
                  style={{ background: `linear-gradient(135deg, ${sw.primary} 0%, ${sw.primary} 48%, ${sw.accent} 52%, ${sw.accent} 100%)` }}
                  aria-hidden="true"
                >
                  {p.id === "personalizada" ? <Palette className="size-5 drop-shadow" /> : null}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="flex items-center justify-between gap-2">
                    <span className="truncate text-[13px] font-semibold text-ink">{p.name}</span>
                    {active ? <CheckCircle2 className="size-4 shrink-0 text-primary" aria-hidden="true" /> : null}
                  </span>
                  <span className="mt-0.5 block truncate text-[11.5px] text-muted">{p.description}</span>
                  <span className="mt-1.5 flex items-center gap-1.5">
                    <span className="size-3 rounded-full ring-1 ring-black/10" style={{ backgroundColor: sw.primary }} title={`Primária ${sw.primary}`} />
                    <span className="size-3 rounded-full ring-1 ring-black/10" style={{ backgroundColor: sw.accent }} title={`Destaque ${sw.accent}`} />
                    <span className="font-mono text-[10.5px] text-muted">{p.id === "personalizada" ? "suas cores" : `${sw.primary} · ${sw.accent}`}</span>
                  </span>
                </span>
              </button>
            );
          })}
        </div>

        {customActive ? (
          <div className="mt-4 rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-4">
            <div className="mb-3 flex items-center gap-2 text-[13px] font-semibold text-ink">
              <SlidersHorizontal className="size-4 text-primary" aria-hidden="true" />
              Cores personalizadas
            </div>
            <div className="grid gap-4 sm:grid-cols-2">
              <ColorPickerField
                label="Cor primária"
                value={draft.custom_primary}
                invalid={!normalizeHex(draft.custom_primary)}
                onChange={(hex) => update("custom_primary", hex)}
                hint={
                  <span className="flex flex-wrap items-center gap-2">
                    Contraste sobre branco: <ContrastBadge ratio={contrastRatio(normalizeHex(draft.custom_primary) ?? "", "#FFFFFF")} />
                  </span>
                }
              />
              <ColorPickerField
                label="Cor de destaque"
                value={draft.custom_accent}
                invalid={!normalizeHex(draft.custom_accent)}
                onChange={(hex) => update("custom_accent", hex)}
                hint={
                  <span className="flex flex-wrap items-center gap-2">
                    Contraste sobre branco: <ContrastBadge ratio={contrastRatio(normalizeHex(draft.custom_accent) ?? "", "#FFFFFF")} />
                  </span>
                }
              />
            </div>
            {!customValidation.ok ? (
              <div className="mt-3 space-y-1.5">
                {customValidation.errors.map((msg) => (
                  <div key={msg} className="flex items-start gap-2 rounded-xl border border-danger-border bg-danger-50 px-3 py-2 text-[12px] font-medium text-danger" role="alert">
                    <AlertTriangle className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
                    {msg}
                  </div>
                ))}
                <p className="text-[11.5px] leading-relaxed text-muted">
                  Para garantir leitura confortável, o texto branco sobre as cores precisa de contraste mínimo de 4,5:1 (WCAG AA). Escolha um tom
                  mais escuro.
                </p>
              </div>
            ) : (
              <p className="mt-3 flex items-center gap-1.5 text-[12px] text-success">
                <CheckCircle2 className="size-3.5" aria-hidden="true" />
                Cores aprovadas no critério de contraste WCAG AA.
              </p>
            )}
          </div>
        ) : null}
      </SectionCard>

      {/* Tipografia */}
      <SectionCard
        icon={<Type className="size-[18px]" aria-hidden="true" />}
        title="Tipografia"
        subtitle="Fontes locais embutidas no aplicativo — funcionam sem internet"
      >
        <div role="radiogroup" aria-label="Fonte" className="grid gap-3 sm:grid-cols-3">
          {FONT_OPTIONS.map((opt) => (
            <OptionCard
              key={opt.id}
              active={draft.font === opt.id}
              onClick={() => update("font", opt.id)}
              title={opt.name}
              description={opt.description}
              preview={
                <span className="block rounded-lg border border-border bg-surface-2 px-3 py-2 text-[15px] font-semibold leading-tight text-ink" style={{ fontFamily: FONT_PREVIEW[opt.id] }}>
                  Sorriso saudável 0123
                  <span className="mt-0.5 block text-[11px] font-normal text-muted" style={{ fontFamily: FONT_PREVIEW[opt.id] }}>
                    Agenda, prontuário e financeiro
                  </span>
                </span>
              }
            />
          ))}
        </div>

        <div className="mt-5 grid gap-5 lg:grid-cols-3">
          <div>
            <div className="mb-2 text-[12.5px] font-semibold text-ink">Densidade</div>
            <div role="radiogroup" aria-label="Densidade" className="grid gap-2.5">
              {DENSITY_OPTIONS.map((opt) => (
                <OptionCard key={opt.id} active={draft.density === opt.id} onClick={() => update("density", opt.id)} title={opt.name} description={opt.description} />
              ))}
            </div>
          </div>
          <div>
            <div className="mb-2 text-[12.5px] font-semibold text-ink">Arredondamento</div>
            <div role="radiogroup" aria-label="Arredondamento" className="grid gap-2.5">
              {RADIUS_OPTIONS.map((opt) => (
                <OptionCard
                  key={opt.id}
                  active={draft.radius === opt.id}
                  onClick={() => update("radius", opt.id)}
                  title={opt.name}
                  description={opt.description}
                  preview={
                    <span className="flex items-center gap-2">
                      {[8, 12, 18].map((size) => (
                        <span
                          key={size}
                          className="block size-7 border-2 border-primary/50 bg-primary-50"
                          style={{ borderRadius: opt.id === "sm" ? 6 : opt.id === "md" ? 11 : 16 }}
                        />
                      ))}
                    </span>
                  }
                />
              ))}
            </div>
          </div>
          <div>
            <div className="mb-2 text-[12.5px] font-semibold text-ink">Movimento</div>
            <div role="radiogroup" aria-label="Movimento" className="grid gap-2.5">
              {MOTION_OPTIONS.map((opt) => (
                <OptionCard key={opt.id} active={draft.motion === opt.id} onClick={() => update("motion", opt.id)} title={opt.name} description={opt.description} />
              ))}
            </div>
            <p className="mt-2 text-[11.5px] leading-relaxed text-muted">
              A preferência “menos movimento” do Windows sempre prevalece sobre esta opção.
            </p>
          </div>
        </div>
      </SectionCard>

      {/* Layout e painel */}
      <SectionCard
        icon={<LayoutDashboard className="size-[18px]" aria-hidden="true" />}
        title="Layout e painel"
        subtitle="Barra lateral e organização dos cartões exibidos no painel inicial"
        tone="accent"
      >
        <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-3">
          <Switch
            checked={draft.sidebar_collapsed}
            onChange={(v) => update("sidebar_collapsed", v)}
            label={
              <span className="inline-flex items-center gap-1.5">
                <PanelLeft className="size-4 text-muted" aria-hidden="true" />
                Recolher menu lateral
              </span>
            }
            description="Deixa a barra lateral compacta, apenas com ícones, liberando espaço para as tabelas e formulários."
          />
        </div>

        <div className="mt-5">
          <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="text-[12.5px] font-semibold text-ink">Widgets do painel</div>
              <div className="text-[11.5px] text-muted">
                {visibleCount} de {draft.dashboard_widgets.length} visíveis · use as setas para reordenar
              </div>
            </div>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => update("dashboard_widgets", DEFAULT_WIDGETS)}
              disabled={JSON.stringify(draft.dashboard_widgets) === JSON.stringify(DEFAULT_WIDGETS)}
            >
              <RotateCcw className="size-3.5" aria-hidden="true" />
              Ordem padrão
            </Button>
          </div>
          <ul className="divide-y divide-border overflow-hidden rounded-[var(--r-sm)] border border-border">
            {draft.dashboard_widgets.map((w, index) => {
              const meta = DASHBOARD_WIDGETS.find((m) => m.id === w.id);
              if (!meta) return null;
              return (
                <li key={w.id} className="flex items-center gap-3 bg-surface px-3.5 py-2.5">
                  <span className="flex size-7 shrink-0 items-center justify-center rounded-lg bg-surface-2 text-[11px] font-semibold text-muted tnum">
                    {index + 1}
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[13px] font-medium text-ink">{meta.name}</div>
                    <div className="truncate text-[11.5px] text-muted">{meta.description}</div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      onClick={() => moveWidget(index, -1)}
                      disabled={index === 0}
                      aria-label={`Mover ${meta.name} para cima`}
                      title="Mover para cima"
                      className="flex size-7 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface-2 hover:text-ink disabled:cursor-not-allowed disabled:opacity-35"
                    >
                      <ChevronUp className="size-4" aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      onClick={() => moveWidget(index, 1)}
                      disabled={index === draft.dashboard_widgets.length - 1}
                      aria-label={`Mover ${meta.name} para baixo`}
                      title="Mover para baixo"
                      className="flex size-7 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface-2 hover:text-ink disabled:cursor-not-allowed disabled:opacity-35"
                    >
                      <ChevronDown className="size-4" aria-hidden="true" />
                    </button>
                  </div>
                  <Switch
                    checked={w.visible}
                    onChange={(v) => setWidgetVisible(w.id, v)}
                    srLabel={`Exibir widget ${meta.name}`}
                    className="shrink-0"
                  />
                </li>
              );
            })}
          </ul>
        </div>
      </SectionCard>

      {dirty ? (
        <div className="sticky bottom-0 z-10 flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius)] border border-border bg-surface/95 px-5 py-3 shadow-[var(--shadow-pop)] backdrop-blur">
          <span className="text-[12.5px] font-medium text-ink-soft">Você tem alterações de aparência não salvas.</span>
          <div className="flex items-center gap-2">
            <Button variant="secondary" size="sm" onClick={handleDiscard} disabled={saving}>
              Descartar
            </Button>
            <Button size="sm" onClick={() => void handleSave()} loading={saving} disabled={!canSave}>
              {!saving ? <Save className="size-3.5" aria-hidden="true" /> : null}
              Salvar alterações
            </Button>
          </div>
        </div>
      ) : null}

      {saving ? (
        <div className="flex items-center justify-center gap-2 text-[12px] text-muted">
          <Spinner /> Salvando preferências de aparência...
        </div>
      ) : null}
    </div>
  );
}

// Mantém o tipo OptionDef referenciado para futuras extensões de opções.
export type { OptionDef };
