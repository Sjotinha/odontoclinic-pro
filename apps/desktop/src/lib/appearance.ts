// Aparência e personalização (Fase 2): paletas, contraste WCAG, fontes e aplicação dos tokens no DOM.
// A validação definitiva é feita no backend Rust; aqui há pré-visualização e feedback imediato.

import type {
  AppearanceDensity,
  AppearanceFont,
  AppearanceMotion,
  AppearancePalette,
  AppearanceRadius,
  AppearanceSettings,
  AppearanceTheme,
  DashboardWidgetId,
  DashboardWidgetPref,
} from "./types";

export const MIN_TEXT_CONTRAST = 4.5;
export const MIN_ACCENT_CONTRAST = 3.0;

export interface PaletteDef {
  id: AppearancePalette;
  name: string;
  description: string;
  /** Cor primária de referência no tema claro. */
  primary: string;
  /** Cor de destaque de referência no tema claro. */
  accent: string;
}

export const NAMED_PALETTES: PaletteDef[] = [
  { id: "azul-clinico", name: "Azul Clínico", description: "Confiança e serenidade", primary: "#2563EB", accent: "#0F766E" },
  { id: "verde-saude", name: "Verde Saúde", description: "Frescor e bem-estar", primary: "#047857", accent: "#0F766E" },
  { id: "roxo-bemestar", name: "Roxo Bem-estar", description: "Delicado e acolhedor", primary: "#6D28D9", accent: "#BE185D" },
  { id: "coral-odonto", name: "Coral Odonto", description: "Energia e proximidade", primary: "#BE123C", accent: "#C2410C" },
  { id: "grafite", name: "Grafite", description: "Sóbrio e objetivo", primary: "#1F2937", accent: "#0F766E" },
  { id: "areia", name: "Areia", description: "Quente e natural", primary: "#B45309", accent: "#0F766E" },
];

export const CUSTOM_PALETTE: PaletteDef = {
  id: "personalizada",
  name: "Personalizada",
  description: "Suas cores, com contraste validado",
  primary: "#2563EB",
  accent: "#0F766E",
};

export const ALL_PALETTES: PaletteDef[] = [...NAMED_PALETTES, CUSTOM_PALETTE];

export function paletteDef(id: string): PaletteDef {
  return ALL_PALETTES.find((p) => p.id === id) ?? NAMED_PALETTES[0];
}

export interface OptionDef<T extends string> {
  id: T;
  name: string;
  description?: string;
}

export const THEME_OPTIONS: OptionDef<AppearanceTheme>[] = [
  { id: "light", name: "Claro", description: "Superfícies claras e leves" },
  { id: "dark", name: "Escuro", description: "Ideal para ambientes com pouca luz" },
  { id: "system", name: "Sistema", description: "Acompanha o tema do Windows" },
];

export const FONT_OPTIONS: OptionDef<AppearanceFont>[] = [
  { id: "inter", name: "Inter", description: "Neutra e altamente legível" },
  { id: "plus-jakarta", name: "Plus Jakarta Sans", description: "Moderna e acolhedora" },
  { id: "dm-sans", name: "DM Sans", description: "Geométrica e limpa" },
];

export const DENSITY_OPTIONS: OptionDef<AppearanceDensity>[] = [
  { id: "comfortable", name: "Confortável", description: "Mais respiro entre os elementos" },
  { id: "compact", name: "Compacta", description: "Mais informações na mesma tela" },
];

export const RADIUS_OPTIONS: OptionDef<AppearanceRadius>[] = [
  { id: "sm", name: "Suave", description: "Cantos discretos" },
  { id: "md", name: "Equilibrado", description: "Padrão do OdontoClinic Pro" },
  { id: "lg", name: "Arredondado", description: "Cantos generosos" },
];

export const MOTION_OPTIONS: OptionDef<AppearanceMotion>[] = [
  { id: "full", name: "Completa", description: "Transições e micro-interações suaves" },
  { id: "subtle", name: "Sutil", description: "Apenas o essencial, mais rápido" },
  { id: "off", name: "Desativada", description: "Sem animações" },
];

export interface WidgetMeta {
  id: DashboardWidgetId;
  name: string;
  description: string;
}

