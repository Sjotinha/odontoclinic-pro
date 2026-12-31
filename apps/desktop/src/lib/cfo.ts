// Rótulos e helpers de apresentação da Fase 8 (prontuário CFO).
// Nenhuma regra clínica ou de permissão vive aqui: o backend Rust é a fonte de verdade.

export const ODONTOGRAM_PHASES = ["INITIAL", "PLANNED", "EXECUTED"] as const;

const PHASE_LABELS: Record<string, string> = {
  INITIAL: "Inicial",
  PLANNED: "Planejado",
  EXECUTED: "Executado",
};

export function odontogramPhaseLabel(phase: string): string {
  return PHASE_LABELS[phase] ?? phase;
}

export function odontogramPhaseTone(phase: string): "neutral" | "primary" | "success" | "accent" {
  if (phase === "PLANNED") return "primary";
  if (phase === "EXECUTED") return "success";
  if (phase === "INITIAL") return "accent";
  return "neutral";
}

export const ODONTOGRAM_LAYERS = [
  "PRESENCE",
  "ROOT_ENDO",
  "IMPLANT",
  "CORONAL_FACE",
  "PROSTHESIS",
  "ORTHO_PERIO",
] as const;

const LAYER_LABELS: Record<string, string> = {
  PRESENCE: "Presença / ausência",
  ROOT_ENDO: "Raiz / endodontia",
  IMPLANT: "Implante",
  CORONAL_FACE: "Face coronária",
  PROSTHESIS: "Prótese / coroa",
  ORTHO_PERIO: "Ortodontia / periodontia",
};

export const LAYER_COLORS: Record<string, string> = {
  PRESENCE: "#64748b",
  ROOT_ENDO: "#7c3aed",
  IMPLANT: "#0d9488",
  CORONAL_FACE: "#2563eb",
  PROSTHESIS: "#b45309",
  ORTHO_PERIO: "#16a34a",
};

export function odontogramLayerLabel(layer: string): string {
  return LAYER_LABELS[layer] ?? layer;
}

export const ODONTOGRAM_IMPLANT_STATES = [
  "PLANNED",
  "SUBMERGED",
  "HEALING_ABUTMENT",
  "PROVISIONAL_CROWN",
  "FINAL_CROWN",
  "PROTOCOL",
] as const;

const IMPLANT_STATE_LABELS: Record<string, string> = {
  PLANNED: "Planejado",
  SUBMERGED: "Submerso",
  HEALING_ABUTMENT: "Cicatrizador / abutment de cicatrização",
  PROVISIONAL_CROWN: "Coroa provisória sobre implante",
  FINAL_CROWN: "Coroa final sobre implante",
  PROTOCOL: "Protocolo (múltiplos implantes)",
};

export function odontogramImplantStateLabel(state: string): string {
  return IMPLANT_STATE_LABELS[state] ?? state;
}

const ORIGIN_LABELS: Record<string, string> = {
  THIRD_PARTY: "Feito por terceiro",
  CLINIC: "Pela clínica",
};

export function odontogramOriginLabel(origin: string): string {
  return ORIGIN_LABELS[origin] ?? origin;
}

const TARGET_LABELS: Record<string, string> = {
  WHOLE: "Dente inteiro",
  V: "Vestibular",
  L: "Lingual",
  P: "Palatina",
  M: "Mesial",
  D: "Distal",
  O: "Oclusal",
  I: "Incisal",
  CERVICAL: "Cervical",
  ROOT_ALL: "Raiz (todas)",
  ROOT_MV: "Raiz mesiovestibular",
  ROOT_DV: "Raiz distovestibular",
  ROOT_P: "Raiz palatina",
  ROOT_M: "Raiz mesial",
  ROOT_D: "Raiz distal",
  ROOT_V: "Raiz vestibular",
  ROOT_L: "Raiz lingual",
};

export function odontogramTargetLabel(target: string): string {
  return TARGET_LABELS[target] ?? target;
}

export function odontogramEntryLabel(entry: { phase: string; tooth_code: string | null; condition: string; target_part: string }): string {
  return `${odontogramPhaseLabel(entry.phase)} · dente ${entry.tooth_code ?? "geral"} · ${odontogramTargetLabel(entry.target_part)}`;
}

// ---------------------------------------------------------------------------
// Assinatura, capacidade civil e retenção
// ---------------------------------------------------------------------------

const CAPACITY_LABELS: Record<string, string> = {
  UNDER_16: "Menor de 16 anos",
  BETWEEN_16_18: "Entre 16 e 18 anos incompletos",
  ADULT: "Maior de 18 anos",
  UNKNOWN: "Não determinada (data de nascimento não informada)",
};

export function capacityLabel(capacity: string): string {
  return CAPACITY_LABELS[capacity] ?? capacity;
}

const SIGNER_TYPE_LABELS: Record<string, string> = {
  PATIENT: "Paciente",
  RESPONSIBLE: "Responsável legal",
  PATIENT_RESPONSIBLE: "Paciente + Responsável legal",
  A_ROGO: "A rogo (impressão digital + testemunha)",
};

export function signerTypeLabel(signerType: string): string {
  return SIGNER_TYPE_LABELS[signerType] ?? signerType;
}

// ---------------------------------------------------------------------------
// Anexos CFO
// ---------------------------------------------------------------------------

export const CFO_ANNEX_TYPES = [
  "CONTRACT",
  "TCLE",
  "COMPLEMENTARY_EXAMS",
  "IMAGING",
  "CERTIFICATE",
  "PRESCRIPTION",
  "REFERRAL",
  "DELIVERY_RECEIPT",
  "IMAGE_AUTHORIZATION",
] as const;

