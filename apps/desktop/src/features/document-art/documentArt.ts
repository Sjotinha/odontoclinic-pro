import type {
  ArtDocType,
  ArtTheme,
  DocumentArtOverride,
  DocumentArtOverrideEntry,
} from "../../lib/types";

/** Rótulos de formato de página do estúdio de artes. */
export const ART_FORMAT_LABELS: Record<string, string> = {
  A4: "A4 retrato (210 × 297 mm)",
  A5: "A5 retrato (148 × 210 mm)",
  A4_2UP: "A4 com 2 vias A5 lado a lado",
};

export function artFormatLabel(format: string): string {
  return ART_FORMAT_LABELS[format] ?? format;
}

/** Variáveis disponíveis nos textos padrão das artes (espelha o backend). */
export const ART_TEMPLATE_VARIABLES: { key: string; label: string }[] = [
  { key: "paciente.nome", label: "Nome do paciente" },
  { key: "paciente.nome_social", label: "Nome social" },
  { key: "paciente.cpf", label: "CPF do paciente" },
  { key: "paciente.endereco", label: "Endereço do paciente" },
  { key: "dentista.nome", label: "Nome do dentista" },
  { key: "dentista.cro_uf", label: "CRO do dentista" },
  { key: "clinica.nome", label: "Nome da clínica" },
  { key: "clinica.epao", label: "Registro EPAO" },
  { key: "clinica.cnpj", label: "CNPJ/CPF da clínica" },
  { key: "clinica.rt_nome", label: "Responsável técnico" },
  { key: "clinica.rt_cro", label: "CRO do responsável técnico" },
  { key: "clinica.telefone", label: "Telefone da clínica" },
  { key: "data.extenso", label: "Data por extenso" },
  { key: "data.hoje", label: "Data de hoje (dd/mm/aaaa)" },
];

const KNOWN_VARIABLES = new Set(["paciente", ...ART_TEMPLATE_VARIABLES.map((v) => v.key)]);
const OPTIONAL_EMPTY_VARIABLES = new Set([
  "paciente.nome_social",
  "clinica.epao",
  "clinica.rt_nome",
  "clinica.rt_cro",
]);

/** Variáveis de demonstração usadas na prévia ao vivo do estúdio. */
export function buildPreviewVars(clinicName?: string | null): Record<string, string> {
  return {
    "paciente.nome": "Maria Clara de Almeida",
    "paciente.nome_social": "",
    "paciente.cpf": "529.982.247-25",
    "paciente.endereco": "Av. Paulista, 1000, Sala 42 — Bela Vista — São Paulo/SP — CEP 01310-100",
    "dentista.nome": "Dra. Ana Beatriz Souza",
    "dentista.cro_uf": "CRO-SP 12345",
    "clinica.nome": clinicName?.trim() || "Clínica Sorriso Odontologia",
    "clinica.epao": "EPAO-SP 12345",
    "clinica.cnpj": "12.345.678/0001-90",
    "clinica.rt_nome": "Dra. Ana Beatriz Souza",
    "clinica.rt_cro": "CRO-SP 12345",
    "clinica.telefone": "(11) 3000-0000",
    "data.extenso": "31 de dezembro de 2026",
    "data.hoje": "31/12/2026",
  };
}

/**
 * Valida a sintaxe dos marcadores `{{...}}` de um texto de arte.
 * Retorna a mensagem de erro ou `null` quando o texto é aceito pelo backend.
 */
export function validateArtTemplateText(text: string): string | null {
  let rest = text;
  while (true) {
    const start = rest.indexOf("{{");
    if (start < 0) break;
    const after = rest.slice(start + 2);
    const end = after.indexOf("}}");
    if (end < 0) return "Marcador não fechado no texto da arte (use {{variavel}}).";
    const name = after.slice(0, end).trim().toLowerCase();
    if (!KNOWN_VARIABLES.has(name)) {
      return `Variável desconhecida no texto da arte: {{${after.slice(0, end).trim()}}}.`;
    }
    rest = after.slice(end + 2);
  }
  if (rest.includes("}}")) return "Marcador '}}' sem abertura no texto da arte.";
  return null;
}

