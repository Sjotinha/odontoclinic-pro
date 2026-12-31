// Formatadores de apresentação (PT-BR, America/Sao_Paulo). O backend continua sendo a fonte de verdade.

const brl = new Intl.NumberFormat("pt-BR", { style: "currency", currency: "BRL" });
const dateTimeFmt = new Intl.DateTimeFormat("pt-BR", {
  timeZone: "America/Sao_Paulo",
  day: "2-digit",
  month: "2-digit",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

/** Formata centavos como R$ usando Intl.NumberFormat('pt-BR'). */
export function formatBRL(cents: number): string {
  return brl.format(cents / 100);
}

/** Formata timestamp ISO UTC para DD/MM/AAAA HH:MM em America/Sao_Paulo. */
export function formatDateTimeBR(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "—";
  return dateTimeFmt.format(d);
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const formatted = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: value >= 100 ? 0 : 1 }).format(value);
  return `${formatted} ${units[idx]}`;
}

const ROLE_LABELS: Record<string, string> = {
  ADMINISTRADOR: "Administrador",
  DENTISTA: "Dentista",
  RECEPCAO: "Recepção",
  TECNICO: "Técnico/QA",
};

export function roleLabel(role: string | null | undefined): string {
  if (!role) return "—";
  return ROLE_LABELS[role] ?? role;
}

/** Iniciais para avatar (até 2 letras). */
export function initials(name: string): string {
  const parts = name
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

/** Nome amigável para ações de auditoria. */
const ACTION_LABELS: Record<string, string> = {
  SETUP: "Configuração inicial",
  LOGIN: "Login",
  LOGOUT: "Logout",
  LOGIN_FAIL: "Falha de login",
  LOCK: "Bloqueio",
  UNLOCK: "Desbloqueio",
  CHANGE_PASSWORD: "Troca de senha",
  RECOVER_ACCESS: "Recuperação de acesso",
  BACKUP: "Backup",
  RESTORE: "Restauração",
  SAFE_REMOVE: "Remoção segura",
  CREATE: "Criação",
  UPDATE: "Atualização",
  DELETE: "Exclusão",
  ARCHIVE: "Arquivamento",
  APPROVE: "Aprovação",
  CANCEL: "Cancelamento",
  PAYMENT: "Pagamento",
  REFUND: "Estorno",
  EXPORT_PDF: "Exportação PDF",
  PRINT: "Impressão",
};

export function auditActionLabel(action: string): string {
  return ACTION_LABELS[action] ?? action;
}

export type AuditTone = "neutral" | "primary" | "success" | "warning" | "danger" | "accent";

/** Cor semântica do selo de uma ação de auditoria. */
export function auditTone(action: string): AuditTone {
  switch (action) {
    case "LOGIN":
    case "SETUP":
    case "APPROVE":
    case "PAYMENT":
      return "success";
    case "LOGIN_FAIL":
    case "CANCEL":
    case "REFUND":
    case "DELETE":
      return "danger";
    case "CHANGE_PASSWORD":
    case "RECOVER_ACCESS":
    case "ARCHIVE":
      return "warning";
    case "BACKUP":
    case "RESTORE":
    case "EXPORT_PDF":
      return "primary";
    case "SAFE_REMOVE":
    case "UNLOCK":
      return "accent";
    default:
      return "neutral";
  }
}

/** Formata o código de recuperação em grupos de 4 para exibição. */
export function formatRecoveryCode(code: string): string {
  const clean = code.replace(/[^a-zA-Z0-9]/g, "").toUpperCase();
  return (clean.match(/.{1,4}/g) ?? []).join("-");
}

// ---------------------------------------------------------------------------
// Datas, documentos e contatos (Fase 2)
// ---------------------------------------------------------------------------

/** Remove tudo que não é dígito. */
export function digitsOnly(value: string): string {
  return value.replace(/\D+/g, "");
}

/** Formata data de nascimento armazenada como AAAA-MM-DD para DD/MM/AAAA (sem fuso). */
/** Valida CPF pelos dígitos verificadores (mesma regra do backend). */
export function isValidCpf(value: string): boolean {
  const d = digitsOnly(value);
  if (d.length !== 11 || /^(\d)\1{10}$/.test(d)) return false;
  const checkDigit = (len: number) => {
    let sum = 0;
    for (let i = 0; i < len; i++) sum += Number(d[i]) * (len + 1 - i);
    const rest = (sum * 10) % 11;
    return rest === 10 ? 0 : rest;
  };
  return checkDigit(9) === Number(d[9]) && checkDigit(10) === Number(d[10]);
}

export function formatDateBR(isoDate: string | null | undefined): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(isoDate ?? "");
  if (!m) return "—";
  return `${m[3]}/${m[2]}/${m[1]}`;
}

