import { useEffect, useMemo, useRef, useState, type MouseEvent as ReactMouseEvent, type PointerEvent as ReactPointerEvent } from "react";
import { createPortal } from "react-dom";
import { AlertTriangle, Ban, Plus, Stethoscope } from "lucide-react";
import { EmptyState } from "../../components/ui";
import { cn } from "../../lib/cn";
import { WEEKDAY_LABELS, WEEKDAY_SHORT } from "../../lib/format";
import {
  appointmentSpan,
  appointmentsOnDate,
  blockSpanOnDate,
  blocksForColumn,
  clamp,
  DAY_MINUTES,
  dateLongLabel,
  formatDateDisplay,
  formatDayMonth,
  formatHHMM,
  gridRange,
  isoToSP,
  layoutLanes,
  monthGrid,
  monthOf,
  parseHHMM,
  PX_PER_MIN,
  SNAP_MINUTES,
  snapMinutes,
  statusDotClass,
  statusFinal,
  statusLabel,
  weekDates,
  weekdayOf,
  type AgendaView,
  type SlotSpan,
} from "../../lib/agenda";
import type { AgendaList, Appointment, ClinicAgenda, ScheduleBlock } from "../../lib/types";

export interface AgendaGridProps {
  view: AgendaView;
  selectedDate: string;
  list: AgendaList;
  chairFilterId: string | null;
  canManage: boolean;
  busyId: string | null;
  nowDate: string;
  nowMinutes: number;
  onOpenAppointment: (appt: Appointment) => void;
  onOpenBlock: (block: ScheduleBlock) => void;
  onCreateAt: (slot: { date: string; minutes: number; dentistId?: string | null }) => void;
  onMoveAppointment: (appt: Appointment, target: { date: string; minutes: number; dentistId: string }) => void;
  onResizeAppointment: (appt: Appointment, durationMin: number) => void;
  /** Visão mensal: abre o dia selecionado na visão Dia. */
  onSelectDay: (date: string) => void;
  /** Visão mensal: abre o modal de novo agendamento para a data. */
  onCreateDay: (date: string) => void;
}

interface GridColumn {
  key: string;
  date: string;
  /** Preenchido apenas na visão Equipe (coluna = dentista). */
  dentistId: string | null;
  title: string;
  subtitle: string;
  color: string | null;
  appointments: Appointment[];
  blocks: ScheduleBlock[];
}

interface LaningItem extends SlotSpan {
  appt: Appointment;
}

function safeHex(color: string | null | undefined): string | null {
  if (!color) return null;
  return /^#[0-9a-fA-F]{3,8}$/.test(color.trim()) ? color.trim() : null;
}

function colorMix(color: string | null | undefined, percent: number, fallback: string): string {
  const hex = safeHex(color) ?? fallback;
  return `color-mix(in srgb, ${hex} ${percent}%, var(--surface))`;
}

const WEEKDAY_HEADERS = ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb", "Dom"] as const;

export function AgendaGrid(props: AgendaGridProps) {
  if (props.view === "month") return <MonthGrid {...props} />;
  return <TimeGrid {...props} />;
}

// ---------------------------------------------------------------------------
// Grade vertical: Dia, Semana e Equipe
// ---------------------------------------------------------------------------

interface MoveState {
  appt: Appointment;
  pointerId: number;
  startX: number;
  startY: number;
  moved: boolean;
  x: number;
  y: number;
  /** Distância (em minutos) entre o topo do card e o ponto onde foi agarrado. */
  offsetMin: number;
  preview: { colKey: string; date: string; minutes: number; dentistId: string } | null;
}

interface ResizeState {
  appt: Appointment;
  pointerId: number;
  startY: number;
  minutes: number;
}

