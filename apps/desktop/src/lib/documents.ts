// Helpers de apresentação de documentos (Fase 5). As regras de emissão, alergia,
// permissões, placeholders e PDF vivem no backend Rust; aqui ficam apenas rótulos,
// validações locais de conveniência e a montagem de URLs do visualizador.

import type { AllergyAlert, DocumentCategory, PatientAlert } from "./types";

export const DOCUMENT_CATEGORIES: DocumentCategory[] = [
  "POST_OP",
  "CONSENT_GENERAL",
  "CONSENT_SPECIFIC",
  "PRESCRIPTION",
  "PRESCRIPTION_CONTROLLED",
  "CERTIFICATE",
  "DECLARATION",
  "EXAM_ORDER",
];

export const DOCUMENT_CATEGORY_LABELS: Record<string, string> = {
  POST_OP: "Pós-operatório",
  CONSENT_GENERAL: "Termo de consentimento geral",
  CONSENT_SPECIFIC: "Termo de consentimento específico",
  PRESCRIPTION: "Receituário simples",
  PRESCRIPTION_CONTROLLED: "Receituário de controle especial",
  CERTIFICATE: "Atestado",
  DECLARATION: "Declaração",
  EXAM_ORDER: "Pedido de exames",
  ANAMNESIS: "Anamnese",
  CONTRACT: "Contrato de prestação de serviços odontológicos",
  TCLE: "Termo de consentimento livre e esclarecido",
  COMPLEMENTARY_EXAMS: "Registro de exames complementares",
  IMAGING: "Registro de imagens, enceramentos e outros",
  REFERRAL: "Encaminhamento e parecer",
  DELIVERY_RECEIPT: "Recibo de entrega de documentos",
  IMAGE_AUTHORIZATION: "Autorização para uso de dados, imagens e voz",
  ODONTOGRAM_PDF: "Odontograma",
  PATIENT_RECORD_COPY: "Cópia integral do prontuário",
  CERTIFICATE_ATTENDANCE: "Declaração de comparecimento",
  CERTIFICATE_WORK: "Atestado odontológico",
};

export function documentCategoryLabel(category: string): string {
  return DOCUMENT_CATEGORY_LABELS[category] ?? category;
}

export function isPrescriptionCategory(category: string): boolean {
  return category === "PRESCRIPTION" || category === "PRESCRIPTION_CONTROLLED";
}

/** Rótulos dos placeholders automáticos (preenchidos pelo backend). */
export const AUTO_PLACEHOLDER_LABELS: Record<string, string> = {
  paciente: "Nome do paciente",
  cpf: "CPF do paciente",
  rg: "RG do paciente",
  nascimento: "Data de nascimento",
  idade: "Idade",
  endereco: "Endereço do paciente",
  telefone: "Telefone do paciente",
  whatsapp: "WhatsApp do paciente",
  email: "E-mail do paciente",
  clinica: "Nome da clínica",
  razao_social: "Razão social",
  cnpj_clinica: "CNPJ/CPF da clínica",
  endereco_clinica: "Endereço da clínica",
  telefone_clinica: "Telefone da clínica",
  email_clinica: "E-mail da clínica",
  site_clinica: "Site da clínica",
  cidade_clinica: "Cidade/UF da clínica",
  dentista: "Nome do dentista",
  cro: "CRO do dentista",
  especialidade: "Especialidade",
  data: "Data (DD/MM/AAAA)",
  data_extenso: "Data por extenso",
  hora: "Hora (HH:MM)",
};

export interface FreePlaceholderMeta {
  label: string;
  placeholder: string;
  multiline: boolean;
}

/** Campos livres exibidos no formulário de emissão. */
export const FREE_PLACEHOLDER_META: Record<string, FreePlaceholderMeta> = {
  procedimento: { label: "Procedimento", placeholder: "Ex.: exodontia do dente 38", multiline: false },
  dentes: { label: "Dentes envolvidos", placeholder: "Ex.: 16, 17 ou 38", multiline: false },
  orientacoes: {
    label: "Orientações",
    placeholder: "Ex.: manter compressa de gelo nas primeiras 24 horas...",
    multiline: true,
  },
  conteudo: { label: "Conteúdo", placeholder: "Texto principal do documento", multiline: true },
  medicamentos: {
    label: "Medicamentos / prescrição",
    placeholder: "Ex.:\n1) Paracetamol 750 mg — 1 comprimido a cada 8 horas por 3 dias.\n2) ...",
    multiline: true,
  },
  cid: { label: "CID", placeholder: "Ex.: K08.8", multiline: false },
  diagnostico: { label: "Hipótese diagnóstica", placeholder: "Ex.: periodontite crônica localizada", multiline: true },
  afastamento: { label: "Afastamento", placeholder: "Ex.: 2 dias", multiline: false },
  observacoes: { label: "Observações", placeholder: "Informações complementares", multiline: true },
};

