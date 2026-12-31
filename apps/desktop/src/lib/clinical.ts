// Helpers de apresentação do prontuário (Fase 4).
// Nenhum cálculo financeiro é feito aqui: valores, descontos e totais vêm do backend.

import { parseBRLToCents, parsePercentToBps } from "./format";
import type { AnamnesisAnswers } from "./types";

export const ANAMNESIS_BOOL_QUESTIONS: { key: keyof AnamnesisAnswers; label: string; group: "geral" | "condicao" }[] = [
  { key: "alergias", label: "Alergias", group: "geral" },
  { key: "medicamentos_em_uso", label: "Medicamentos em uso", group: "geral" },
  { key: "doencas_sistemicas", label: "Doenças sistêmicas", group: "geral" },
  { key: "cirurgias_previas", label: "Cirurgias prévias", group: "geral" },
  { key: "cardiopatia", label: "Cardiopatia", group: "condicao" },
  { key: "hipertensao", label: "Hipertensão arterial", group: "condicao" },
  { key: "diabetes", label: "Diabetes", group: "condicao" },
  { key: "gestante", label: "Gestante", group: "condicao" },
  { key: "tabagismo", label: "Tabagismo", group: "condicao" },
  { key: "etilismo", label: "Etilismo", group: "condicao" },
  { key: "anticoagulante", label: "Uso de anticoagulantes", group: "condicao" },
  { key: "asma", label: "Asma", group: "condicao" },
  { key: "epilepsia", label: "Epilepsia", group: "condicao" },
  { key: "hepatite", label: "Hepatite", group: "condicao" },
  { key: "hiv", label: "HIV", group: "condicao" },
];

/** Pares (pergunta booleana, descrição obrigatória quando verdadeira). */
export const ANAMNESIS_DESCRIPTION_PAIRS: { bool: keyof AnamnesisAnswers; text: keyof AnamnesisAnswers; label: string; placeholder: string }[] = [
  {
    bool: "alergias",
    text: "alergias_descricao",
    label: "Descrição das alergias",
    placeholder: "Ex.: dipirona, penicilina, látex...",
  },
  {
    bool: "medicamentos_em_uso",
    text: "medicamentos_descricao",
    label: "Quais medicamentos",
    placeholder: "Nome, dose e frequência",
  },
  {
    bool: "doencas_sistemicas",
    text: "doencas_descricao",
    label: "Quais doenças sistêmicas",
    placeholder: "Ex.: hipertensão, diabetes tipo 2...",
  },
  {
    bool: "cirurgias_previas",
    text: "cirurgias_descricao",
    label: "Quais cirurgias",
    placeholder: "Procedimento e ano aproximado",
  },
];

export function emptyAnamnesisAnswers(): AnamnesisAnswers {
  const answers: AnamnesisAnswers = {
    alergias: false,
    alergias_descricao: "",
    medicamentos_em_uso: false,
    medicamentos_descricao: "",
    doencas_sistemicas: false,
    doencas_descricao: "",
    cirurgias_previas: false,
    cirurgias_descricao: "",
    outras_informacoes: "",
    cardiopatia: false,
    hipertensao: false,
    diabetes: false,
    gestante: false,
    tabagismo: false,
    etilismo: false,
    anticoagulante: false,
    asma: false,
    epilepsia: false,
    hepatite: false,
    hiv: false,
  };
  return answers;
}

/** Normaliza respostas vindas do backend preenchendo chaves ausentes (registros antigos). */
export function normalizeAnamnesisAnswers(raw: Record<string, boolean | string> | null | undefined): AnamnesisAnswers {
  const base = emptyAnamnesisAnswers();
  if (!raw) return base;
  for (const q of ANAMNESIS_BOOL_QUESTIONS) {
    base[q.key] = raw[q.key] === true;
  }
  for (const pair of ANAMNESIS_DESCRIPTION_PAIRS) {
    const v = raw[pair.text];
    base[pair.text] = typeof v === "string" ? v : "";
  }
  base.outras_informacoes = typeof raw.outras_informacoes === "string" ? raw.outras_informacoes : "";
  return base;
}

