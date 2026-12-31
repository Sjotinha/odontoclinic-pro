// Utilitários puros da Agenda (Fase 3): datas civis em America/Sao_Paulo, snap da grade,
// distribuição em faixas (lanes) de horários sobrepostos e metadados de status.
// Nenhuma regra de conflito/permissão vive aqui: o backend Rust é a fonte de verdade.

import { WEEKDAY_LABELS } from "./format";
import type { Appointment, AppointmentStatus, ClinicAgenda, ScheduleBlock } from "./types";

export type AgendaView = "day" | "week" | "month" | "team";

export const DAY_MINUTES = 1440;
export const SNAP_MINUTES = 5;
/** Altura em pixels de uma hora na grade vertical (dia/semana/equipe). */
export const HOUR_HEIGHT = 72;
export const PX_PER_MIN = HOUR_HEIGHT / 60;

const MONTHS_PT = [
  "janeiro",
  "fevereiro",
  "março",
  "abril",
  "maio",
  "junho",
  "julho",
  "agosto",
  "setembro",
  "outubro",
  "novembro",
  "dezembro",
];

export interface CivilDate {
  y: number;
  /** 1..12 */
  m: number;
  /** 1..31 */
  d: number;
}

// ---------------------------------------------------------------------------
// Datas civis (AAAA-MM-DD) sem depender do fuso do navegador
// ---------------------------------------------------------------------------

export function parseISODate(value: string): CivilDate | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const y = Number(match[1]);
  const m = Number(match[2]);
  const d = Number(match[3]);
  if (y < 1900 || y > 2999 || m < 1 || m > 12 || d < 1 || d > 31) return null;
  const probe = new Date(Date.UTC(y, m - 1, d));
  if (probe.getUTCFullYear() !== y || probe.getUTCMonth() !== m - 1 || probe.getUTCDate() !== d) return null;
  return { y, m, d };
}

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

export function isoFromParts(y: number, m: number, d: number): string {
  return `${String(y).padStart(4, "0")}-${pad2(m)}-${pad2(d)}`;
}

/** Dias desde 1970-01-01 (pode ser negativo). */
export function epochDayFromISO(value: string): number | null {
  const parsed = parseISODate(value);
  if (!parsed) return null;
  return Math.trunc(Date.UTC(parsed.y, parsed.m - 1, parsed.d) / 86_400_000);
}

export function isoFromEpochDay(epochDay: number): string {
  const dt = new Date(epochDay * 86_400_000);
  return isoFromParts(dt.getUTCFullYear(), dt.getUTCMonth() + 1, dt.getUTCDate());
}

export function addDays(value: string, days: number): string {
  const epoch = epochDayFromISO(value);
  if (epoch === null) return value;
  return isoFromEpochDay(epoch + days);
}

/** a - b em dias (0 se inválido). */
export function diffDays(a: string, b: string): number {
  const ea = epochDayFromISO(a);
  const eb = epochDayFromISO(b);
  if (ea === null || eb === null) return 0;
  return ea - eb;
}

/** 0 = domingo … 6 = sábado; -1 se inválido. */
export function weekdayOf(value: string): number {
  const epoch = epochDayFromISO(value);
  if (epoch === null) return -1;
  // 1970-01-01 foi quinta-feira (4).
  return (((epoch + 4) % 7) + 7) % 7;
}

/** Segunda-feira da semana da data informada. */
export function startOfWeek(value: string): string {
  const weekday = weekdayOf(value);
  if (weekday < 0) return value;
  const offset = weekday === 0 ? -6 : 1 - weekday;
  return addDays(value, offset);
}

/** 7 datas (segunda a domingo) da semana da data informada. */
export function weekDates(value: string): string[] {
  const monday = startOfWeek(value);
  return Array.from({ length: 7 }, (_, i) => addDays(monday, i));
}

/** 42 datas (6 semanas, segunda a domingo) cobrindo o mês da data informada. */
export function monthGrid(value: string): string[] {
  const parsed = parseISODate(value);
  if (!parsed) return [];
  const first = isoFromParts(parsed.y, parsed.m, 1);
  const start = startOfWeek(first);
  return Array.from({ length: 42 }, (_, i) => addDays(start, i));
}

export function monthOf(value: string): number {
  return parseISODate(value)?.m ?? 0;
}