const spDateFmt = new Intl.DateTimeFormat("en-CA", {
  timeZone: "America/Sao_Paulo",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
});

/** Idade em anos completos na data de referência (America/Sao_Paulo). */
export function ageFromBirthDate(isoDate: string | null | undefined, reference: Date = new Date()): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(isoDate ?? "");
  if (!m) return null;
  const birthYear = Number(m[1]);
  const birthMonth = Number(m[2]);
  const birthDay = Number(m[3]);
  const parts = spDateFmt.formatToParts(reference);
  const pick = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? "0");
  const refYear = pick("year");
  const refMonth = pick("month");
  const refDay = pick("day");
  let age = refYear - birthYear;
  if (refMonth < birthMonth || (refMonth === birthMonth && refDay < birthDay)) age -= 1;
  return age >= 0 && age < 130 ? age : null;
}

export function formatCpf(cpf: string | null | undefined): string {
  const d = digitsOnly(cpf ?? "");
  if (d.length !== 11) return cpf ?? "—";
  return `${d.slice(0, 3)}.${d.slice(3, 6)}.${d.slice(6, 9)}-${d.slice(9, 11)}`;
}

export function formatCnpj(cnpj: string): string {
  const d = digitsOnly(cnpj);
  if (d.length !== 14) return cnpj;
  return `${d.slice(0, 2)}.${d.slice(2, 5)}.${d.slice(5, 8)}/${d.slice(8, 12)}-${d.slice(12, 14)}`;
}

/** Formata CNPJ (14 dígitos) ou CPF (11 dígitos); devolve o texto original se não reconhecer. */
export function formatCnpjOrCpf(value: string | null | undefined): string {
  const d = digitsOnly(value ?? "");
  if (d.length === 14) return formatCnpj(d);
  if (d.length === 11) return formatCpf(d);
  return value?.trim() ? value : "—";
}

export function formatCep(cep: string | null | undefined): string {
  const d = digitsOnly(cep ?? "");
  if (d.length !== 8) return cep ?? "—";
  return `${d.slice(0, 5)}-${d.slice(5, 8)}`;
}

export function formatPhone(phone: string | null | undefined): string {
  const d = digitsOnly(phone ?? "");
  if (d.length === 11) return `(${d.slice(0, 2)}) ${d.slice(2, 7)}-${d.slice(7, 11)}`;
  if (d.length === 10) return `(${d.slice(0, 2)}) ${d.slice(2, 6)}-${d.slice(6, 10)}`;
  return phone?.trim() ? phone : "—";
}

// Máscaras progressivas para digitação (o valor enviado ao backend é sempre só dígitos).
export function maskCpfInput(value: string): string {
  const d = digitsOnly(value).slice(0, 11);
  if (d.length <= 3) return d;
  if (d.length <= 6) return `${d.slice(0, 3)}.${d.slice(3)}`;
  if (d.length <= 9) return `${d.slice(0, 3)}.${d.slice(3, 6)}.${d.slice(6)}`;
  return `${d.slice(0, 3)}.${d.slice(3, 6)}.${d.slice(6, 9)}-${d.slice(9, 11)}`;
}

export function maskCnpjOrCpfInput(value: string): string {
  const d = digitsOnly(value).slice(0, 14);
  if (d.length <= 11) return maskCpfInput(d);
  return `${d.slice(0, 2)}.${d.slice(2, 5)}.${d.slice(5, 8)}/${d.slice(8, 12)}-${d.slice(12, 14)}`;
}

export function maskPhoneInput(value: string): string {
  const d = digitsOnly(value).slice(0, 11);
  if (d.length <= 2) return d;
  if (d.length <= 6) return `(${d.slice(0, 2)}) ${d.slice(2)}`;
  if (d.length <= 10) return `(${d.slice(0, 2)}) ${d.slice(2, 6)}-${d.slice(6)}`;
  return `(${d.slice(0, 2)}) ${d.slice(2, 7)}-${d.slice(7, 11)}`;
}

export function maskCepInput(value: string): string {
  const d = digitsOnly(value).slice(0, 8);
  if (d.length <= 5) return d;
  return `${d.slice(0, 5)}-${d.slice(5)}`;
}

// ---------------------------------------------------------------------------
// Valores monetários e percentuais digitados (sem ponto flutuante)
// ---------------------------------------------------------------------------