/** Interpreta a pressão arterial (`sistólica/diastólica`, com `mmHg` opcional). */
export function parseBloodPressure(raw: string): { systolic: number; diastolic: number } | null {
  const m = /^(\d{2,3})\s*\/\s*(\d{2,3})(?:\s*mmhg)?$/i.exec(raw.trim());
  if (!m) return null;
  return { systolic: Number(m[1]), diastolic: Number(m[2]) };
}

/** Valida a pressão arterial (`sistólica/diastólica`, com `mmHg` opcional). Vazio é aceito. */
export function bloodPressureError(raw: string): string | null {
  const text = raw.trim();
  if (!text) return null;
  const bp = parseBloodPressure(text);
  if (!bp) {
    return "Pressão arterial inválida. Use o formato sistólica/diastólica, por exemplo: 120/80 mmHg.";
  }
  if (bp.systolic < 60 || bp.systolic > 260 || bp.diastolic < 30 || bp.diastolic > 160 || bp.systolic <= bp.diastolic) {
    return "Pressão arterial fora da faixa plausível (sistólica 60-260, diastólica 30-160, sistólica maior que diastólica).";
  }
  return null;
}

/**
 * Alerta clínico/visual da pressão arterial: erro de formato/faixa ou valor
 * elevado/baixo que exige avaliação antes do procedimento. Vazio retorna null.
 */
export function bloodPressureAlert(raw: string): string | null {
  if (!raw.trim()) return null;
  const bp = parseBloodPressure(raw);
  if (!bp) {
    return "Formato inválido. Use sistólica/diastólica, por exemplo: 120/80 mmHg.";
  }
  if (bp.systolic < 60 || bp.systolic > 260 || bp.diastolic < 30 || bp.diastolic > 160 || bp.systolic <= bp.diastolic) {
    return "Valores fora da faixa fisiológica plausível (sistólica 60-260, diastólica 30-160, sistólica maior que diastólica).";
  }
  if (bp.systolic >= 140 || bp.diastolic >= 90) {
    return `Pressão arterial elevada (${bp.systolic}/${bp.diastolic} mmHg) — avaliar risco antes do procedimento.`;
  }
  if (bp.systolic < 90 || bp.diastolic < 60) {
    return `Pressão arterial baixa (${bp.systolic}/${bp.diastolic} mmHg) — avaliar risco antes do procedimento.`;
  }
  return null;
}

/** Erro de formato/faixa da frequência cardíaca (inteiro de 20 a 260 bpm). Vazio é aceito. */
export function heartRateError(raw: string): string | null {
  if (!raw.trim()) return null;
  const n = Number(raw.trim());
  if (!Number.isFinite(n) || !Number.isInteger(n) || n < 20 || n > 260) {
    return "Frequência cardíaca deve ser um inteiro entre 20 e 260 bpm.";
  }
  return null;
}

/** Alerta clínico da frequência cardíaca (bradicardia/taquicardia). Vazio ou inválido retorna null. */
export function heartRateAlert(raw: string): string | null {
  if (!raw.trim() || heartRateError(raw)) return null;
  const n = Number(raw.trim());
  if (n < 60) return `Bradicardia (${n} bpm) — confirmar e registrar conduta.`;
  if (n > 100) return `Taquicardia (${n} bpm) — confirmar e registrar conduta.`;
  return null;
}

/** Valida coerência local antes de enviar (o backend revalida e é a fonte de verdade). */
export function anamnesisFormError(
  answers: AnamnesisAnswers,
  chiefComplaint: string,
  signedMode: string,
  signature: string,
  bloodPressure = "",
  heartRate = "",
): string | null {
  if (!chiefComplaint.trim()) return "Informe a queixa principal.";
  const bpError = bloodPressureError(bloodPressure);
  if (bpError) return bpError;
  const fcError = heartRateError(heartRate);
  if (fcError) return fcError;
  for (const pair of ANAMNESIS_DESCRIPTION_PAIRS) {
    if (answers[pair.bool] === true && !String(answers[pair.text] ?? "").trim()) {
      return `${pair.label}: preencha a descrição ou desmarque a opção.`;
    }
  }
  if (signedMode === "SCREEN" && !signature.startsWith("data:image/png;base64,")) {
    return "Desenhe a assinatura na tela ou altere a forma de assinatura.";
  }
  return null;
}

