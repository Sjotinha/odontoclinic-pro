import { describe, expect, it } from "vitest";
import type { ArtTheme, DocumentArtOverride, DocumentArtOverrideEntry } from "../../lib/types";
import {
  ART_TEMPLATE_VARIABLES,
  artFormatLabel,
  BLUE_PALETTE,
  buildPreviewDoc,
  buildPreviewVars,
  contrastRatio,
  localThemeWarnings,
  overrideMarkerIssues,
  resolveArtText,
  titleHintFor,
  unresolvedMarkers,
  validateArtTemplateText,
} from "./documentArt";

function baseTheme(overrides: Partial<ArtTheme> = {}): ArtTheme {
  return {
    schema: 1,
    preset_id: "editorial_clinico",
    name: "Editorial Clínico",
    colors: {
      primary: "#0F5257",
      primary_light: "#1B7A80",
      secondary: "#C8B496",
      tint: "#F3F8F8",
      tint_strong: "#E4EFEF",
      border: "#D5E2E2",
      ink: "#1E293B",
      muted: "#5A6B73",
      paper: "#FFFFFF",
    },
    font_family: "SERIF",
    base_font_size: 10.5,
    margin_preset: "STANDARD",
    continuation: "COMPACT",
    header: {
      top_bar: true,
      curves: true,
      divider: true,
      frame: false,
      show_logo: true,
      logo_frame: "NONE",
      logo_align: "LEFT",
      logo_height_px: 56,
      fallback: "EMBLEM",
      contact_in_header: false,
    },
    watermark: { show: true, opacity: 0.045, style: "EMBLEM" },
    patient_card: true,
    footer: { show_page_numbers: true, show_document_id: true, show_contact: true, custom_text: "" },
    seal_text: "",
    rubrica_text: "",
    ...overrides,
  };
}

function overrideEntry(docType: string, docOverride: DocumentArtOverride): DocumentArtOverrideEntry {
  return { doc_type: docType, label: docType, doc_override: docOverride };
}

describe("documentArt — marcadores e variáveis", () => {
  it("lista as 14 variáveis disponíveis nos textos padrão", () => {
    expect(ART_TEMPLATE_VARIABLES).toHaveLength(14);
    const keys = ART_TEMPLATE_VARIABLES.map((v) => v.key);
    for (const expected of [
      "paciente.nome",
      "paciente.nome_social",
      "paciente.cpf",
      "paciente.endereco",
      "dentista.nome",
      "dentista.cro_uf",
      "clinica.nome",
      "clinica.epao",
      "clinica.cnpj",
      "clinica.rt_nome",
      "clinica.rt_cro",
      "clinica.telefone",
      "data.extenso",
      "data.hoje",
    ]) {
      expect(keys).toContain(expected);
    }
  });

  it("valida sintaxe dos marcadores e rejeita variáveis desconhecidas", () => {
    expect(validateArtTemplateText("Olá {{paciente.nome}} — {{clinica.nome}}")).toBeNull();
    expect(validateArtTemplateText("Sem marcadores")).toBeNull();
    expect(validateArtTemplateText("Marcador aberto {{paciente.nome")).toMatch(/não fechado/);
    expect(validateArtTemplateText("Fechado solto }}")).toMatch(/sem abertura/);
    expect(validateArtTemplateText("{{variavel.desconhecida}}")).toMatch(/Variável desconhecida/);
    expect(validateArtTemplateText("{{ paciente.nome }}")).toBeNull();
  });

  it("resolve marcadores e deixa pendentes visíveis na prévia", () => {
    const vars = buildPreviewVars("Clínica Teste");
    expect(resolveArtText("Dr(a). {{paciente.nome}} — {{clinica.nome}}", vars)).toBe(
      "Dr(a). Maria Clara de Almeida — Clínica Teste",
    );
    expect(resolveArtText("Olá {{paciente.nome_social}}", vars)).toBe("Olá ");
    expect(resolveArtText("Texto {{desconhecida}}", vars)).toBe("Texto {{desconhecida}}");
    expect(resolveArtText("", vars)).toBe("");
  });

  it("identifica marcadores não preenchidos obrigatórios sem acusar os opcionais vazios", () => {
    const vars = buildPreviewVars();
    expect(unresolvedMarkers("{{paciente.nome}} {{paciente.nome_social}} {{clinica.epao}}", vars)).toEqual([]);
    expect(unresolvedMarkers("{{paciente.endereco}} {{paciente.cpf}}", {})).toEqual([
      "{{paciente.endereco}}",
      "{{paciente.cpf}}",
    ]);
    expect(unresolvedMarkers("{{desconhecida}}", vars)).toEqual(["{{desconhecida}}"]);
    expect(overrideMarkerIssues([], vars)).toEqual([]);
    const issues = overrideMarkerIssues(
      [
        { intro_text: "Paciente {{paciente.cpf}}" },
        { footer_text: "Contato {{clinica.telefone}}" },
      ],
      {},
    );
    expect(issues.length).toBe(2);
    expect(issues[0]).toMatch(/Marcador não preenchido/);
    const invalid = overrideMarkerIssues([{ closing_text: "{{foo.bar}}" }], vars);
    expect(invalid[0]).toMatch(/Variável desconhecida/);
  });
});