export const FREE_PLACEHOLDERS: string[] = Object.keys(FREE_PLACEHOLDER_META);

export function freePlaceholderMeta(name: string): FreePlaceholderMeta {
  return FREE_PLACEHOLDER_META[name] ?? { label: name, placeholder: "", multiline: true };
}

export const AUTO_PLACEHOLDER_NAMES: string[] = Object.keys(AUTO_PLACEHOLDER_LABELS);

/** Rótulos dos modelos de WhatsApp. */
export const WHATSAPP_TEMPLATE_CATEGORY_LABELS: Record<string, string> = {
  CONFIRMACAO: "Confirmação de consulta",
  LEMBRETE: "Lembrete de consulta",
  REAGENDAMENTO: "Reagendamento",
  ORCAMENTO: "Orçamento",
  POS_OPERATORIO: "Pós-operatório",
  GERAL: "Geral",
};

export function whatsappCategoryLabel(category: string): string {
  return WHATSAPP_TEMPLATE_CATEGORY_LABELS[category] ?? category;
}

export const WHATSAPP_PLACEHOLDER_LABELS: Record<string, string> = {
  paciente: "Paciente",
  clinica: "Clínica",
  dentista: "Dentista",
  procedimento: "Procedimento",
  data: "Data",
  hora: "Hora",
  endereco: "Endereço da clínica",
  telefone: "Telefone da clínica",
  whatsapp: "WhatsApp da clínica",
  email: "E-mail da clínica",
  data_extenso: "Data por extenso",
  valor: "Valor",
};

export const WHATSAPP_PLACEHOLDER_NAMES: string[] = Object.keys(WHATSAPP_PLACEHOLDER_LABELS);

export function whatsappPlaceholderLabel(name: string): string {
  return WHATSAPP_PLACEHOLDER_LABELS[name] ?? name;
}

const SIGNED_MODE_LABELS: Record<string, string> = {
  NONE: "Sem assinatura",
  PAPER: "Assinatura em papel",
  SCREEN: "Assinado na tela",
};

export function documentSignedModeLabel(mode: string): string {
  return SIGNED_MODE_LABELS[mode] ?? mode;
}

export function documentSignedModeTone(mode: string): "neutral" | "success" | "accent" {
  if (mode === "SCREEN") return "success";
  if (mode === "PAPER") return "accent";
  return "neutral";
}

/** Extrai os placeholders `{{nome}}` na ordem de primeira aparição (para pré-visualização local). */
export function extractPlaceholders(body: string): string[] {
  const found: string[] = [];
  const seen = new Set<string>();
  const re = /\{\{([^{}]*)\}\}/g;
  let match: RegExpExecArray | null;
  while ((match = re.exec(body)) !== null) {
    const name = match[1].trim().toLowerCase();
    if (name && !seen.has(name)) {
      seen.add(name);
      found.push(name);
    }
  }
  return found;
}

export type PlaceholderCheck =
  | { ok: true; placeholders: string[]; free: string[] }
  | { ok: false; error: string };