// ---------------------------------------------------------------------------
// Anamnese / evolução
// ---------------------------------------------------------------------------

const SIGNED_MODE_LABELS: Record<string, string> = {
  NONE: "Rascunho (sem assinatura)",
  PAPER: "Assinado em papel",
  SCREEN: "Assinado na tela",
};

export function signedModeLabel(mode: string): string {
  return SIGNED_MODE_LABELS[mode] ?? mode;
}

export function signedModeTone(mode: string): "neutral" | "success" | "accent" {
  if (mode === "SCREEN") return "success";
  if (mode === "PAPER") return "accent";
  return "neutral";
}

// ---------------------------------------------------------------------------
// Odontograma (FDI)
// ---------------------------------------------------------------------------

const VALID_PERMANENT = new Set<string>(["18","17","16","15","14","13","12","11","21","22","23","24","25","26","27","28","48","47","46","45","44","43","42","41","31","32","33","34","35","36","37","38"]);
const VALID_DECIDUOUS = new Set<string>(["55","54","53","52","51","61","62","63","64","65","85","84","83","82","81","71","72","73","74","75"]);

/** Lista FDI em ordem de exibição (da direita do paciente para a esquerda, por arco). */
export const UPPER_PERMANENT = ["18","17","16","15","14","13","12","11","21","22","23","24","25","26","27","28"];
export const LOWER_PERMANENT = ["48","47","46","45","44","43","42","41","31","32","33","34","35","36","37","38"];
export const UPPER_DECIDUOUS = ["55","54","53","52","51","61","62","63","64","65"];
export const LOWER_DECIDUOUS = ["85","84","83","82","81","71","72","73","74","75"];

export function isValidToothCode(code: string): boolean {
  return VALID_PERMANENT.has(code) || VALID_DECIDUOUS.has(code);
}

export function isDeciduousTooth(code: string): boolean {
  return VALID_DECIDUOUS.has(code);
}

/** Lado do paciente: `RIGHT` para quadrantes 1/4/5/8 e `LEFT` para 2/3/6/7. */
export function toothSide(code: string): "RIGHT" | "LEFT" | null {
  if (!isValidToothCode(code)) return null;
  const q = Number(code[0]);
  return q === 1 || q === 4 || q === 5 || q === 8 ? "RIGHT" : "LEFT";
}

/** `UPPER` ou `LOWER` conforme o arco. */
export function toothArch(code: string): "UPPER" | "LOWER" | null {
  if (!isValidToothCode(code)) return null;
  const q = Number(code[0]);
  return q === 1 || q === 2 || q === 5 || q === 6 ? "UPPER" : "LOWER";
}

export type OdontogramTone = "neutral" | "primary" | "success" | "warning" | "danger" | "accent";

export interface OdontogramConditionMeta {
  code: string;
  label: string;
  color: string;
  tone: OdontogramTone;
}