/** Resolve os marcadores preenchidos; marcadores pendentes permanecem visíveis na prévia. */
export function resolveArtText(text: string, vars: Record<string, string>): string {
  if (!text.trim()) return "";
  return text.replace(/\{\{([^}]*)\}\}/g, (_match, raw: string) => {
    const key = raw.trim().toLowerCase();
    const value = vars[key];
    if (value === undefined) return `{{${raw.trim()}}}`;
    return value;
  });
}

/** Lista marcadores que não serão preenchidos com os dados de demonstração. */
export function unresolvedMarkers(text: string, vars: Record<string, string>): string[] {
  const out: string[] = [];
  const re = /\{\{([^}]*)\}\}/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    const key = m[1].trim().toLowerCase();
    const value = vars[key];
    if (!KNOWN_VARIABLES.has(key)) {
      out.push(`{{${m[1].trim()}}}`);
    } else if ((value === undefined || value.trim() === "") && !OPTIONAL_EMPTY_VARIABLES.has(key)) {
      out.push(`{{${m[1].trim()}}}`);
    }
  }
  return out;
}

function hexToRgb(hex: string): [number, number, number] | null {
  const m = /^#?([0-9a-fA-F]{6})$/.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function channelLum(c: number): number {
  const s = c / 255;
  return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
}

/** Razão de contraste WCAG 2.x entre duas cores hexadecimais. */
export function contrastRatio(foreground: string, background: string): number | null {
  const a = hexToRgb(foreground);
  const b = hexToRgb(background);
  if (!a || !b) return null;
  const la = 0.2126 * channelLum(a[0]) + 0.7152 * channelLum(a[1]) + 0.0722 * channelLum(a[2]);
  const lb = 0.2126 * channelLum(b[0]) + 0.7152 * channelLum(b[1]) + 0.0722 * channelLum(b[2]);
  const lighter = Math.max(la, lb);
  const darker = Math.min(la, lb);
  return (lighter + 0.05) / (darker + 0.05);
}

/**
 * Avisos de legibilidade/conformidade em tempo real (espelham `ArtTheme::warnings` do backend).
 */
export function localThemeWarnings(theme: ArtTheme): string[] {
  const out: string[] = [];
  const checks: { label: string; color: string; bg: string; min: number }[] = [
    { label: "Texto (ink) sobre o papel", color: theme.colors.ink, bg: theme.colors.paper, min: 4.5 },
    { label: "Texto primário sobre o papel", color: theme.colors.primary, bg: theme.colors.paper, min: 3.0 },
    { label: "Texto secundário (muted) sobre o papel", color: theme.colors.muted, bg: theme.colors.paper, min: 4.5 },
    { label: "Texto primário sobre o fundo suave", color: theme.colors.primary, bg: theme.colors.tint, min: 3.0 },
  ];
  for (const c of checks) {
    const ratio = contrastRatio(c.color, c.bg);
    if (ratio !== null && ratio + 1e-9 < c.min) {
      out.push(`${c.label}: contraste ${ratio.toFixed(2)}:1 abaixo do mínimo WCAG de ${c.min.toFixed(1)}:1.`);
    }
  }
  if (theme.watermark.show && theme.watermark.opacity > 0.12 + 1e-6) {
    out.push(
      `Opacidade da marca d'água em ${Math.round(theme.watermark.opacity * 100)}% (acima de 12%) pode comprometer a leitura do documento.`,
    );
  }
  const footerErr = validateArtTemplateText(theme.footer.custom_text);
  if (footerErr) out.push(`Rodapé livre: ${footerErr}`);
  return out;
}

/** Textos de sobrescrita que contêm marcadores inválidos ou não resolvidos no exemplo. */
export function overrideMarkerIssues(
  overrides: DocumentArtOverride[],
  vars: Record<string, string>,
): string[] {
  const out: string[] = [];
  const fields: (keyof DocumentArtOverride)[] = [
    "custom_title",
    "seal_text",
    "header_text",
    "intro_text",
    "closing_text",
    "footer_text",
  ];
  for (const ov of overrides) {
    for (const f of fields) {
      const v = ov[f];
      if (typeof v !== "string" || !v.trim()) continue;
      const syntax = validateArtTemplateText(v);
      if (syntax) {
        out.push(syntax);
        continue;
      }
      const pending = unresolvedMarkers(v, vars);
      if (pending.length > 0) {
        out.push(`Marcador não preenchido nos textos do tipo de documento: ${pending.join(", ")}.`);
      }
    }
  }
  return out;
}

