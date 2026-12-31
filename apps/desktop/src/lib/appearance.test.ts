import { describe, expect, it } from "vitest";
import {
  ALL_PALETTES,
  contrastRatio,
  CUSTOM_PALETTE,
  DASHBOARD_WIDGETS,
  DEFAULT_APPEARANCE,
  MIN_TEXT_CONTRAST,
  NAMED_PALETTES,
  normalizeAppearance,
  normalizeHex,
  validateCustomColors,
  wcagLevel,
} from "./appearance";
import type { AppearanceSettings } from "./types";

describe("aparência e contraste (Fase 2)", () => {
  it("todas as paletas nomeadas têm contraste AA (≥ 4,5:1) sobre branco", () => {
    expect(NAMED_PALETTES.length).toBe(6);
    for (const palette of NAMED_PALETTES) {
      const primary = contrastRatio(palette.primary, "#FFFFFF");
      const accent = contrastRatio(palette.accent, "#FFFFFF");
      expect(primary, `${palette.id} primária`).not.toBeNull();
      expect(accent, `${palette.id} destaque`).not.toBeNull();
      expect(primary ?? 0, `${palette.id} primária`).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
      expect(accent ?? 0, `${palette.id} destaque`).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
    }
  });

  it("as cores padrão da paleta personalizada são aprovadas", () => {
    const v = validateCustomColors(CUSTOM_PALETTE.primary, CUSTOM_PALETTE.accent);
    expect(v.ok).toBe(true);
    expect(v.errors).toEqual([]);
    expect(v.primaryRatio ?? 0).toBeGreaterThanOrEqual(4.5);
    expect(v.accentRatio ?? 0).toBeGreaterThanOrEqual(4.5);
  });

  it("a aparência padrão é válida e contém todos os widgets visíveis", () => {
    expect(ALL_PALETTES.length).toBe(7);
    expect(DEFAULT_APPEARANCE.theme).toBe("light");
    expect(DEFAULT_APPEARANCE.palette).toBe("azul-clinico");
    expect(DEFAULT_APPEARANCE.dashboard_widgets.map((w) => w.id)).toEqual(DASHBOARD_WIDGETS.map((w) => w.id));
    expect(DEFAULT_APPEARANCE.dashboard_widgets.every((w) => w.visible)).toBe(true);
    expect(validateCustomColors(DEFAULT_APPEARANCE.custom_primary, DEFAULT_APPEARANCE.custom_accent).ok).toBe(true);
  });

  it("rejeita cores personalizadas com contraste insuficiente ou formato inválido", () => {
    const low = validateCustomColors("#FFFFFF", "#FDE68A");
    expect(low.ok).toBe(false);
    expect(low.errors.length).toBe(2);
    expect(low.errors[0]).toContain("contraste insuficiente");

    const invalid = validateCustomColors("#123", "roxo");
    expect(invalid.ok).toBe(false);
    expect(invalid.errors.length).toBe(2);
    expect(invalid.errors[0]).toContain("#RRGGBB");
    expect(invalid.primaryRatio).toBeNull();
  });

  it("calcula razão de contraste WCAG e classifica níveis", () => {
    expect(contrastRatio("#000000", "#FFFFFF") ?? 0).toBeCloseTo(21, 5);
    expect(contrastRatio("#FFFFFF", "#FFFFFF") ?? 0).toBeCloseTo(1, 5);
    expect(contrastRatio("#777777", "#FFFFFF") ?? 0).toBeLessThan(4.5);
    expect(contrastRatio("invalida", "#FFFFFF")).toBeNull();
    expect(wcagLevel(21)).toBe("AAA");
    expect(wcagLevel(7)).toBe("AAA");
    expect(wcagLevel(5)).toBe("AA");
    expect(wcagLevel(4.5)).toBe("AA");
    expect(wcagLevel(3.5)).toBe("AA-grande");
    expect(wcagLevel(2)).toBe("insuficiente");
  });

  it("normaliza cores hexadecimais", () => {
    expect(normalizeHex("#2563eb")).toBe("#2563EB");
    expect(normalizeHex("2563EB")).toBe("#2563EB");
    expect(normalizeHex("  #0f766e ")).toBe("#0F766E");
    expect(normalizeHex("#12345")).toBeNull();
    expect(normalizeHex("#GGGGGG")).toBeNull();
    expect(normalizeHex(null)).toBeNull();
  });

  it("sanitiza aparência recebida: descarta widgets desconhecidos/duplicados e completa os ausentes", () => {
    const raw = {
      theme: "neon" as never,
      palette: "personalizada",
      font: "comic" as never,
      density: "compact",
      radius: "xl" as never,
      motion: "subtle",
      sidebar_collapsed: true,
      custom_primary: "#0f766e",
      custom_accent: "invalida",
      dashboard_widgets: [
        { id: "device_data" as const, visible: false },
        { id: "device_data" as const, visible: true },
        { id: "bogus" as never, visible: true },
        { id: "welcome" as const, visible: true },
      ],
    };
    const out = normalizeAppearance(raw as unknown as Partial<AppearanceSettings>);
    expect(out.theme).toBe("light");
    expect(out.palette).toBe("personalizada");
    expect(out.font).toBe("inter");
    expect(out.density).toBe("compact");
    expect(out.radius).toBe("md");
    expect(out.motion).toBe("subtle");
    expect(out.sidebar_collapsed).toBe(true);
    expect(out.custom_primary).toBe("#0F766E");
    expect(out.custom_accent).toBe(DEFAULT_APPEARANCE.custom_accent);
    expect(out.dashboard_widgets.length).toBe(DASHBOARD_WIDGETS.length);
    // Ordem preservada para os conhecidos, duplicado descartado, ausentes adicionados visíveis no fim
    expect(out.dashboard_widgets[0]).toEqual({ id: "device_data", visible: false });
    expect(out.dashboard_widgets[1]).toEqual({ id: "welcome", visible: true });
    expect(out.dashboard_widgets.filter((w) => w.id === "device_data").length).toBe(1);
    expect(out.dashboard_widgets.slice(2).every((w) => w.visible)).toBe(true);
    expect(new Set(out.dashboard_widgets.map((w) => w.id)).size).toBe(DASHBOARD_WIDGETS.length);
  });

  it("normaliza entradas nulas ou vazias para o padrão", () => {
    expect(normalizeAppearance(null)).toEqual(DEFAULT_APPEARANCE);
    expect(normalizeAppearance({})).toEqual(DEFAULT_APPEARANCE);
  });
});