export const ODONTOGRAM_CONDITIONS: OdontogramConditionMeta[] = [
  { code: "SADIO", label: "Hígido", color: "#10b981", tone: "success" },
  { code: "CARIE", label: "Cárie", color: "#dc2626", tone: "danger" },
  { code: "CARIE_CERVICAL", label: "Cárie cervical", color: "#dc2626", tone: "danger" },
  { code: "CARIE_RECIDIVANTE", label: "Cárie recidivante", color: "#dc2626", tone: "danger" },
  { code: "RESTAURACAO", label: "Restauração", color: "#2563eb", tone: "primary" },
  { code: "RESTAURACAO_DEFICIENTE", label: "Restauração deficiente", color: "#ea580c", tone: "warning" },
  { code: "RESTAURACAO_PLANEJADA", label: "Restauração planejada", color: "#2563eb", tone: "primary" },
  { code: "RESTAURACAO_PROVISORIA", label: "Restauração provisória", color: "#60a5fa", tone: "primary" },
  { code: "SELANTE", label: "Selante", color: "#06b6d4", tone: "accent" },
  { code: "DESGASTE", label: "Desgaste", color: "#ea580c", tone: "warning" },
  { code: "FRATURA", label: "Fratura", color: "#be123c", tone: "danger" },
  { code: "FACETA", label: "Faceta", color: "#d97706", tone: "warning" },
  { code: "ENDODONTIA", label: "Tratamento endodôntico", color: "#7c3aed", tone: "accent" },
  { code: "ENDODONTIA_INDICADA", label: "Endodontia indicada", color: "#9333ea", tone: "accent" },
  { code: "RETRATAMENTO_ENDODONTICO", label: "Retratamento endodôntico", color: "#7c3aed", tone: "accent" },
  { code: "NECROSE_PULPAR", label: "Necrose pulpar", color: "#6d28d9", tone: "accent" },
  { code: "PULPOTOMIA", label: "Pulpotomia", color: "#8b5cf6", tone: "accent" },
  { code: "PINO", label: "Pino intrarradicular", color: "#7c3aed", tone: "accent" },
  { code: "LESAO_PERIAPICAL", label: "Lesão periapical", color: "#9333ea", tone: "accent" },
  { code: "FISTULA", label: "Fístula", color: "#a855f7", tone: "accent" },
  { code: "FRATURA_RADICULAR", label: "Fratura radicular", color: "#be123c", tone: "danger" },
  { code: "APICECTOMIA", label: "Apicectomia", color: "#7c3aed", tone: "accent" },
  { code: "IMPLANTE", label: "Implante", color: "#0d9488", tone: "accent" },
  { code: "COROA", label: "Coroa", color: "#d97706", tone: "warning" },
  { code: "COROA_PROVISORIA", label: "Coroa provisória", color: "#f59e0b", tone: "warning" },
  { code: "PONTE_PILAR", label: "Pilar de ponte", color: "#b45309", tone: "warning" },
  { code: "PONTICO", label: "Pôntico", color: "#b45309", tone: "warning" },
  { code: "CONECTOR", label: "Conector", color: "#d97706", tone: "warning" },
  { code: "PPR", label: "Prótese parcial removível", color: "#b45309", tone: "warning" },
  { code: "PT", label: "Prótese total", color: "#b45309", tone: "warning" },
  { code: "ORTODONTIA", label: "Aparelho ortodôntico", color: "#16a34a", tone: "success" },
  { code: "CONTENCAO", label: "Contenção", color: "#16a34a", tone: "success" },
  { code: "GIROVERSIA", label: "Giroversão", color: "#16a34a", tone: "success" },
  { code: "INCLINACAO_MESIAL", label: "Inclinação mesial", color: "#16a34a", tone: "success" },
  { code: "INCLINACAO_DISTAL", label: "Inclinação distal", color: "#16a34a", tone: "success" },
  { code: "EXTRUSAO", label: "Extrusão", color: "#16a34a", tone: "success" },
  { code: "INTRUSAO", label: "Intrusão", color: "#16a34a", tone: "success" },
  { code: "DIASTEMA", label: "Diastema", color: "#16a34a", tone: "success" },
  { code: "APINHAMENTO", label: "Apinhamento", color: "#16a34a", tone: "success" },
  { code: "MOBILIDADE", label: "Mobilidade", color: "#16a34a", tone: "success" },
  { code: "RECESSAO_GENGIVAL", label: "Recessão gengival", color: "#16a34a", tone: "success" },
  { code: "LESAO_FURCA", label: "Lesão de furca", color: "#16a34a", tone: "success" },
  { code: "SANGRAMENTO_PERIODONTAL", label: "Sangramento periodontal", color: "#16a34a", tone: "success" },
  { code: "INCLUSO", label: "Incluso", color: "#64748b", tone: "neutral" },
  { code: "SEMI_INCLUSO", label: "Semi-incluso", color: "#64748b", tone: "neutral" },
  { code: "RAIZ_RESIDUAL", label: "Raiz residual", color: "#991b1b", tone: "danger" },
  { code: "EXODONTIA_INDICADA", label: "Exodontia indicada", color: "#f97316", tone: "warning" },
  { code: "EXODONTIA", label: "Exodontia realizada", color: "#475569", tone: "neutral" },
  { code: "AUSENTE", label: "Ausente", color: "#64748b", tone: "neutral" },
  { code: "OUTRO", label: "Outra alteração", color: "#a855f7", tone: "accent" },
];