export const NOTIFICACAO_B_NOTICE =
  "Notificação de Receita B — talonário numerado SNCR (ANVISA); válida por 30 dias a contar da emissão. 1ª via - Retenção pela Farmácia · 2ª via Paciente.";
export const CONTRATO_LOCK_NOTICE =
  "Contrato: rubricas do Contratante e da Contratada em todas as páginas (obrigatório em qualquer preset).";

export const BLUE_PALETTE = {
  primary: "#1E3A8A",
  primary_light: "#2563EB",
  secondary: "#93C5FD",
  tint: "#EFF6FF",
  tint_strong: "#DBEAFE",
  border: "#BFDBFE",
  ink: "#1E293B",
  muted: "#5A6B73",
  paper: "#FFFFFF",
} as const;

export interface PreviewDoc {
  docType: string;
  label: string;
  format: string;
  title: string;
  seal: string;
  headerText: string;
  introText: string;
  closingText: string;
  footerText: string;
  legalNotice: string;
  contractRubrics: boolean;
  blueLocked: boolean;
  theme: ArtTheme;
  pages: number;
  viaLabels: string[];
}

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

/**
 * Tema efetivo para a prévia: tema global + sobrescrita do tipo de documento + travas legais CFO.
 */
export function buildPreviewDoc(args: {
  theme: ArtTheme;
  overrides: DocumentArtOverrideEntry[];
  docType: string;
  vars: Record<string, string>;
  titleHint: string;
}): PreviewDoc {
  const { theme: baseTheme, overrides, docType, vars, titleHint } = args;
  const theme = clone(baseTheme);
  const ov = overrides.find((o) => o.doc_type === docType)?.doc_override ?? {};
  const resolve = (v: string | null | undefined) => resolveArtText(v ?? "", vars);

  if (ov.show_watermark === false) theme.watermark.show = false;
  if (ov.show_watermark === true) theme.watermark.show = true;
  if (typeof ov.watermark_opacity === "number") theme.watermark.opacity = ov.watermark_opacity;
  if (typeof ov.show_curves === "boolean") theme.header.curves = ov.show_curves;
  if (typeof ov.contact_in_header === "boolean") theme.header.contact_in_header = ov.contact_in_header;
  if (typeof ov.contact_in_footer === "boolean") theme.footer.show_contact = ov.contact_in_footer;

  const defaultFormats: Record<string, string> = {
    RECEITA_SIMPLES: "A5",
    RECEITA_MAGISTRAL: "A5",
    ATESTADOS_DECLARACOES: "A5",
  };
  let format = ov.page_format?.trim() || defaultFormats[docType] || "A4";
  let seal = resolve(ov.seal_text) || theme.seal_text;
  const lockedTitle = ov.custom_title?.trim() ? resolve(ov.custom_title) : titleHint;
  let title = lockedTitle;
  let legalNotice = "";
  let contractRubrics = false;
  let blueLocked = false;
  let pages = 1;
  let viaLabels: string[] = [];

  switch (docType) {
    case "NOTIFICACAO_B":
      theme.colors = { ...theme.colors, ...BLUE_PALETTE };
      format = "A4";
      seal = "NOTIFICAÇÃO DE RECEITA B";
      legalNotice = NOTIFICACAO_B_NOTICE;
      blueLocked = true;
      pages = 2;
      viaLabels = ["1ª via - Retenção pela Farmácia", "2ª via Paciente"];
      break;
    case "RECEITA_CONTROLE_ESPECIAL":
      pages = 2;
      viaLabels = ["1ª via - Retenção pela Farmácia", "2ª via Paciente"];
      break;
    case "RECEITA_MAGISTRAL":
      pages = 2;
      viaLabels = ["1ª via — Farmácia", "2ª via — Paciente"];
      break;
    case "CONTRATO":
      format = "A4";
      contractRubrics = true;
      pages = 2;
      viaLabels = ["1ª via — Paciente", "2ª via — Clínica"];
      break;
    case "TCLE":
      format = "A4";
      pages = 1;
      break;
    default:
      break;
  }
  if (docType === "RECEITA_SIMPLES" && format === "A4_2UP") {
    pages = 2;
  }
  if (pages === 2 && viaLabels.length === 0) {
    viaLabels = ["Via 1", "Via 2"];
  }

  const footerResolved = resolve(ov.footer_text) || resolve(theme.footer.custom_text);
  return {
    docType,
    label: titleHint,
    format,
    title: title || titleHint,
    seal,
    headerText: resolve(ov.header_text),
    introText: resolve(ov.intro_text),
    closingText: resolve(ov.closing_text),
    footerText: footerResolved,
    legalNotice,
    contractRubrics,
    blueLocked,
    theme,
    pages,
    viaLabels,
  };
}