describe("documentArt — avisos de legibilidade e conformidade", () => {
  it("calcula contraste WCAG e não gera avisos para o tema padrão", () => {
    expect(contrastRatio("#000000", "#FFFFFF")).toBeCloseTo(21, 5);
    expect(contrastRatio("#FFFFFF", "#FFFFFF")).toBeCloseTo(1, 5);
    expect(contrastRatio("inválida", "#FFFFFF")).toBeNull();
    expect(localThemeWarnings(baseTheme())).toEqual([]);
  });

  it("alerta contraste baixo de texto/primária/secundária", () => {
    const theme = baseTheme();
    theme.colors.ink = "#DDDDDD";
    theme.colors.primary = "#A7D8DB";
    theme.colors.muted = "#CCCCCC";
    const warnings = localThemeWarnings(theme);
    expect(warnings.some((w) => w.includes("Texto (ink) sobre o papel"))).toBe(true);
    expect(warnings.some((w) => w.includes("Texto primário sobre o papel"))).toBe(true);
    expect(warnings.some((w) => w.includes("Texto secundário (muted)"))).toBe(true);
  });

  it("alerta opacidade da marca d'água acima de 12% e não alerta em 12% ou menos", () => {
    const atLimit = baseTheme();
    atLimit.watermark.opacity = 0.12;
    expect(localThemeWarnings(atLimit).some((w) => w.includes("marca d'água"))).toBe(false);

    const above = baseTheme();
    above.watermark.opacity = 0.15;
    const warnings = localThemeWarnings(above);
    expect(warnings.some((w) => w.includes("marca d'água") && w.includes("15%"))).toBe(true);

    // Com marca d'água desligada a opacidade não gera aviso.
    const hidden = baseTheme();
    hidden.watermark.show = false;
    hidden.watermark.opacity = 0.15;
    expect(localThemeWarnings(hidden)).toEqual([]);
  });

  it("alerta marcador inválido no rodapé livre", () => {
    const theme = baseTheme();
    theme.footer.custom_text = "Fale com {{clinica.desconhecida}}";
    expect(localThemeWarnings(theme).some((w) => w.includes("Rodapé livre"))).toBe(true);
  });
});