/** Converte texto em reais (ex.: "1.234,56" ou "1234.56") para centavos inteiros. Inválido → null. */
export function parseBRLToCents(input: string): number | null {
  let s = input
    .trim()
    .replace(/R\$/gi, "")
    .replace(/[\s\u00a0]/g, "");
  if (!s) return null;
  let negative = false;
  if (s.startsWith("-")) {
    negative = true;
    s = s.slice(1);
  }
  let intPart: string;
  let fracPart: string;
  if (s.includes(",")) {
    const parts = s.split(",");
    if (parts.length !== 2) return null;
    intPart = parts[0].replace(/\./g, "");
    fracPart = parts[1];
  } else if (/^\d+\.\d{1,2}$/.test(s)) {
    const [a, b] = s.split(".");
    intPart = a;
    fracPart = b;
  } else {
    intPart = s.replace(/\./g, "");
    fracPart = "";
  }
  if (!/^\d*$/.test(intPart) || !/^\d*$/.test(fracPart)) return null;
  if (intPart.length > 10 || fracPart.length > 2) return null;
  if (!intPart && !fracPart) return null;
  const reais = intPart ? Number.parseInt(intPart, 10) : 0;
  const centavos = Number.parseInt(`${fracPart}00`.slice(0, 2), 10);
  const total = reais * 100 + centavos;
  return negative ? -total : total;
}

/** Formata centavos para edição em campo de texto: 123456 → "1234,56". */
export function formatCentsForInput(cents: number | null | undefined): string {
  if (cents === null || cents === undefined || !Number.isFinite(cents)) return "";
  const sign = cents < 0 ? "-" : "";
  const abs = Math.abs(Math.trunc(cents));
  return `${sign}${Math.trunc(abs / 100)},${String(abs % 100).padStart(2, "0")}`;
}

/** Converte percentual digitado (ex.: "30", "33,5") em pontos-base (3000, 3350). Inválido → null. */
export function parsePercentToBps(input: string): number | null {
  let s = input
    .trim()
    .replace(/%/g, "")
    .replace(/[\s\u00a0]/g, "");
  if (!s) return null;
  if (s.includes(",")) {
    if (s.includes(".")) return null;
    const parts = s.split(",");
    if (parts.length !== 2) return null;
    s = `${parts[0] || "0"}.${parts[1]}`;
  }
  if (!/^\d{1,3}(\.\d{1,2})?$/.test(s)) return null;
  const [intPart, fracPart = ""] = s.split(".");
  const whole = Number.parseInt(intPart, 10);
  const frac = Number.parseInt(`${fracPart}00`.slice(0, 2), 10);
  const bps = whole * 100 + frac;
  return bps <= 10000 ? bps : null;
}

/** Formata pontos-base como percentual editável: 3000 → "30", 3350 → "33,5", 3325 → "33,25". */
export function formatBpsToInput(bps: number | null | undefined): string {
  if (bps === null || bps === undefined || !Number.isFinite(bps)) return "";
  const whole = Math.trunc(bps / 100);
  const frac = Math.abs(Math.trunc(bps % 100));
  if (frac === 0) return String(whole);
  if (frac % 10 === 0) return `${whole},${frac / 10}`;
  return `${whole},${String(frac).padStart(2, "0")}`;
}

/** 3000 bps → "30%" (exibição). */
export function formatBpsPercent(bps: number | null | undefined): string {
  if (bps === null || bps === undefined) return "—";
  return `${formatBpsToInput(bps)}%`;
}

// ---------------------------------------------------------------------------
// Rótulos de domínio (Fase 2)
// ---------------------------------------------------------------------------

const ALERT_TYPE_LABELS: Record<string, string> = {
  ALERGIA: "Alergia",
  CONDICAO: "Condição de saúde",
  MEDICAMENTO: "Medicamento",
  OUTRO: "Outro",
};

export function alertTypeLabel(tipo: string): string {
  return ALERT_TYPE_LABELS[tipo] ?? tipo;
}

const ALERT_SEVERITY_LABELS: Record<string, string> = {
  CRITICO: "Crítico",
  ATENCAO: "Atenção",
  INFO: "Informativo",
};

export function alertSeverityLabel(sev: string): string {
  return ALERT_SEVERITY_LABELS[sev] ?? sev;
}

export function commissionBasisLabel(basis: string): string {
  return basis === "COMPETENCE" ? "Por competência" : "Regime de caixa";
}

export function priceTableTypeLabel(type: string): string {
  return type === "CONVENIO" ? "Convênio" : "Particular";
}

export const BRAZILIAN_UFS = [
  "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG",
  "PA", "PB", "PR", "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
] as const;

export const WEEKDAY_LABELS = ["Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado"] as const;
export const WEEKDAY_SHORT = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"] as const;