/** Validação local de rascunho de modelo (o backend revalida e é a fonte de verdade). */
export function validateDocumentTemplateDraft(args: {
  title: string;
  body: string;
  allowed?: string[];
}): PlaceholderCheck {
  if (!args.title.trim()) return { ok: false, error: "Informe o título do modelo." };
  const body = args.body.trim();
  if (!body) return { ok: false, error: "Informe o conteúdo do modelo." };
  const stripped = body.replace(/\{\{[^{}]*\}\}/g, "");
  if (stripped.includes("{{") || stripped.includes("}}")) {
    return { ok: false, error: "Há um placeholder sem fechamento ou inválido (use {{nome}})." };
  }
  const placeholders = extractPlaceholders(body);
  const openCount = body.match(/\{\{/g)?.length ?? 0;
  if (placeholders.length < openCount) {
    return { ok: false, error: "Há um placeholder vazio no modelo (use {{nome}})." };
  }
  const allowedNames = args.allowed ?? [...AUTO_PLACEHOLDER_NAMES, ...FREE_PLACEHOLDERS];
  for (const name of placeholders) {
    if (!allowedNames.includes(name)) {
      return { ok: false, error: `Placeholder desconhecido no modelo: {{${name}}}.` };
    }
  }
  const free = placeholders.filter((p) => FREE_PLACEHOLDERS.includes(p));
  return { ok: true, placeholders, free };
}

export function validateWhatsappTemplateDraft(args: {
  title: string;
  body: string;
}): { ok: true; placeholders: string[] } | { ok: false; error: string } {
  if (!args.title.trim()) return { ok: false, error: "Informe o título do modelo." };
  const body = args.body.trim();
  if (!body) return { ok: false, error: "Informe a mensagem do modelo." };
  if (body.length > 1000) return { ok: false, error: "A mensagem deve ter no máximo 1000 caracteres." };
  const stripped = body.replace(/\{\{[^{}]*\}\}/g, "");
  if (stripped.includes("{{") || stripped.includes("}}")) {
    return { ok: false, error: "Placeholder inválido na mensagem (use {{nome}})." };
  }
  const placeholders = extractPlaceholders(body);
  if (placeholders.length < (body.match(/\{\{/g)?.length ?? 0)) {
    return { ok: false, error: "Há um placeholder vazio na mensagem (use {{nome}})." };
  }
  for (const name of placeholders) {
    if (!WHATSAPP_PLACEHOLDER_NAMES.includes(name)) {
      return { ok: false, error: `Placeholder desconhecido na mensagem: {{${name}}}.` };
    }
  }
  return { ok: true, placeholders };
}

/** Insere um placeholder no final do texto (ou no cursor quando informado). */
export function insertPlaceholder(text: string, name: string, cursor?: number | null): { text: string; cursor: number } {
  const token = `{{${name}}}`;
  const at = cursor === null || cursor === undefined || cursor < 0 || cursor > text.length ? text.length : cursor;
  return { text: `${text.slice(0, at)}${token}${text.slice(at)}`, cursor: at + token.length };
}

/** Alertas de alergia ativos (para o formulário de prescrição). */
export function activeAllergies(alerts: AllergyAlert[] | null | undefined): AllergyAlert[] {
  return (alerts ?? []).filter((a) => a.tipo.toUpperCase() === "ALERGIA");
}

export function patientActiveAllergies(alerts: PatientAlert[] | null | undefined): PatientAlert[] {
  return (alerts ?? []).filter((a) => a.ativo && String(a.tipo).toUpperCase() === "ALERGIA");
}

/** Resumo textual dos alertas de alergia ("Dipirona (CRITICO); ..."). */
export function allergySummary(alerts: { descricao: string; severidade: string }[]): string {
  return alerts.map((a) => `${a.descricao} (${a.severidade})`).join("; ");
}

export function canIssueWithTemplate(args: {
  signedMode: string;
  signature: string;
  requiresSignature: boolean;
  requiresAllergyAck: boolean;
  allergyAck: boolean;
}): string | null {
  if (args.requiresSignature && args.signedMode === "NONE") {
    return "Este documento exige assinatura: selecione “Papel” ou “Na tela”.";
  }
  if (args.signedMode === "SCREEN" && !args.signature.startsWith("data:image/png;base64,")) {
    return "Desenhe a assinatura na tela ou altere a forma de assinatura.";
  }
  if (args.requiresAllergyAck && !args.allergyAck) {
    return "Confirme a ciência do alerta de alergia para emitir esta prescrição.";
  }
  return null;
}

// ---------------------------------------------------------------------------
// Visualizador interno de PDF
// ---------------------------------------------------------------------------

export const PDF_MIN_ZOOM = 50;
export const PDF_MAX_ZOOM = 200;
export const PDF_ZOOM_STEP = 10;

export function clampZoom(zoom: number): number {
  if (!Number.isFinite(zoom)) return 100;
  return Math.max(PDF_MIN_ZOOM, Math.min(PDF_MAX_ZOOM, Math.round(zoom / PDF_ZOOM_STEP) * PDF_ZOOM_STEP));
}

export function clampPage(page: number, pageCount: number): number {
  const max = Math.max(1, Math.floor(pageCount) || 1);
  if (!Number.isFinite(page)) return 1;
  return Math.max(1, Math.min(max, Math.floor(page)));
}

/** Monta a data URL do PDF com os parâmetros de visualização do navegador (#page=N&zoom=Z). */
export function pdfViewerSrc(base64: string, page: number, zoom: number, pageCount: number): string {
  const p = clampPage(page, pageCount);
  const z = clampZoom(zoom);
  return `data:application/pdf;base64,${base64}#page=${p}&zoom=${z}`;
}