describe("documentArt — prévia por tipo de documento e travas legais", () => {
  const vars = buildPreviewVars("Clínica Sorriso Odontologia");

  it("Notificação B sempre usa paleta azul, A4, 2 vias e aviso SNCR em qualquer preset", () => {
    const rotated = baseTheme({ preset_id: "boutique_terracota", name: "Boutique Terracota" });
    rotated.colors.primary = "#FF0000";
    const doc = buildPreviewDoc({
      theme: rotated,
      overrides: [overrideEntry("NOTIFICACAO_B", { show_watermark: false, seal_text: "Outro selo" })],
      docType: "NOTIFICACAO_B",
      vars,
      titleHint: titleHintFor("NOTIFICACAO_B"),
    });
    expect(doc.blueLocked).toBe(true);
    expect(doc.format).toBe("A4");
    expect(doc.pages).toBe(2);
    expect(doc.theme.colors.primary).toBe(BLUE_PALETTE.primary);
    expect(doc.theme.colors.primary_light).toBe(BLUE_PALETTE.primary_light);
    expect(doc.theme.colors.tint).toBe(BLUE_PALETTE.tint);
    expect(doc.seal).toBe("NOTIFICAÇÃO DE RECEITA B");
    expect(doc.legalNotice).toMatch(/SNCR/);
    expect(doc.viaLabels).toEqual(["1ª via - Retenção pela Farmácia", "2ª via Paciente"]);
  });

  it("Contrato sempre usa A4, 2 vias e rubricas em todas as páginas mesmo com sobrescrita", () => {
    const doc = buildPreviewDoc({
      theme: baseTheme({ preset_id: "economico_pb", name: "Econômico P&B" }),
      overrides: [overrideEntry("CONTRATO", { page_format: "A5" as never })],
      docType: "CONTRATO",
      vars,
      titleHint: titleHintFor("CONTRATO"),
    });
    expect(doc.contractRubrics).toBe(true);
    expect(doc.format).toBe("A4");
    expect(doc.pages).toBe(2);
    expect(doc.legalNotice === "" || doc.contractRubrics).toBe(true);
  });

  it("aplica sobrescrita de formato, título, selo, toggles e textos com variáveis", () => {
    const doc = buildPreviewDoc({
      theme: baseTheme(),
      overrides: [
        overrideEntry("RECEITA_SIMPLES", {
          page_format: "A4_2UP",
          custom_title: "Receituário de {{paciente.nome}}",
          seal_text: "VIA {{data.hoje}}",
          header_text: "Paciente: {{paciente.nome}}",
          intro_text: "Uso oral para {{paciente.nome}}.",
          closing_text: "Retorno em 7 dias — {{clinica.nome}}.",
          footer_text: "{{clinica.telefone}} · {{clinica.cnpj}}",
          show_watermark: false,
          show_curves: false,
          contact_in_header: true,
          contact_in_footer: false,
          watermark_opacity: 0.1,
        }),
      ],
      docType: "RECEITA_SIMPLES",
      vars,
      titleHint: titleHintFor("RECEITA_SIMPLES"),
    });
    expect(doc.format).toBe("A4_2UP");
    expect(doc.pages).toBe(2);
    expect(doc.title).toBe("Receituário de Maria Clara de Almeida");
    expect(doc.seal).toBe("VIA 31/12/2026");
    expect(doc.headerText).toBe("Paciente: Maria Clara de Almeida");
    expect(doc.introText).toBe("Uso oral para Maria Clara de Almeida.");
    expect(doc.closingText).toBe("Retorno em 7 dias — Clínica Sorriso Odontologia.");
    expect(doc.footerText).toBe("(11) 3000-0000 · 12.345.678/0001-90");
    expect(doc.theme.watermark.show).toBe(false);
    expect(doc.theme.watermark.opacity).toBe(0.1);
    expect(doc.theme.header.curves).toBe(false);
    expect(doc.theme.header.contact_in_header).toBe(true);
    expect(doc.theme.footer.show_contact).toBe(false);
  });

  it("formata rótulos de formato e títulos de exemplo", () => {
    expect(artFormatLabel("A4")).toContain("A4");
    expect(artFormatLabel("A5")).toContain("A5");
    expect(artFormatLabel("A4_2UP")).toContain("2 vias");
    expect(artFormatLabel("X")).toBe("X");
    expect(titleHintFor("CONTRATO")).toMatch(/Contrato/);
    expect(titleHintFor("DESCONHECIDO")).toBe("Documento");
  });
});