export const DASHBOARD_WIDGETS: WidgetMeta[] = [
  { id: "welcome", name: "Boas-vindas", description: "Saudação, data e status da sessão" },
  { id: "indicators", name: "Indicadores", description: "Contadores da clínica e do sistema" },
  { id: "finance_overview", name: "Visão financeira", description: "A receber, caixa, comissões, estoque e gráfico mensal" },
  { id: "quick_actions", name: "Ações rápidas", description: "Atalhos para os módulos mais usados" },
  { id: "recent_activity", name: "Atividade recente", description: "Últimos eventos da trilha de auditoria" },
  { id: "patients_overview", name: "Pacientes", description: "Resumo de pacientes e alertas críticos" },
  { id: "device_data", name: "Dados no dispositivo", description: "Caminhos da pasta portátil e backups" },
];

export const DEFAULT_WIDGETS: DashboardWidgetPref[] = DASHBOARD_WIDGETS.map((w) => ({ id: w.id, visible: true }));

export const DEFAULT_APPEARANCE: AppearanceSettings = {
  theme: "light",
  palette: "azul-clinico",
  custom_primary: CUSTOM_PALETTE.primary,
  custom_accent: CUSTOM_PALETTE.accent,
  font: "inter",
  density: "comfortable",
  radius: "md",
  motion: "full",
  sidebar_collapsed: false,
  dashboard_widgets: DEFAULT_WIDGETS,
};

function pickOption<T extends string>(value: unknown, options: OptionDef<T>[], fallback: T): T {
  return options.some((o) => o.id === value) ? (value as T) : fallback;
}

/** Sanitiza a aparência recebida do backend (ou de settings.json antigo) preenchendo padrões. */
export function normalizeAppearance(raw: Partial<AppearanceSettings> | null | undefined): AppearanceSettings {
  const base = DEFAULT_APPEARANCE;
  const src = raw ?? {};
  const widgets: DashboardWidgetPref[] = [];
  if (Array.isArray(src.dashboard_widgets)) {
    for (const w of src.dashboard_widgets) {
      if (w && DASHBOARD_WIDGETS.some((meta) => meta.id === w.id) && !widgets.some((x) => x.id === w.id)) {
        widgets.push({ id: w.id, visible: w.visible !== false });
      }
    }
  }
  for (const meta of DASHBOARD_WIDGETS) {
    if (!widgets.some((x) => x.id === meta.id)) widgets.push({ id: meta.id, visible: true });
  }
  return {
    theme: pickOption(src.theme, THEME_OPTIONS, base.theme),
    palette: pickOption(src.palette, ALL_PALETTES.map((p) => ({ id: p.id, name: p.name })), base.palette),
    custom_primary: normalizeHex(src.custom_primary) ?? base.custom_primary,
    custom_accent: normalizeHex(src.custom_accent) ?? base.custom_accent,
    font: pickOption(src.font, FONT_OPTIONS, base.font),
    density: pickOption(src.density, DENSITY_OPTIONS, base.density),
    radius: pickOption(src.radius, RADIUS_OPTIONS, base.radius),
    motion: pickOption(src.motion, MOTION_OPTIONS, base.motion),
    sidebar_collapsed: src.sidebar_collapsed === true,
    dashboard_widgets: widgets,
  };
}

// ---------------------------------------------------------------------------
// Cor e contraste WCAG 2.x
// ---------------------------------------------------------------------------

/** Normaliza "#rrggbb" para "#RRGGBB". Retorna null se inválido. */
export function normalizeHex(raw: string | null | undefined): string | null {
  const s = (raw ?? "").trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}$/.test(s)) return null;
  return `#${s.toUpperCase()}`;
}

export function hexToRgb(hex: string): [number, number, number] | null {
  const norm = normalizeHex(hex);
  if (!norm) return null;
  return [
    Number.parseInt(norm.slice(1, 3), 16),
    Number.parseInt(norm.slice(3, 5), 16),
    Number.parseInt(norm.slice(5, 7), 16),
  ];
}