export function docTypeLabelFromState(docTypes: ArtDocType[], docType: string): string {
  return docTypes.find((d) => d.doc_type === docType)?.label ?? docType;
}

/** Título de exemplo por tipo de documento (mesmos títulos do PDF de teste do backend). */
export const ART_DOC_TYPE_TITLE_HINTS: Record<string, string> = {
  RECEITA_SIMPLES: "Receituário odontológico",
  RECEITA_CONTROLE_ESPECIAL: "Receituário de controle especial",
  NOTIFICACAO_B: "Notificação de Receita B",
  RECEITA_MAGISTRAL: "Receituário magistral",
  ATESTADOS_DECLARACOES: "Atestado odontológico",
  ORCAMENTO_PLANO: "Orçamento e plano de tratamento",
  CONTRATO: "Contrato de prestação de serviços odontológicos",
  TCLE: "Termo de consentimento livre e esclarecido",
  ENCAMINHAMENTOS: "Encaminhamento",
  RECIBOS_ENTREGA: "Recibo",
  AUTORIZACAO_LGPD: "Autorização para uso de imagem e dados",
  FICHA_CLINICA: "Ficha clínica",
};

export function titleHintFor(docType: string): string {
  return ART_DOC_TYPE_TITLE_HINTS[docType] ?? "Documento";
}

/** Linhas de exemplo do corpo do documento exibidas na prévia (dados fictícios). */
export interface DemoSection {
  heading?: string;
  paragraphs: string[];
  bullets?: string[];
}