/** Camada padrao sugerida pela condicao (o backend e a fonte de verdade). */
export function defaultLayerForCondition(condition: string): string {
  if (condition === "IMPLANTE") return "IMPLANT";
  if (
    ["ENDODONTIA", "ENDODONTIA_INDICADA", "RETRATAMENTO_ENDODONTICO", "NECROSE_PULPAR", "PULPOTOMIA", "PINO", "LESAO_PERIAPICAL", "FISTULA", "FRATURA_RADICULAR", "APICECTOMIA"].includes(
      condition,
    )
  ) {
    return "ROOT_ENDO";
  }
  if (["COROA", "COROA_PROVISORIA", "PONTE_PILAR", "PONTICO", "CONECTOR", "PPR", "PT"].includes(condition)) {
    return "PROSTHESIS";
  }
  if (
    ["ORTODONTIA", "CONTENCAO", "GIROVERSIA", "INCLINACAO_MESIAL", "INCLINACAO_DISTAL", "EXTRUSAO", "INTRUSAO", "DIASTEMA", "APINHAMENTO", "MOBILIDADE", "RECESSAO_GENGIVAL", "LESAO_FURCA", "SANGRAMENTO_PERIODONTAL"].includes(
      condition,
    )
  ) {
    return "ORTHO_PERIO";
  }
  if (
    ["CARIE", "CARIE_CERVICAL", "CARIE_RECIDIVANTE", "RESTAURACAO", "RESTAURACAO_DEFICIENTE", "RESTAURACAO_PLANEJADA", "RESTAURACAO_PROVISORIA", "SELANTE", "DESGASTE", "FRATURA", "FACETA"].includes(
      condition,
    )
  ) {
    return "CORONAL_FACE";
  }
  return "PRESENCE";
}

export function odontogramCondition(code: string): OdontogramConditionMeta {
  return ODONTOGRAM_CONDITIONS.find((c) => c.code === code) ?? { code, label: code, color: "#94a3b8", tone: "neutral" };
}

export function odontogramConditionLabel(code: string): string {
  return odontogramCondition(code).label;
}

export function odontogramConditionTone(code: string): OdontogramTone {
  return odontogramCondition(code).tone;
}

export const ODONTOGRAM_SURFACES: { code: string; label: string; short: string }[] = [
  { code: "V", label: "Vestibular", short: "V" },
  { code: "P", label: "Palatina", short: "P" },
  { code: "L", label: "Lingual", short: "L" },
  { code: "M", label: "Mesial", short: "M" },
  { code: "D", label: "Distal", short: "D" },
  { code: "O", label: "Oclusal", short: "O" },
  { code: "I", label: "Incisal", short: "I" },
];

export function surfaceLabel(code: string | null | undefined): string {
  if (!code) return "Dente inteiro";
  return ODONTOGRAM_SURFACES.find((s) => s.code === code)?.label ?? code;
}

export function dentitionLabel(dentition: string): string {
  return dentition === "DECIDUOUS" ? "Decídua" : "Permanente";
}

// ---------------------------------------------------------------------------
// Orçamentos
// ---------------------------------------------------------------------------

const BUDGET_STATUS_LABELS: Record<string, string> = {
  RASCUNHO: "Rascunho",
  ENVIADO: "Enviado",
  APROVADO_TOTAL: "Aprovado (total)",
  APROVADO_PARCIAL: "Aprovado (parcial)",
  RECUSADO: "Recusado",
  EXPIRADO: "Expirado",
};

export function budgetStatusLabel(status: string): string {
  return BUDGET_STATUS_LABELS[status] ?? status;
}

export function budgetStatusTone(status: string): OdontogramTone {
  switch (status) {
    case "APROVADO_TOTAL":
      return "success";
    case "APROVADO_PARCIAL":
      return "accent";
    case "ENVIADO":
      return "primary";
    case "RECUSADO":
      return "danger";
    case "EXPIRADO":
      return "warning";
    default:
      return "neutral";
  }
}

const DECISION_LABELS: Record<string, string> = {
  INCLUDED: "Incluído",
  APPROVED: "Aprovado",
  DEFERRED: "Adiado",
  REJECTED: "Recusado",
};

export function budgetDecisionLabel(decision: string): string {
  return DECISION_LABELS[decision] ?? decision;
}