function channelLinear(v: number): number {
  const c = v / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

/** Luminância relativa WCAG (0 = preto, 1 = branco). */
export function relativeLuminance(hex: string): number | null {
  const rgb = hexToRgb(hex);
  if (!rgb) return null;
  return 0.2126 * channelLinear(rgb[0]) + 0.7152 * channelLinear(rgb[1]) + 0.0722 * channelLinear(rgb[2]);
}

/** Razão de contraste WCAG entre duas cores (1.0 a 21.0). */
export function contrastRatio(hexA: string, hexB: string): number | null {
  const la = relativeLuminance(hexA);
  const lb = relativeLuminance(hexB);
  if (la === null || lb === null) return null;
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

export type WcagLevel = "AAA" | "AA" | "AA-grande" | "insuficiente";

export function wcagLevel(ratio: number, min = MIN_TEXT_CONTRAST): WcagLevel {
  if (ratio >= 7) return "AAA";
  if (ratio >= min) return "AA";
  if (ratio >= 3) return "AA-grande";
  return "insuficiente";
}

export interface CustomColorValidation {
  ok: boolean;
  primaryRatio: number | null;
  accentRatio: number | null;
  errors: string[];
}

/** Valida as cores personalizadas sobre branco (mesma regra do backend: ≥ 4,5:1 para texto). */
export function validateCustomColors(primary: string, accent: string): CustomColorValidation {
  const errors: string[] = [];
  const p = normalizeHex(primary);
  const a = normalizeHex(accent);
  const primaryRatio = p ? contrastRatio(p, "#FFFFFF") : null;
  const accentRatio = a ? contrastRatio(a, "#FFFFFF") : null;
  if (!p) errors.push("Cor primária inválida: use o formato #RRGGBB.");
  else if (primaryRatio !== null && primaryRatio + 1e-9 < MIN_TEXT_CONTRAST) {
    errors.push(`Cor primária com contraste insuficiente (${primaryRatio.toFixed(2)}:1; mínimo 4,5:1).`);
  }
  if (!a) errors.push("Cor de destaque inválida: use o formato #RRGGBB.");
  else if (accentRatio !== null && accentRatio + 1e-9 < MIN_TEXT_CONTRAST) {
    errors.push(`Cor de destaque com contraste insuficiente (${accentRatio.toFixed(2)}:1; mínimo 4,5:1).`);
  }
  return { ok: errors.length === 0, primaryRatio, accentRatio, errors };
}

// ---------------------------------------------------------------------------
// Aplicação dos tokens no <html>
// ---------------------------------------------------------------------------

export function resolveTheme(theme: AppearanceTheme): "light" | "dark" {
  if (theme === "system") {
    return typeof window !== "undefined" && window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return theme;
}

/** Aplica tema, paleta, fonte, densidade, raio, movimento e cores personalizadas no documento. */
export function applyAppearance(appearance: AppearanceSettings): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.dataset.theme = resolveTheme(appearance.theme);
  root.dataset.themePref = appearance.theme;
  root.dataset.palette = appearance.palette;
  root.dataset.font = appearance.font;
  root.dataset.density = appearance.density;
  root.dataset.radius = appearance.radius;
  root.dataset.motion = appearance.motion;
  root.style.setProperty("--custom-primary", normalizeHex(appearance.custom_primary) ?? DEFAULT_APPEARANCE.custom_primary);
  root.style.setProperty("--custom-accent", normalizeHex(appearance.custom_accent) ?? DEFAULT_APPEARANCE.custom_accent);
}

type ViewTransitionDocument = Document & {
  startViewTransition?: (callback: () => void) => { finished: Promise<void> };
};

/**
 * Aplica a aparência usando View Transition nativa quando disponível e o movimento está ativo.
 * Em "Desativada" (ou sem suporte) a troca é instantânea.
 */
export function applyAppearanceAnimated(
  appearance: AppearanceSettings,
  options?: { animate?: boolean; onChange?: (next: AppearanceSettings) => void },
): void {
  if (typeof document === "undefined") return;
  const animate = options?.animate ?? true;
  const doc = document as ViewTransitionDocument;
  const run = () => {
    applyAppearance(appearance);
    options?.onChange?.(appearance);
  };
  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (animate && appearance.motion !== "off" && !reduce && typeof doc.startViewTransition === "function") {
    doc.startViewTransition(run);
  } else {
    run();
  }
}

/** Próximo estado ao alternar rapidamente entre claro e escuro (usado em atalhos). */
export function toggledTheme(appearance: AppearanceSettings): AppearanceTheme {
  const resolved = resolveTheme(appearance.theme);
  return resolved === "dark" ? "light" : "dark";
}