export function addMonthsClamped(value: string, months: number): string {
  const parsed = parseISODate(value);
  if (!parsed) return value;
  const total = parsed.y * 12 + (parsed.m - 1) + months;
  const y = Math.floor(total / 12);
  const m = (total % 12) + 1;
  const lastDay = new Date(Date.UTC(y, m, 0)).getUTCDate();
  return isoFromParts(y, m, Math.min(parsed.d, lastDay));
}

function capitalize(text: string): string {
  return text.length > 0 ? text[0].toUpperCase() + text.slice(1) : text;
}

/** "30/12/2026" */
export function formatDateDisplay(value: string): string {
  const parsed = parseISODate(value);
  if (!parsed) return "—";
  return `${pad2(parsed.d)}/${pad2(parsed.m)}/${parsed.y}`;
}

/** "30/12" */
export function formatDayMonth(value: string): string {
  const parsed = parseISODate(value);
  if (!parsed) return "—";
  return `${pad2(parsed.d)}/${pad2(parsed.m)}`;
}

/** "Quarta-feira, 30 de dezembro de 2026" */
export function dateLongLabel(value: string): string {
  const parsed = parseISODate(value);
  if (!parsed) return "—";
  const weekday = weekdayOf(value);
  const weekdayLabel =
    weekday === 0 ? "Domingo" : weekday === 6 ? "Sábado" : `${WEEKDAY_LABELS[weekday] ?? ""}-feira`;
  return `${weekdayLabel}, ${parsed.d} de ${MONTHS_PT[parsed.m - 1]} de ${parsed.y}`;
}

/** "Dezembro de 2026" */
export function monthLabel(value: string): string {
  const parsed = parseISODate(value);
  if (!parsed) return "—";
  return `${capitalize(MONTHS_PT[parsed.m - 1])} de ${parsed.y}`;
}

/** "28 dez – 3 jan de 2027" (ou "28 dez – 3 jan" no mesmo ano). */
export function weekRangeLabel(startISO: string, endISO: string): string {
  const a = parseISODate(startISO);
  const b = parseISODate(endISO);
  if (!a || !b) return "—";
  const shortMonth = (m: number) => MONTHS_PT[m - 1].slice(0, 3);
  if (a.y === b.y && a.m === b.m) {
    return `${a.d}–${b.d} de ${shortMonth(a.m)} de ${a.y}`;
  }
  if (a.y === b.y) {
    return `${a.d} ${shortMonth(a.m)} – ${b.d} ${shortMonth(b.m)} de ${a.y}`;
  }
  return `${a.d} ${shortMonth(a.m)} ${a.y} – ${b.d} ${shortMonth(b.m)} ${b.y}`;
}

// ---------------------------------------------------------------------------
// Horários do dia (minutos desde 00:00 no fuso de exibição)
// ---------------------------------------------------------------------------

export function parseHHMM(value: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const h = Number(match[1]);
  const m = Number(match[2]);
  if (h > 23 || m > 59) return null;
  return h * 60 + m;
}

export function formatHHMM(minutes: number): string {
  const clamped = Math.max(0, Math.min(DAY_MINUTES, Math.round(minutes)));
  const h = Math.floor(clamped / 60);
  const m = clamped % 60;
  // 24:00 só é usado como limite superior de exibição; para início exibimos 23:59.
  if (h >= 24) return "23:59";
  return `${pad2(h)}:${pad2(m)}`;
}