function TimeGrid({
  view,
  selectedDate,
  list,
  chairFilterId,
  canManage,
  busyId,
  nowDate,
  nowMinutes,
  onOpenAppointment,
  onOpenBlock,
  onCreateAt,
  onMoveAppointment,
  onResizeAppointment,
}: AgendaGridProps) {
  const agenda: ClinicAgenda = list.meta.clinic_agenda;
  const scrollRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<MoveState | null>(null);
  const resizeRef = useRef<ResizeState | null>(null);
  /** Após um arraste/redimensionamento, ignora o clique sintetizado pelo navegador no destino. */
  const suppressClickUntilRef = useRef(0);
  const [drag, setDragState] = useState<MoveState | null>(null);
  const [resize, setResizeState] = useState<ResizeState | null>(null);

  function setDrag(next: MoveState | null) {
    dragRef.current = next;
    setDragState(next);
  }
  function setResize(next: ResizeState | null) {
    resizeRef.current = next;
    setResizeState(next);
  }

  const columns = useMemo<GridColumn[]>(() => {
    if (view === "team") {
      return list.meta.dentists.map((dentist) => {
        const appointments = appointmentsOnDate(list.appointments, selectedDate).filter((a) => a.dentist_id === dentist.id);
        const blocks = blocksForColumn(list.blocks, selectedDate, {
          fixedDentist: true,
          dentistId: dentist.id,
          chairId: chairFilterId,
        });
        return {
          key: `team-${dentist.id}`,
          date: selectedDate,
          dentistId: dentist.id,
          title: dentist.nome,
          subtitle: `${dentist.especialidade.trim() || "Clínico geral"} · ${appointments.length} agend.`,
          color: dentist.agenda_color,
          appointments,
          blocks,
        };
      });
    }

    const dates = view === "week" ? weekDates(selectedDate) : [selectedDate];
    return dates.map((date) => {
      const weekday = weekdayOf(date);
      const appointments = appointmentsOnDate(list.appointments, date);
      const blocks = blocksForColumn(list.blocks, date, { chairId: chairFilterId });
      const isToday = date === nowDate;
      const countLabel = `${appointments.length} agendamento${appointments.length === 1 ? "" : "s"}`;
      if (view === "day") {
        return {
          key: `day-${date}`,
          date,
          dentistId: null,
          title: `${WEEKDAY_LABELS[weekday] ?? ""}-feira`,
          subtitle: `${formatDateDisplay(date)}${isToday ? " · Hoje" : ""} · ${countLabel}`,
          color: null,
          appointments,
          blocks,
        };
      }
      return {
        key: `week-${date}`,
        date,
        dentistId: null,
        title: WEEKDAY_SHORT[weekday] ?? "",
        subtitle: `${formatDayMonth(date)}${isToday ? " · Hoje" : ""} · ${appointments.length} ag.`,
        color: null,
        appointments,
        blocks,
      };
    });
  }, [view, selectedDate, list, chairFilterId, nowDate]);

  const range = useMemo(() => {
    const spans: SlotSpan[] = [];
    for (const col of columns) {
      for (const appt of col.appointments) {
        const sp = appointmentSpan(appt);
        if (sp) spans.push(sp);
      }
      for (const block of col.blocks) {
        const sp = blockSpanOnDate(block, col.date);
        if (sp) spans.push(sp);
      }
    }
    return gridRange(agenda, spans);
  }, [columns, agenda]);

  const rangeStartRef = useRef(range.startMin);
  rangeStartRef.current = range.startMin;

  const gridHeight = Math.max(240, range.totalMin * PX_PER_MIN);
  const hourMarks = useMemo(() => {
    const out: number[] = [];
    for (let m = Math.ceil(range.startMin / 60) * 60; m < range.endMin; m += 60) out.push(m);
    return out;
  }, [range]);
  const halfMarks = useMemo(() => {
    if (range.totalMin > 12 * 60) return [];
    const out: number[] = [];
    for (let m = Math.ceil(range.startMin / 30) * 30; m < range.endMin; m += 30) {
      if (m % 60 !== 0) out.push(m);
    }
    return out;
  }, [range]);

  const breakSpan = useMemo(() => {
    const bs = parseHHMM(agenda.break_start);
    const be = parseHHMM(agenda.break_end);
    if (bs === null || be === null || be <= bs) return null;
    const start = Math.max(bs, range.startMin);
    const end = Math.min(be, range.endMin);
    if (end <= start) return null;
    return { startMin: start, endMin: end, label: agenda.break_start && agenda.break_end ? `${agenda.break_start}–${agenda.break_end}` : "" };
  }, [agenda, range]);

  const hasTodayColumn = columns.some((c) => c.date === nowDate);
  const showNowLine = hasTodayColumn && nowMinutes >= range.startMin && nowMinutes <= range.endMin;

  // Rola até a região atual (ou topo do expediente).
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const today = view === "team" ? selectedDate === nowDate : columns.some((c) => c.date === nowDate);
    const target = today && nowMinutes >= range.startMin && nowMinutes <= range.endMin ? nowMinutes : range.startMin;
    el.scrollTop = Math.max(0, (target - range.startMin) * PX_PER_MIN - 90);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, selectedDate, range.startMin, range.endMin]);

  // Arrastar (mover) e redimensionar com Pointer Events.
  const interacting = drag !== null || resize !== null;
  useEffect(() => {
    if (!interacting) return;

    const onPointerMove = (e: PointerEvent) => {
      const d = dragRef.current;
      if (d && d.pointerId === e.pointerId) {
        const moved = d.moved || Math.hypot(e.clientX - d.startX, e.clientY - d.startY) > 5;
        let preview: MoveState["preview"] = null;
        if (moved) {
          const under = document.elementFromPoint(e.clientX, e.clientY) as HTMLElement | null;
          const col = under?.closest("[data-agenda-col]") as HTMLElement | null;
          if (col) {
            const rect = col.getBoundingClientRect();
            const raw = rangeStartRef.current + (e.clientY - rect.top) / PX_PER_MIN - d.offsetMin;
            const maxStart = Math.max(0, DAY_MINUTES - d.appt.duration_min);
            const minutes = clamp(snapMinutes(raw, SNAP_MINUTES), 0, maxStart);
            const dentistFromCol = col.dataset.dentistId || null;
            preview = {
              colKey: col.dataset.colKey ?? "",
              date: col.dataset.date ?? "",
              minutes,
              dentistId: dentistFromCol ?? d.appt.dentist_id,
            };
          }
        }
        setDrag({ ...d, moved, x: e.clientX, y: e.clientY, preview });
        return;
      }
      const r = resizeRef.current;
      if (r && r.pointerId === e.pointerId) {
        const deltaMin = snapMinutes((e.clientY - r.startY) / PX_PER_MIN, SNAP_MINUTES);
        const startMin = appointmentSpan(r.appt)?.startMin ?? 0;
        const maxDuration = Math.max(5, Math.min(600, DAY_MINUTES - startMin));
        const minutes = clamp(r.appt.duration_min + deltaMin, 5, maxDuration);
        if (minutes !== r.minutes) setResize({ ...r, minutes });
      }
    };

    const onPointerUp = (e: PointerEvent) => {
      const d = dragRef.current;
      if (d && d.pointerId === e.pointerId) {
        const preview = d.preview;
        const moved = d.moved;
        setDrag(null);
        if (moved) suppressClickUntilRef.current = performance.now() + 300;
        if (moved && preview) {
          const sp = isoToSP(d.appt.start_at);
          const sameDate = preview.date === (sp?.date ?? "");
          const sameTime = preview.minutes === (sp?.minutes ?? -1);
          const sameDentist = preview.dentistId === d.appt.dentist_id;
          if (!sameDate || !sameTime || !sameDentist) {
            onMoveAppointment(d.appt, { date: preview.date, minutes: preview.minutes, dentistId: preview.dentistId });
          }
        }
        return;
      }
      const r = resizeRef.current;
      if (r && r.pointerId === e.pointerId) {
        setResize(null);
        if (r.minutes !== r.appt.duration_min) {
          suppressClickUntilRef.current = performance.now() + 300;
          onResizeAppointment(r.appt, r.minutes);
        }
      }
    };

    const onPointerCancel = () => {
      setDrag(null);
      setResize(null);
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setDrag(null);
        setResize(null);
      }
    };

    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    window.addEventListener("pointercancel", onPointerCancel);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
      window.removeEventListener("pointercancel", onPointerCancel);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [interacting, onMoveAppointment, onResizeAppointment]);

  function beginMove(e: ReactPointerEvent<HTMLDivElement>, appt: Appointment) {
    if (!canManage || busyId === appt.id || statusFinal(appt.status) || e.button !== 0) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const offsetMin = clamp((e.clientY - rect.top) / PX_PER_MIN, 0, Math.max(0, appt.duration_min - 5));
    setDrag({
      appt,
      pointerId: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      moved: false,
      x: e.clientX,
      y: e.clientY,
      offsetMin,
      preview: null,
    });
  }

  function beginResize(e: ReactPointerEvent<HTMLDivElement>, appt: Appointment) {
    if (!canManage || busyId === appt.id || statusFinal(appt.status) || e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    setResize({ appt, pointerId: e.pointerId, startY: e.clientY, minutes: appt.duration_min });
  }

  function handleCardClick(appt: Appointment) {
    if (performance.now() < suppressClickUntilRef.current) return;
    onOpenAppointment(appt);
  }

  function handleColumnClick(e: ReactMouseEvent<HTMLDivElement>, col: GridColumn) {
    if (performance.now() < suppressClickUntilRef.current) return;
    if (!canManage || e.target !== e.currentTarget) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const raw = range.startMin + (e.clientY - rect.top) / PX_PER_MIN;
    const minutes = clamp(snapMinutes(raw, SNAP_MINUTES), range.startMin, Math.max(range.startMin, range.endMin - 5));
    onCreateAt({ date: col.date, minutes, dentistId: col.dentistId });
  }

  if (columns.length === 0) {
    return (
      <div className="card">
        <EmptyState
          icon={<Stethoscope className="size-5" aria-hidden="true" />}
          title="Nenhum dentista ativo"
          description="Cadastre ou ative um dentista em Administração › Dentistas para usar a visão por equipe."
        />
      </div>
    );
  }

  const dragged = drag?.moved ? drag : null;

  return (
    <div className="card overflow-hidden">
      <div ref={scrollRef} className="relative max-h-[calc(100vh-270px)] min-h-[420px] overflow-auto">
        {/* Cabeçalho fixo das colunas */}
        <div className="sticky top-0 z-40 flex border-b border-border bg-surface/95 backdrop-blur">
          <div className="sticky left-0 z-10 w-14 shrink-0 border-r border-border bg-surface-2/80" aria-hidden="true" />
          {columns.map((col) => {
            const workday = agenda.work_days.length === 0 || agenda.work_days.includes(weekdayOf(col.date));
            return (
              <div
                key={col.key}
                className={cn(
                  "min-w-0 flex-1 border-r border-border px-2 py-1.5 last:border-r-0",
                  !workday && "bg-surface-2/60",
                )}
              >
                <div className="flex min-w-0 items-center gap-1.5">
                  {col.color ? (
                    <span
                      className="size-2 shrink-0 rounded-full"
                      style={{ background: safeHex(col.color) ?? "var(--primary)" }}
                      aria-hidden="true"
                    />
                  ) : null}
                  <span className={cn("truncate text-[12.5px] font-semibold", workday ? "text-ink" : "text-muted")}>{col.title}</span>
                </div>
                <div className="truncate text-[10.5px] leading-tight text-muted">{col.subtitle}</div>
              </div>
            );
          })}
        </div>

        <div className="relative flex">
          {/* Coluna de horários */}
          <div className="sticky left-0 z-30 w-14 shrink-0 border-r border-border bg-surface-2/70" style={{ height: gridHeight }}>
            {hourMarks.map((m) => (
              <div
                key={m}
                className="absolute right-1.5 -translate-y-1/2 text-[10px] font-medium tabular-nums text-muted"
                style={{ top: (m - range.startMin) * PX_PER_MIN }}
              >
                {formatHHMM(m)}
              </div>
            ))}
          </div>

          {/* Colunas (dias ou dentistas) */}
          {columns.map((col) => {
            const workday = agenda.work_days.length === 0 || agenda.work_days.includes(weekdayOf(col.date));
            const items: LaningItem[] = col.appointments
              .map((appt) => {
                const sp = appointmentSpan(appt);
                return sp ? { appt, startMin: sp.startMin, endMin: sp.endMin } : null;
              })
              .filter((x): x is LaningItem => x !== null);
            const positioned = layoutLanes(items);
            const isTodayCol = col.date === nowDate;
            const isWeek = view === "week";

            return (
              <div
                key={col.key}
                data-agenda-col
                data-col-key={col.key}
                data-date={col.date}
                data-dentist-id={col.dentistId ?? ""}
                onClick={(e) => handleColumnClick(e, col)}
                className={cn(
                  "relative min-w-0 flex-1 border-r border-border last:border-r-0",
                  view !== "day" && "min-w-[128px]",
                  !workday && "bg-surface-2/40",
                  canManage && "cursor-cell",
                )}
                style={{ height: gridHeight }}
              >
                {/* Linhas de hora */}
                {hourMarks.map((m) => (
                  <div
                    key={`h-${m}`}
                    className="pointer-events-none absolute inset-x-0 border-t border-border/70"
                    style={{ top: (m - range.startMin) * PX_PER_MIN }}
                    aria-hidden="true"
                  />
                ))}
                {halfMarks.map((m) => (
                  <div
                    key={`m-${m}`}
                    className="pointer-events-none absolute inset-x-0 border-t border-dashed border-border/40"
                    style={{ top: (m - range.startMin) * PX_PER_MIN }}
                    aria-hidden="true"
                  />
                ))}

                {/* Intervalo de pausa */}
                {breakSpan ? (
                  <div
                    className="pointer-events-none absolute inset-x-0 flex items-start justify-center bg-surface-2/80"
                    style={{
                      top: (breakSpan.startMin - range.startMin) * PX_PER_MIN,
                      height: (breakSpan.endMin - breakSpan.startMin) * PX_PER_MIN,
                    }}
                    aria-hidden="true"
                  >
                    {(breakSpan.endMin - breakSpan.startMin) * PX_PER_MIN >= 22 ? (
                      <span className="mt-0.5 rounded-full bg-surface px-2 py-0.5 text-[9.5px] font-semibold uppercase tracking-wide text-muted">
                        Intervalo {breakSpan.label}
                      </span>
                    ) : null}
                  </div>
                ) : null}

                {/* Bloqueios */}
                {col.blocks.map((block) => {
                  const span = blockSpanOnDate(block, col.date);
                  if (!span) return null;
                  const top = (Math.max(span.startMin, range.startMin) - range.startMin) * PX_PER_MIN;
                  const height = Math.max(16, (Math.min(span.endMin, range.endMin) - Math.max(span.startMin, range.startMin)) * PX_PER_MIN - 2);
                  const label = `${formatHHMM(span.startMin)}–${formatHHMM(span.endMin)}`;
                  return (
                    <button
                      key={`${block.id}-${col.key}`}
                      type="button"
                      disabled={!canManage}
                      title={`${block.title} · ${label}${block.dentist_name ? ` · ${block.dentist_name}` : ""}${block.chair_name ? ` · ${block.chair_name}` : ""}`}
                      aria-label={`Bloqueio: ${block.title}, ${label}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        onOpenBlock(block);
                      }}
                      className={cn(
                        "absolute z-10 overflow-hidden rounded-lg border border-border px-1.5 py-1 text-left text-[10.5px] font-medium text-ink-soft transition-colors",
                        canManage && "hover:border-border-strong hover:text-ink",
                      )}
                      style={{
                        top,
                        height,
                        left: 2,
                        right: 2,
                        backgroundImage:
                          "repeating-linear-gradient(135deg, color-mix(in srgb, var(--muted) 18%, transparent) 0px, color-mix(in srgb, var(--muted) 18%, transparent) 6px, transparent 6px, transparent 12px)",
                      }}
                    >
                      <span className="flex items-center gap-1 truncate">
                        <Ban className="size-3 shrink-0" aria-hidden="true" />
                        <span className="truncate">{block.title}</span>
                      </span>
                      {height >= 36 ? (
                        <span className="block truncate text-[10px] font-normal text-muted">
                          {label}
                          {block.dentist_name && view === "team" ? "" : block.dentist_name ? ` · ${block.dentist_name}` : ""}
                          {block.chair_name ? ` · ${block.chair_name}` : ""}
                        </span>
                      ) : null}
                    </button>
                  );
                })}

                {/* Agendamentos */}
                {positioned.map(({ item, lane, lanes }) => {
                  const { appt } = item;
                  const span = { startMin: item.startMin, endMin: item.endMin };
                  const resizingThis = resize?.appt.id === appt.id;
                  const durationMin = resizingThis ? resize.minutes : appt.duration_min;
                  const endShown = span.startMin + durationMin;
                  const top = (span.startMin - range.startMin) * PX_PER_MIN;
                  const height = Math.max(18, durationMin * PX_PER_MIN - 2);
                  const canDrag = canManage && busyId !== appt.id && !statusFinal(appt.status);
                  const isDragSource = dragged?.appt.id === appt.id;
                  const dentistNames = appt.dentist_name;
                  const thirdLine =
                    view === "day"
                      ? `${dentistNames} · ${appt.chair_name ?? "Sem cadeira"}`
                      : view === "week"
                        ? dentistNames
                        : appt.chair_name ?? "Sem cadeira";

                  return (
                    <div
                      key={appt.id}
                      className="absolute z-20 p-[1px]"
                      style={{
                        top,
                        height,
                        left: `calc(${lane} * 100% / ${lanes})`,
                        width: `calc(100% / ${lanes})`,
                      }}
                    >
                      <div
                        role="button"
                        tabIndex={0}
                        aria-label={`${appt.patient_name}, ${formatHHMM(span.startMin)} às ${formatHHMM(endShown)}, ${statusLabel(appt.status)}${appt.has_conflict ? ", com conflito" : ""}${(appt.missed_streak ?? 0) >= 2 ? `, ${appt.missed_streak} faltas consecutivas` : ""}`}
                        onPointerDown={(e) => beginMove(e, appt)}
                        onClick={() => handleCardClick(appt)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            onOpenAppointment(appt);
                          }
                        }}
                        className={cn(
                          "group relative flex h-full w-full select-none flex-col overflow-hidden rounded-lg border border-border/80 text-left shadow-sm transition-[box-shadow,opacity] hover:shadow-md hover:ring-1 hover:ring-primary/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary",
                          canDrag ? "cursor-grab active:cursor-grabbing" : "cursor-pointer",
                          appt.status === "CANCELADO" && "opacity-55",
                          appt.status === "FALTOU" && "opacity-60",
                          appt.status === "CONCLUIDO" && "opacity-80",
                          appt.has_conflict && "ring-1 ring-danger/70",
                          isDragSource && "opacity-40",
                          busyId === appt.id && "animate-pulse",
                        )}
                        style={{
                          borderLeft: `4px solid ${safeHex(appt.dentist_color) ?? "var(--primary)"}`,
                          backgroundColor: colorMix(appt.dentist_color, 8, "var(--primary)"),
                        }}
                      >
                        <div className="flex min-w-0 flex-1 flex-col px-1.5 py-1">
                          <div className="flex min-w-0 items-center gap-1">
                            <span className={cn("size-1.5 shrink-0 rounded-full", statusDotClass(appt.status))} aria-hidden="true" />
                            <span
                              className={cn(
                                "min-w-0 flex-1 truncate text-[11.5px] font-semibold leading-[13px] text-ink",
                                appt.status === "CANCELADO" && "line-through",
                              )}
                            >
                              {appt.patient_name}
                            </span>
                            {(appt.missed_streak ?? 0) >= 2 ? (
                              <span
                                title={`${appt.missed_streak} faltas consecutivas — considere confirmar presença`}
                                className="shrink-0 rounded bg-warning/15 px-1 text-[9px] font-semibold leading-[13px] text-warning"
                              >
                                {appt.missed_streak} faltas
                              </span>
                            ) : null}
                            {appt.has_conflict ? (
                              <AlertTriangle className="size-3 shrink-0 text-danger" aria-hidden="true" />
                            ) : null}
                          </div>
                          {height >= 30 ? (
                            <div className="truncate text-[10px] leading-[11px] text-muted">
                              {formatHHMM(span.startMin)}–{formatHHMM(endShown)}
                              {isWeek ? "" : appt.procedure_label ? ` · ${appt.procedure_label}` : ""}
                              {height < 50 && appt.fit_in ? " · Encaixe" : ""}
                            </div>
                          ) : null}
                          {height >= 50 ? (
                            <div className="truncate text-[10px] leading-[11px] text-muted">
                              {thirdLine}
                              {appt.fit_in ? " · Encaixe" : ""}
                              {resizingThis ? ` · ${durationMin} min` : ""}
                            </div>
                          ) : resizingThis ? (
                            <div className="text-[10px] font-semibold leading-[11px] text-primary-600">{durationMin} min</div>
                          ) : null}
                        </div>

                        {canDrag ? (
                          <div
                            role="separator"
                            aria-label="Arraste para alterar a duração"
                            title="Arraste para alterar a duração"
                            onPointerDown={(e) => beginResize(e, appt)}
                            onClick={(e) => e.stopPropagation()}
                            className="absolute inset-x-0 bottom-0 z-10 flex h-2 cursor-ns-resize items-end justify-center"
                          >
                            <span className="mb-[1px] h-[2px] w-6 rounded-full bg-ink/25 opacity-0 transition-opacity group-hover:opacity-100" />
                          </div>
                        ) : null}
                      </div>
                    </div>
                  );
                })}

                {/* Pré-visualização do destino do arraste */}
                {dragged?.preview && dragged.preview.colKey === col.key ? (
                  <div
                    className="pointer-events-none absolute z-30 flex items-start overflow-hidden rounded-lg border-2 border-dashed border-primary bg-primary-50/85 px-1.5 py-1 text-[11px] font-semibold text-primary-600"
                    style={{
                      top: (dragged.preview.minutes - range.startMin) * PX_PER_MIN,
                      height: Math.max(18, dragged.appt.duration_min * PX_PER_MIN - 2),
                      left: 2,
                      right: 2,
                    }}
                  >
                    <span className="truncate">
                      {formatHHMM(dragged.preview.minutes)} · {dragged.appt.patient_name}
                    </span>
                  </div>
                ) : null}

                {/* Linha do horário atual */}
                {showNowLine && isTodayCol ? (
                  <div
                    className="pointer-events-none absolute inset-x-0 z-30 border-t-2 border-danger"
                    style={{ top: (nowMinutes - range.startMin) * PX_PER_MIN }}
                    aria-hidden="true"
                  >
                    <span className="absolute -left-1 -top-[5px] size-2 rounded-full bg-danger" />
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      </div>

      {/* Dica flutuante durante o arraste */}
      {dragged && dragged.preview
        ? createPortal(
            <div
              className="pointer-events-none fixed z-[70] rounded-xl border border-border bg-surface px-3 py-2 text-[12px] font-medium text-ink shadow-[var(--shadow-pop)]"
              style={{ left: dragged.x + 14, top: dragged.y + 14 }}
            >
              <div className="font-semibold">{dragged.appt.patient_name}</div>
              <div className="text-muted">
                {formatHHMM(dragged.preview.minutes)} · {dragged.appt.duration_min} min · {formatDateDisplay(dragged.preview.date)}
                {view === "team"
                  ? ` · ${dragged.preview.dentistId === dragged.appt.dentist_id ? dragged.appt.dentist_name : "outro dentista"}`
                  : ""}
              </div>
              <div className="mt-0.5 text-[10.5px] text-muted">Solte para reagendar · Esc cancela</div>
            </div>,
            document.body,
          )
        : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Visão Mensal
// ---------------------------------------------------------------------------

function MonthGrid({
  selectedDate,
  list,
  canManage,
  nowDate,
  onOpenAppointment,
  onOpenBlock,
  onSelectDay,
  onCreateDay,
}: AgendaGridProps) {
  const grid = useMemo(() => monthGrid(selectedDate), [selectedDate]);
  const currentMonth = monthOf(selectedDate);
  const agenda = list.meta.clinic_agenda;

  const days = useMemo(
    () =>
      grid.map((date) => ({
        date,
        blocks: blocksForColumn(list.blocks, date, {}),
        appointments: appointmentsOnDate(list.appointments, date),
      })),
    [grid, list],
  );

  return (
    <div className="card overflow-hidden">
      <div className="grid grid-cols-7 border-b border-border bg-surface-2/70">
        {WEEKDAY_HEADERS.map((label) => (
          <div key={label} className="px-2 py-2 text-center text-[11px] font-semibold uppercase tracking-wide text-muted">
            {label}
          </div>
        ))}
      </div>
      <div className="grid grid-cols-7">
        {days.map((day, index) => {
          const weekday = weekdayOf(day.date);
          const workday = agenda.work_days.length === 0 || agenda.work_days.includes(weekday);
          const inMonth = monthOf(day.date) === currentMonth;
          const isToday = day.date === nowDate;
          const isLastCol = index % 7 === 6;
          const isLastRow = index >= 35;
          const blockChips = day.blocks.slice(0, 2);
          const remainingSlots = Math.max(0, 3 - blockChips.length);
          const apptChips = day.appointments.slice(0, remainingSlots);
          const more = day.blocks.length - blockChips.length + (day.appointments.length - apptChips.length);
          const dayNumber = Number(day.date.slice(8, 10));

          return (
            <div
              key={day.date}
              role="gridcell"
              aria-label={dateLongLabel(day.date)}
              onClick={() => onSelectDay(day.date)}
              className={cn(
                "group relative flex min-h-[112px] cursor-pointer flex-col gap-1 border-b border-r border-border p-1.5 transition-colors hover:bg-surface-2/40",
                isLastCol && "border-r-0",
                isLastRow && "border-b-0",
                !inMonth && "bg-surface-2/50",
                !workday && inMonth && "bg-surface-2/30",
              )}
            >
              <div className="flex items-center justify-between gap-1">
                <span
                  className={cn(
                    "flex size-6 items-center justify-center rounded-full text-[11.5px] font-semibold tabular-nums",
                    isToday ? "bg-primary text-on-primary shadow-sm" : inMonth ? "text-ink" : "text-muted",
                  )}
                >
                  {dayNumber}
                </span>
                {canManage ? (
                  <button
                    type="button"
                    aria-label={`Novo agendamento em ${formatDateDisplay(day.date)}`}
                    title="Novo agendamento neste dia"
                    onClick={(e) => {
                      e.stopPropagation();
                      onCreateDay(day.date);
                    }}
                    className="flex size-5 items-center justify-center rounded-md text-muted opacity-0 transition-opacity hover:bg-primary-50 hover:text-primary-600 focus-visible:opacity-100 group-hover:opacity-100"
                  >
                    <Plus className="size-3.5" aria-hidden="true" />
                  </button>
                ) : null}
              </div>

              <div className="flex min-w-0 flex-col gap-0.5">
                {blockChips.map((block) => (
                  <button
                    key={block.id}
                    type="button"
                    disabled={!canManage}
                    title={`Bloqueio: ${block.title}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      onOpenBlock(block);
                    }}
                    className="flex w-full min-w-0 items-center gap-1 rounded-md border border-border bg-surface-2/80 px-1 py-0.5 text-left text-[10px] font-medium text-muted hover:text-ink-soft"
                  >
                    <Ban className="size-2.5 shrink-0" aria-hidden="true" />
                    <span className="truncate">{block.title}</span>
                  </button>
                ))}
                {apptChips.map((appt) => {
                  const sp = isoToSP(appt.start_at);
                  return (
                    <button
                      key={appt.id}
                      type="button"
                      title={`${sp?.time ?? ""} · ${appt.patient_name} · ${statusLabel(appt.status)}${appt.has_conflict ? " · conflito" : ""}${(appt.missed_streak ?? 0) >= 2 ? ` · ${appt.missed_streak} faltas consecutivas` : ""}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        onOpenAppointment(appt);
                      }}
                      className={cn(
                        "flex w-full min-w-0 items-center gap-1 rounded-md px-1 py-0.5 text-left text-[10.5px] transition-colors hover:brightness-95",
                        appt.status === "CANCELADO" && "opacity-55",
                        appt.status === "FALTOU" && "opacity-60",
                        appt.has_conflict && "ring-1 ring-danger/60",
                      )}
                      style={{
                        borderLeft: `3px solid ${safeHex(appt.dentist_color) ?? "var(--primary)"}`,
                        backgroundColor: colorMix(appt.dentist_color, 10, "var(--primary)"),
                      }}
                    >
                      <span className={cn("size-1.5 shrink-0 rounded-full", statusDotClass(appt.status))} aria-hidden="true" />
                      <span className="shrink-0 font-semibold tabular-nums text-ink-soft">{sp?.time ?? ""}</span>
                      <span className={cn("min-w-0 flex-1 truncate font-medium text-ink", appt.status === "CANCELADO" && "line-through")}>
                        {appt.patient_name}
                      </span>
                      {(appt.missed_streak ?? 0) >= 2 ? (
                        <span
                          title={`${appt.missed_streak} faltas consecutivas`}
                          className="shrink-0 rounded bg-warning/15 px-1 text-[9px] font-semibold text-warning"
                        >
                          {appt.missed_streak} faltas
                        </span>
                      ) : null}
                      {appt.has_conflict ? <AlertTriangle className="size-2.5 shrink-0 text-danger" aria-hidden="true" /> : null}
                    </button>
                  );
                })}
                {more > 0 ? <span className="px-1 text-[10px] font-medium text-muted">+{more} mais</span> : null}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