const ANNEX_STATUS_LABELS: Record<string, string> = {
  DRAFT: "Rascunho",
  ISSUED: "Emitido",
  ACTIVE: "Ativo",
  REVOKED: "Revogado",
  CANCELLED: "Cancelado",
};

export function annexStatusLabel(status: string): string {
  return ANNEX_STATUS_LABELS[status] ?? status;
}

export function annexStatusTone(status: string): "neutral" | "success" | "warning" | "danger" | "primary" {
  if (status === "ISSUED") return "success";
  if (status === "ACTIVE") return "primary";
  if (status === "REVOKED" || status === "CANCELLED") return "danger";
  return "warning";
}

export const CERTIFICATE_KINDS: { code: string; label: string }[] = [
  { code: "ATESTADO", label: "Atestado odontológico" },
  { code: "ATESTADO_CID", label: "Atestado com CID (a pedido do interessado)" },
  { code: "ATESTADO_MENOR", label: "Atestado para paciente menor" },
  { code: "DECLARACAO_COMPARECIMENTO_PACIENTE", label: "Declaração de comparecimento — paciente" },
  { code: "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE", label: "Declaração de comparecimento — acompanhante" },
  { code: "DECLARACAO_ACOMPANHAMENTO", label: "Declaração de acompanhamento (filho)" },
  { code: "DECLARACAO_TRABALHO", label: "Declaração de comparecimento para fins trabalhistas" },
];

export function certificateKindLabel(kind: string): string {
  return CERTIFICATE_KINDS.find((k) => k.code === kind)?.label ?? kind;
}

export const SIGNED_MODE_OPTIONS: { id: string; label: string }[] = [
  { id: "PAPER", label: "Assinatura em papel" },
  { id: "SCREEN", label: "Assinatura na tela" },
];

export const SIGNER_TYPE_OPTIONS: { id: string; label: string }[] = [
  { id: "PATIENT", label: "Paciente" },
  { id: "RESPONSIBLE", label: "Responsável legal" },
  { id: "PATIENT_RESPONSIBLE", label: "Paciente + Responsável legal" },
  { id: "A_ROGO", label: "A rogo (impressão digital + testemunha)" },
];

// ---------------------------------------------------------------------------
// Anamnese CFO: 17 blocos e inventário odontológico
// ---------------------------------------------------------------------------

export const ANAMNESIS_CFO_BLOCKS: { key: string; label: string; placeholder: string }[] = [
  { key: "identificacao", label: "Identificação", placeholder: "Dados de identificação complementares" },
  { key: "queixa_principal", label: "Queixa principal", placeholder: "Motivo principal da consulta" },
  { key: "historia_doenca_atual", label: "História da doença atual", placeholder: "Início, evolução, características..." },
  { key: "historia_odontologica", label: "História odontológica", placeholder: "Tratamentos anteriores, hábitos de higiene..." },
  { key: "historia_medica", label: "História médica", placeholder: "Doenças, internações, transfusões..." },
  { key: "historia_cirurgica", label: "História cirúrgica", placeholder: "Cirurgias prévias e intercorrências" },
  { key: "historia_familiar", label: "História familiar", placeholder: "Doenças familiares relevantes" },
  { key: "habitos", label: "Hábitos", placeholder: "Tabagismo, etilismo, bruxismo, sono..." },
  { key: "condicoes_sistemicas", label: "Condições sistêmicas", placeholder: "Hipertensão, diabetes, cardiopatias..." },
  { key: "medicamentos", label: "Medicamentos em uso", placeholder: "Nome, dose, frequência" },
  { key: "alergias", label: "Alergias", placeholder: "Medicamentos, látex, alimentos..." },
  { key: "doencas_infectocontagiosas", label: "Doenças infectocontagiosas", placeholder: "Hepatites, HIV, tuberculose..." },
  { key: "gestacao", label: "Gestação", placeholder: "Gestante, tempo gestacional, lactação" },
  { key: "avaliacao_risco", label: "Avaliação de risco", placeholder: "Risco cirúrgico / anestésico, ASA..." },
  { key: "exames_previos", label: "Exames prévios", placeholder: "Exames complementares e resultados" },
  { key: "observacoes", label: "Observações", placeholder: "Informações complementares" },
  { key: "declaracao", label: "Declaração de veracidade", placeholder: "Texto da declaração" },
];

export const ANAMNESIS_INVENTORY_TEXT_FIELDS: { key: string; label: string; placeholder: string; rows?: number }[] = [
  { key: "estado_denticao", label: "Estado da dentição", placeholder: "Ex.: permanente completa, mista, ausências múltiplas..." },
  { key: "restauracoes", label: "Restaurações / reabilitações existentes", placeholder: "Ex.: restaurações em resina nos dentes 16 e 26; coroa em 36..." },
  { key: "protese", label: "Próteses", placeholder: "Ex.: PPR superior, prótese total inferior..." },
  { key: "aparelho", label: "Aparelho ortodôntico", placeholder: "Ex.: aparelho fixo superior e inferior, alinhadores..." },
  { key: "observacoes", label: "Observações do inventário", placeholder: "Outros achados do exame inicial da cavidade bucal", rows: 3 },
];

export const ANAMNESIS_DECLARATION_DEFAULT_TEXT =
  "Declaro que as informações prestadas são verdadeiras e autorizo o registro no meu prontuário odontológico, nos termos do Manual do Prontuário do Paciente do CFO.";

export const ANAMNESIS_CFO_MODES: { id: string; label: string }[] = [
  { id: "COMPLETE", label: "Anamnese completa (17 blocos)" },
  { id: "SUMMARY", label: "Anamnese resumida" },
];