export function snapMinutes(minutes: number, step: number = SNAP_MINUTES): number {
  const safeStep = Math.max(1, Math.round(step));
  return Math.round(minutes / safeStep) * safeStep;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

export interface SPDateTime {
  /** AAAA-MM-DD em America/Sao_Paulo. */
  date: string;
  /** Minutos desde 00:00 em America/Sao_Paulo. */
  minutes: number;
  /** HH:MM em America/Sao_Paulo. */
  time: string;
}

const spPartsFmt = new Intl.DateTimeFormat("en-CA", {
  timeZone: "America/Sao_Paulo",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});

function spPartsFromDate(d: Date): SPDateTime | null {
  if (Number.isNaN(d.getTime())) return null;
  const parts = spPartsFmt.formatToParts(d);
  const pick = (type: string) => parts.find((p) => p.type === type)?.value ?? "";
  const year = Number(pick("year"));
  const month = Number(pick("month"));
  const day = Number(pick("day"));
  const hour = Number(pick("hour"));
  const minute = Number(pick("minute"));
  if (!year || !month || !day || Number.isNaN(hour) || Number.isNaN(minute)) return null;
  const minutes = hour * 60 + minute;
  return { date: isoFromParts(year, month, day), minutes, time: `${pad2(hour)}:${pad2(minute)}` };
}

/** Converte um instante UTC ISO para data/hora locais em America/Sao_Paulo. */
export function isoToSP(iso: string): SPDateTime | null {
  return spPartsFromDate(new Date(iso));
}

/** Data/hora atuais em America/Sao_Paulo (para a linha do tempo "agora"). */
export function spNow(now: Date = new Date()): SPDateTime {
  return spPartsFromDate(now) ?? { date: "1970-01-01", minutes: 0, time: "00:00" };
}

// ---------------------------------------------------------------------------
// Faixa visível da grade
// ---------------------------------------------------------------------------

export interface GridRange {
  startMin: number;
  endMin: number;
  totalMin: number;
}

export interface SlotSpan {
  startMin: number;
  endMin: number;
}

/**
 * Calcula a faixa de horários exibida na grade vertical: parte do expediente da clínica
 * e se estende para incluir agendamentos/bloqueios fora dele (ex.: encaixes).
 */
export function gridRange(agenda: ClinicAgenda, spans: SlotSpan[]): GridRange {
  let start = parseHHMM(agenda.day_start) ?? 8 * 60;
  let end = parseHHMM(agenda.day_end) ?? 18 * 60;
  if (end <= start) end = start + 60;
  for (const span of spans) {
    if (span.endMin <= span.startMin) continue;
    if (span.startMin < start) start = span.startMin;
    if (span.endMin > end) end = span.endMin;
  }
  start = Math.max(0, Math.floor(start / 30) * 30);
  end = Math.min(DAY_MINUTES, Math.ceil(end / 30) * 30);
  if (end <= start) end = Math.min(DAY_MINUTES, start + 60);
  if (end <= start) start = Math.max(0, end - 60);
  return { startMin: start, endMin: end, totalMin: end - start };
}

// ---------------------------------------------------------------------------
// Faixas (lanes) para horários sobrepostos
// ---------------------------------------------------------------------------

export interface LaneItem<T> {
  item: T;
  lane: number;
  lanes: number;
}

/**
 * Distribui itens com horários sobrepostos em faixas lado a lado. Cada grupo de itens
 * conectados por sobreposição recebe `lanes` colunas; itens sem sobreposição ficam em
 * uma única faixa (lane 0, lanes 1).
 */
export function layoutLanes<T extends SlotSpan>(items: T[]): LaneItem<T>[] {
  const indexed = items.map((item, index) => ({ item, index }));
  indexed.sort((a, b) => a.item.startMin - b.item.startMin || a.item.endMin - b.item.endMin || a.index - b.index);
  const result: LaneItem<T>[] = new Array(items.length);
  let cluster: { item: T; index: number; lane: number }[] = [];
  let laneEnds: number[] = [];
  let clusterEnd = -1;

  const flush = () => {
    const lanes = Math.max(1, laneEnds.length);
    for (const entry of cluster) {
      result[entry.index] = { item: entry.item, lane: entry.lane, lanes };
    }
    cluster = [];
    laneEnds = [];
    clusterEnd = -1;
  };

  for (const entry of indexed) {
    if (cluster.length > 0 && entry.item.startMin >= clusterEnd) flush();
    let lane = laneEnds.findIndex((end) => end <= entry.item.startMin);
    if (lane === -1) {
      lane = laneEnds.length;
      laneEnds.push(entry.item.endMin);
    } else {
      laneEnds[lane] = entry.item.endMin;
    }
    cluster.push({ ...entry, lane });
    clusterEnd = Math.max(clusterEnd, entry.item.endMin);
  }
  if (cluster.length > 0) flush();
  return result;
}

// ---------------------------------------------------------------------------
// Filtros de exibição
// ---------------------------------------------------------------------------

/** Agendamentos cujo início cai na data local informada (America/Sao_Paulo). */
export function appointmentsOnDate(list: Appointment[], date: string): Appointment[] {
  return list
    .filter((appt) => isoToSP(appt.start_at)?.date === date)
    .slice()
    .sort((a, b) => a.start_at.localeCompare(b.start_at) || a.created_at.localeCompare(b.created_at));
}

/**
 * Bloqueios exibidos em uma coluna. Sem dentista fixo (visões Dia/Semana): mostra bloqueios
 * que alcançam os filtros ativos. Com dentista fixo (visão Equipe): bloqueios daquele
 * dentista + globais + de cadeira (que valem para qualquer dentista que use a cadeira).
 */
export function blocksForColumn(
  blocks: ScheduleBlock[],
  date: string,
  options: { dentistId?: string | null; fixedDentist?: boolean; chairId?: string | null },
): ScheduleBlock[] {
  return blocks
    .filter((block) => {
      const start = isoToSP(block.start_at);
      const end = isoToSP(block.end_at);
      if (!start || !end) return false;
      // Bloqueio aparece na data em que começa ou, se atravessa dias, em cada dia coberto.
      const startEpoch = epochDayFromISO(start.date);
      const endEpoch = epochDayFromISO(end.date);
      const dayEpoch = epochDayFromISO(date);
      if (startEpoch === null || endEpoch === null || dayEpoch === null) return false;
      const endDay = end.minutes === 0 ? endEpoch - 1 : endEpoch;
      if (dayEpoch < startEpoch || dayEpoch > endDay) return false;
      if (options.fixedDentist) {
        if (block.dentist_id && block.dentist_id !== options.dentistId) return false;
      } else if (options.dentistId && block.dentist_id && block.dentist_id !== options.dentistId) {
        return false;
      }
      if (options.chairId && block.chair_id && block.chair_id !== options.chairId) return false;
      return true;
    })
    .slice()
    .sort((a, b) => a.start_at.localeCompare(b.start_at));
}

/** Minutos locais (relativos ao dia civil) de início/fim de um bloqueio, recortados no dia. */
export function blockSpanOnDate(block: ScheduleBlock, date: string): { startMin: number; endMin: number } | null {
  const start = isoToSP(block.start_at);
  const end = isoToSP(block.end_at);
  if (!start || !end) return null;
  const sameStartDay = start.date === date;
  const sameEndDay = end.date === date;
  if (!sameStartDay && !sameEndDay && date < start.date) return null;
  if (!sameStartDay && !sameEndDay && date > end.date) return null;
  const startMin = sameStartDay ? start.minutes : 0;
  const endMin = sameEndDay ? end.minutes : DAY_MINUTES;
  if (endMin <= startMin) return null;
  return { startMin, endMin };
}

/** Início/fim (minutos locais, fim pode passar de 1440 em plantões atravessando a meia-noite). */
export function appointmentSpan(appt: Appointment): SlotSpan | null {
  const start = isoToSP(appt.start_at);
  if (!start) return null;
  return { startMin: start.minutes, endMin: start.minutes + appt.duration_min };
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

export const STATUS_LABELS: Record<string, string> = {
  AGENDADO: "Agendado",
  CONFIRMADO: "Confirmado",
  AGUARDANDO: "Aguardando",
  EM_ATENDIMENTO: "Em atendimento",
  CONCLUIDO: "Concluído",
  FALTOU: "Faltou",
  CANCELADO: "Cancelado",
};

export function statusLabel(status: string): string {
  return STATUS_LABELS[status] ?? status;
}

export type AgendaTone = "primary" | "success" | "warning" | "accent" | "neutral" | "danger";

export function statusTone(status: string): AgendaTone {
  switch (status) {
    case "AGENDADO":
      return "primary";
    case "CONFIRMADO":
      return "success";
    case "AGUARDANDO":
      return "warning";
    case "EM_ATENDIMENTO":
      return "accent";
    case "FALTOU":
      return "danger";
    default:
      return "neutral";
  }
}

export function statusDotClass(status: string): string {
  switch (status) {
    case "AGENDADO":
      return "bg-primary";
    case "CONFIRMADO":
      return "bg-success";
    case "AGUARDANDO":
      return "bg-warning";
    case "EM_ATENDIMENTO":
      return "bg-accent";
    case "FALTOU":
      return "bg-danger";
    default:
      return "bg-muted";
  }
}

/** Status que ainda ocupam o horário (não liberam a grade). */
export function statusBusy(status: string): boolean {
  return status !== "CANCELADO" && status !== "FALTOU";
}

/** Status finais: não podem ser editados nem trocar de status. */
export function statusFinal(status: string): boolean {
  return status === "CONCLUIDO" || status === "CANCELADO";
}

export interface StatusAction {
  to: AppointmentStatus;
  label: string;
}

export const STATUS_FLOW: Record<string, StatusAction[]> = {
  AGENDADO: [
    { to: "CONFIRMADO", label: "Confirmar" },
    { to: "AGUARDANDO", label: "Aguardando" },
    { to: "EM_ATENDIMENTO", label: "Iniciar atendimento" },
    { to: "FALTOU", label: "Faltou" },
    { to: "CANCELADO", label: "Cancelar" },
  ],
  CONFIRMADO: [
    { to: "AGUARDANDO", label: "Aguardando" },
    { to: "EM_ATENDIMENTO", label: "Iniciar atendimento" },
    { to: "FALTOU", label: "Faltou" },
    { to: "CANCELADO", label: "Cancelar" },
  ],
  AGUARDANDO: [
    { to: "EM_ATENDIMENTO", label: "Iniciar atendimento" },
    { to: "FALTOU", label: "Faltou" },
    { to: "CANCELADO", label: "Cancelar" },
  ],
  EM_ATENDIMENTO: [
    { to: "CONCLUIDO", label: "Concluir" },
    { to: "CANCELADO", label: "Cancelar" },
  ],
  CONCLUIDO: [],
  FALTOU: [{ to: "AGENDADO", label: "Reabrir (agendado)" }],
  CANCELADO: [],
};

export function statusActions(status: string): StatusAction[] {
  return STATUS_FLOW[status] ?? [];
}

// ---------------------------------------------------------------------------
// Navegação por período e sugestões de horário
// ---------------------------------------------------------------------------

export function viewRange(view: AgendaView, selectedDate: string): { from: string; to: string } {
  if (view === "week") {
    const from = startOfWeek(selectedDate);
    return { from, to: addDays(from, 6) };
  }
  if (view === "month") {
    const grid = monthGrid(selectedDate);
    return grid.length > 0 ? { from: grid[0], to: grid[grid.length - 1] } : { from: selectedDate, to: selectedDate };
  }
  return { from: selectedDate, to: selectedDate };
}

/** Passo de navegação (‹ ›) conforme a visão. */
export function shiftDate(view: AgendaView, selectedDate: string, direction: 1 | -1): string {
  if (view === "week") return addDays(selectedDate, 7 * direction);
  if (view === "month") return addMonthsClamped(selectedDate, direction);
  return addDays(selectedDate, direction);
}

/**
 * Horário sugerido (minutos) para um novo agendamento em uma data: primeiro slot do
 * expediente; se a data for hoje, o próximo múltiplo do slot a partir da hora atual.
 */
export function suggestedStartMinutes(agenda: ClinicAgenda, forDate: string, today: string, nowMinutes: number): number {
  const dayStart = parseHHMM(agenda.day_start) ?? 8 * 60;
  const dayEnd = parseHHMM(agenda.day_end) ?? 18 * 60;
  const slot = Math.max(5, agenda.slot_minutes || 30);
  if (forDate !== today) return dayStart;
  let next = Math.ceil(nowMinutes / slot) * slot;
  if (next < dayStart) next = dayStart;
  if (next > dayEnd - 5) next = Math.max(dayStart, dayEnd - slot);
  return next;
}

// ---------------------------------------------------------------------------
// Mensagem de WhatsApp (o link wa.me é montado e validado no backend)
// ---------------------------------------------------------------------------

export function buildWhatsappMessage(args: {
  patientName: string;
  clinicName: string;
  date: string;
  time: string;
  dentistName: string;
  procedureLabel?: string | null;
  kind?: "confirm" | "reminder" | "reschedule";
}): string {
  const firstName = args.patientName.trim().split(/\s+/)[0] ?? "";
  const clinic = args.clinicName.trim() || "nossa clínica";
  const when = `${formatDateDisplay(args.date)} às ${args.time}`;
  const proc = args.procedureLabel?.trim() ? ` para ${args.procedureLabel.trim()}` : "";
  if (args.kind === "reminder") {
    return `Olá, ${firstName}! Passando para lembrar da sua consulta em ${when} com ${args.dentistName}${proc}. Responda esta mensagem para confirmar. — ${clinic}`;
  }
  if (args.kind === "reschedule") {
    return `Olá, ${firstName}! Sua consulta na ${clinic} foi reagendada para ${when} com ${args.dentistName}${proc}. Se precisar alterar, responda esta mensagem.`;
  }
  return `Olá, ${firstName}! Confirmamos sua consulta na ${clinic} em ${when} com ${args.dentistName}${proc}. Por favor, responda para confirmar. Obrigado!`;
}