export function demoBody(docType: string): DemoSection[] {
  switch (docType) {
    case "RECEITA_SIMPLES":
      return [
        {
          heading: "Uso oral",
          paragraphs: [
            "1) Amoxicilina 500 mg — tomar 1 cápsula a cada 8 horas por 7 dias.",
            "2) Ibuprofeno 400 mg — tomar 1 comprimido a cada 8 horas, se dor, por 3 dias.",
          ],
        },
        {
          paragraphs: [
            "Orientações: ingerir após as refeições; concluir o tratamento mesmo com melhora dos sintomas.",
          ],
        },
      ];
    case "RECEITA_CONTROLE_ESPECIAL":
    case "NOTIFICACAO_B":
      return [
        {
          paragraphs: ["1) Clonazepam 2 mg — 1 caixa (30 comprimidos)."],
        },
        {
          paragraphs: ["Posologia: tomar 1 comprimido à noite, por 30 dias."],
        },
      ];
    case "RECEITA_MAGISTRAL":
      return [
        {
          heading: "Fórmula magistral — Farmácia",
          paragraphs: ["Veículo q.s.p. 100 mL — manipular conforme prescrição."],
        },
        {
          paragraphs: ["Uso interno — 1ª via Farmácia. 2ª via Paciente."],
        },
      ];
    case "ATESTADOS_DECLARACOES":
      return [
        {
          paragraphs: [
            "Atesto, para os devidos fins de comprovação junto ao empregador, que o(a) paciente Maria Clara de Almeida esteve sob meus cuidados odontológicos nesta data, necessitando de afastamento de suas atividades por 01 (um) dia.",
          ],
        },
        { paragraphs: ["Finalidade: comprovação de comparecimento/afastamento laboral."] },
      ];
    case "ORCAMENTO_PLANO":
      return [
        {
          heading: "Plano de tratamento — Plano principal",
          bullets: [
            "1. Restauração em resina composta — dente 16 — R$ 320,00",
            "2. Limpeza e profilaxia — R$ 150,00",
            "3. Radiografia periapical — dente 16 — R$ 80,00",
            "4. Clareamento em consultório (sessão) — R$ 450,00",
          ],
          paragraphs: ["Total do plano: R$ 1.000,00", "Validade da proposta: 30 dias."],
        },
      ];
    case "CONTRATO":
      return [
        {
          heading: "Cláusula 1ª — Do objeto",
          paragraphs: [
            "O presente contrato tem por objeto a prestação de serviços odontológicos ao(à) CONTRATANTE, conforme plano de tratamento anexo.",
          ],
        },
        {
          heading: "Cláusula 2ª — Do pagamento",
          paragraphs: [
            "Os honorários serão pagos conforme condições ajustadas entre as partes, mediante recibo.",
          ],
        },
        {
          paragraphs: [
            "CONTRATANTE: ______________________________",
            "CONTRATADA: Clínica Sorriso Odontologia — CNPJ/CPF 12.345.678/0001-90 · Responsável Técnico: Dra. Ana Beatriz Souza (CRO-SP 12345)",
          ],
        },
      ];
    case "TCLE":
      return [
        {
          paragraphs: [
            "1. Fui informado(a) sobre o diagnóstico e as alternativas de tratamento.",
            "2. Compreendi os benefícios esperados e os riscos inerentes ao procedimento.",
            "3. Tive oportunidade de esclarecer dúvidas com o profissional responsável.",
            "4. Estou ciente de que os resultados podem variar conforme a resposta individual.",
            "5. Autorizo a realização dos procedimentos anestésicos, cirúrgicos e restauradores indicados.",
            "6. Comprometo-me a seguir as orientações pós-operatórias e comparecer aos retornos.",
            "7. Fui informado(a) sobre a necessidade de exames complementares e sobre seus custos.",
            "8. Estou ciente de que dados clínicos serão tratados com sigilo, nos termos da LGPD.",
            "9. Declaro que li e compreendi este termo e que o assino de forma livre e esclarecida.",
          ],
        },
      ];
    case "ENCAMINHAMENTOS":
      return [
        {
          paragraphs: [
            "Encaminho o(a) paciente acima ao(à) colega especialista para avaliação e conduta.",
          ],
        },
        {
          heading: "Hipótese diagnóstica",
          paragraphs: ["K08.8 — Outras alterações especificadas dos dentes e estruturas de suporte."],
        },
        { paragraphs: ["Solicito: avaliação clínica e radiográfica, com retorno após conduta."] },
      ];
    case "RECIBOS_ENTREGA":
      return [
        {
          paragraphs: [
            "Recebi de Maria Clara de Almeida a importância de R$ 500,00 (quinhentos reais), referente a serviços odontológicos prestados nesta data.",
          ],
        },
        { paragraphs: ["Forma de pagamento: Pix. Para clareza, firmo o presente recibo."] },
      ];
    case "AUTORIZACAO_LGPD":
      return [
        {
          paragraphs: [
            "Eu, Maria Clara de Almeida, autorizo o uso da minha imagem, voz e dados pessoais para finalidades de documentação clínica, prontuário e comunicação, nos termos da Lei 13.709/2018 (LGPD).",
          ],
        },
        { paragraphs: ["Esta autorização pode ser revogada a qualquer momento mediante solicitação escrita."] },
      ];
    default:
      return [
        {
          heading: "Anamnese",
          paragraphs: [
            "Queixa principal: sensibilidade no dente 16 ao frio há 5 dias. Sem alergias conhecidas. Nega doenças sistêmicas.",
          ],
        },
        {
          heading: "Odontograma",
          paragraphs: [
            "Elementos 16 e 26 com restaurações satisfatórias; ausência de lesões de cárie ativas.",
          ],
        },
      ];
  }
}

/** Texto de rodapé legal mínimo por tipo, exibido na prévia abaixo do rodapé livre. */
export function previewLegalBase(docType: string): string {
  switch (docType) {
    case "RECEITA_SIMPLES":
      return "Documento emitido eletronicamente conforme Manual de Boas Práticas do CFO. Confira os dados do paciente e da prescrição.";
    case "RECEITA_CONTROLE_ESPECIAL":
      return "Receituário de controle especial — 1ª via - Retenção pela Farmácia · 2ª via Paciente.";
    case "RECEITA_MAGISTRAL":
      return "Receita magistral — 1ª via — Farmácia · 2ª via — Paciente.";
    case "ATESTADOS_DECLARACOES":
      return "Atestado odontológico com finalidade expressa; validade condicionada à identificação do profissional e do paciente.";
    case "CONTRATO":
      return CONTRATO_LOCK_NOTICE;
    case "TCLE":
      return "Termo de consentimento livre e esclarecido — 9 itens informativos numerados.";
    default:
      return "Identificação da clínica, responsável técnico e CRO conforme normas do CFO.";
  }
}