export function budgetDecisionTone(decision: string): OdontogramTone {
  if (decision === "APPROVED") return "success";
  if (decision === "DEFERRED") return "warning";
  if (decision === "REJECTED") return "danger";
  return "neutral";
}

export const BUDGET_DECISION_OPTIONS: { id: "APPROVED" | "DEFERRED" | "REJECTED"; label: string }[] = [
  { id: "APPROVED", label: "Aprovado" },
  { id: "DEFERRED", label: "Adiado" },
  { id: "REJECTED", label: "Recusado" },
];

const EXECUTION_LABELS: Record<string, string> = {
  PENDING: "Pendente",
  IN_PROGRESS: "Em andamento",
  COMPLETED: "Concluído",
  CANCELLED: "Cancelado",
};

export function executionStatusLabel(status: string): string {
  return EXECUTION_LABELS[status] ?? status;
}

export function executionStatusTone(status: string): OdontogramTone {
  if (status === "COMPLETED") return "success";
  if (status === "IN_PROGRESS") return "primary";
  if (status === "CANCELLED") return "danger";
  return "neutral";
}

export const EXECUTION_STATUS_OPTIONS: { id: "PENDING" | "IN_PROGRESS" | "COMPLETED" | "CANCELLED"; label: string }[] = [
  { id: "PENDING", label: "Pendente" },
  { id: "IN_PROGRESS", label: "Em andamento" },
  { id: "COMPLETED", label: "Concluído" },
  { id: "CANCELLED", label: "Cancelado" },
];

export function budgetEventActionLabel(action: string): string {
  const labels: Record<string, string> = {
    CREATED: "Criado",
    UPDATED: "Atualizado",
    STATUS_CHANGED: "Status alterado",
    APPROVED: "Aprovado",
    PLAN_ADDED: "Plano adicionado",
    PLAN_UPDATED: "Plano atualizado",
    PLAN_REMOVED: "Plano removido",
    PLAN_SELECTED: "Plano selecionado",
    ITEM_ADDED: "Item adicionado",
    ITEM_UPDATED: "Item atualizado",
    ITEM_REMOVED: "Item removido",
    ITEM_STATUS: "Execução do item",
    ODONTOGRAM_LINKED: "Vinculado ao odontograma",
  };
  return labels[action] ?? action;
}

export type DiscountType = "NONE" | "FIXED" | "PERCENT";

/**
 * Converte o formulário de desconto (tipo + texto) para o valor inteiro enviado ao backend
 * (centavos para FIXED, pontos-base para PERCENT). Zero/vazio vira "sem desconto".
 * Nenhum cálculo de desconto é feito aqui — apenas leitura do campo digitado.
 */
export function parseDiscountInput(
  kind: DiscountType,
  text: string,
): { ok: true; type: string | null; value: number } | { ok: false; error: string } {
  const trimmed = text.trim();
  if (kind === "NONE" || trimmed === "") return { ok: true, type: null, value: 0 };
  if (kind === "FIXED") {
    const cents = parseBRLToCents(trimmed);
    if (cents === null || cents < 0) return { ok: false, error: "Informe o desconto em reais (ex.: 150,00)." };
    return cents === 0 ? { ok: true, type: null, value: 0 } : { ok: true, type: "FIXED", value: cents };
  }
  const bps = parsePercentToBps(trimmed);
  if (bps === null || bps < 0) return { ok: false, error: "Informe o percentual entre 0 e 100 (ex.: 10 ou 7,5)." };
  return bps === 0 ? { ok: true, type: null, value: 0 } : { ok: true, type: "PERCENT", value: bps };
}

export function discountTypeLabel(type: string | null | undefined): string {
  if (!type) return "Sem desconto";
  return type === "PERCENT" ? "Percentual" : "Valor fixo";
}

/** Descreve o valor de desconto para exibição textual (sem calcular). */
export function formatDiscountSummary(
  type: string | null | undefined,
  value: number,
  formatBpsPercent: (bps: number) => string,
  formatBRL: (cents: number) => string,
): string {
  if (!type || value <= 0) return "Sem desconto";
  return type === "PERCENT" ? `${formatBpsPercent(value)}` : formatBRL(value);
}
