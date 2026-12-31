// Tipos de UI e preferências leves da Agenda (persistidas em localStorage).

import type { AgendaView } from "../../lib/agenda";
import type { Appointment, ScheduleBlock } from "../../lib/types";

export interface AgendaPrefs {
  view: AgendaView;
  /** "" = todos os dentistas. */
  dentistId: string;
  /** "" = todas as cadeiras. */
  chairId: string;
}

const PREFS_KEY = "odontoclinic.agenda.prefs.v1";

const VALID_VIEWS: AgendaView[] = ["day", "week", "month", "team"];

export function loadAgendaPrefs(): AgendaPrefs {
  const fallback: AgendaPrefs = { view: "day", dentistId: "", chairId: "" };
  try {
    const raw = window.localStorage.getItem(PREFS_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<AgendaPrefs> | null;
    if (!parsed || typeof parsed !== "object") return fallback;
    return {
      view: VALID_VIEWS.includes(parsed.view as AgendaView) ? (parsed.view as AgendaView) : fallback.view,
      dentistId: typeof parsed.dentistId === "string" ? parsed.dentistId : "",
      chairId: typeof parsed.chairId === "string" ? parsed.chairId : "",
    };
  } catch {
    return fallback;
  }
}

export function saveAgendaPrefs(prefs: AgendaPrefs): void {
  try {
    window.localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // Preferência local é opcional: se o armazenamento estiver indisponível, seguimos sem persistir.
  }
}

export interface AppointmentModalRequest {
  nonce: number;
  mode: "create" | "edit";
  /** Presente no modo edição. */
  appointment?: Appointment;
  /** Presente no modo criação. */
  defaults?: {
    date: string;
    startMin: number;
    dentistId?: string | null;
    /** Paciente já selecionado (ação rápida da ficha do paciente). */
    patient?: { id: string; name: string };
  };
}

export interface BlockModalRequest {
  nonce: number;
  /** Presente no modo edição. */
  block?: ScheduleBlock;
  /** Presente no modo criação. */
  defaults?: { date: string; startMin: number; endMin: number; dentistId?: string | null };
}
