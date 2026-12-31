import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Ban, CalendarPlus, ChevronLeft, ChevronRight, RefreshCw } from "lucide-react";
import { Button, Callout, Checkbox, Input, LoadingBlock, SegmentedControl, Select } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { cn } from "../../lib/cn";
import {
  DAY_MINUTES,
  dateLongLabel,
  formatDateDisplay,
  formatHHMM,
  isoToSP,
  monthLabel,
  parseHHMM,
  parseISODate,
  shiftDate,
  spNow,
  statusDotClass,
  statusLabel,
  suggestedStartMinutes,
  viewRange,
  weekRangeLabel,
  type AgendaView,
} from "../../lib/agenda";
import {
  APPOINTMENT_STATUSES,
  type AgendaList,
  type AgendaMeta,
  type Appointment,
  type PageIntent,
  type SaveAppointmentResult,
  type ScheduleBlock,
  type Session,
} from "../../lib/types";
import { AgendaGrid } from "./AgendaGrid";
import { AppointmentDetailsModal } from "./AppointmentDetailsModal";
import { AppointmentModal } from "./AppointmentModal";
import { BlockModal } from "./BlockModal";
import { WhatsappModal } from "./WhatsappModal";
import {
  loadAgendaPrefs,
  saveAgendaPrefs,
  type AgendaPrefs,
  type AppointmentModalRequest,
  type BlockModalRequest,
} from "./agendaUi";

const VIEW_OPTIONS: { id: AgendaView; label: string; description: string }[] = [
  { id: "day", label: "Dia", description: "Um dia em uma linha do tempo com faixas para sobreposições" },
  { id: "week", label: "Semana", description: "Segunda a domingo com todos os atendimentos do período" },
  { id: "month", label: "Mês", description: "Visão mensal compacta: clique em um dia para abrir" },
  { id: "team", label: "Equipe", description: "Uma coluna por dentista ativo no dia selecionado" },
];

export function AgendaPage({ session, intent }: { session: Session; intent: PageIntent | null }) {
  const toast = useToast();
  const [prefs, setPrefs] = useState<AgendaPrefs>(() => loadAgendaPrefs());
  const [selectedDate, setSelectedDate] = useState<string>(() => spNow().date);
  const [reloadTick, setReloadTick] = useState(0);
  const [result, setResult] = useState<{ key: string; list: AgendaList } | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [now, setNow] = useState(() => spNow());

  const [apptRequest, setApptRequest] = useState<AppointmentModalRequest | null>(null);
  const [blockRequest, setBlockRequest] = useState<BlockModalRequest | null>(null);
  const [details, setDetails] = useState<Appointment | null>(null);
  const [whatsapp, setWhatsapp] = useState<Appointment | null>(null);
  const [statusFilter, setStatusFilter] = useState("");
  const [patientQuery, setPatientQuery] = useState("");
  const [onlyMissed, setOnlyMissed] = useState(false);

  const nonceRef = useRef(0);
  const requestSeqRef = useRef(0);
  const lastIntentRef = useRef(0);

  const effectiveDate = parseISODate(selectedDate) ? selectedDate : now.date;
  const view = prefs.view;
  const dentistFilter = view === "team" ? null : prefs.dentistId || null;
  const chairFilter = prefs.chairId || null;

  const range = useMemo(() => viewRange(view, effectiveDate), [view, effectiveDate]);
  const key = `${range.from}|${range.to}|${dentistFilter ?? ""}|${chairFilter ?? ""}`;
  const data = result?.key === key ? result.list : null;
  const meta: AgendaMeta | null = result?.list.meta ?? null;
  const activeMeta = data?.meta ?? meta;

  // Filtros de visualização: situação, busca por paciente (sem acento/caixa) e faltas recorrentes.
  const hasActiveFilters = Boolean(statusFilter || patientQuery.trim() || onlyMissed);
  const filteredData = useMemo(() => {
    if (!data) return null;
    const normalize = (value: string) =>
      value
        .normalize("NFD")
        .replace(/[\u0300-\u036f]/g, "")
        .toLowerCase()
        .trim();
    const q = normalize(patientQuery);
    const appointments = data.appointments.filter((a) => {
      if (statusFilter && a.status !== statusFilter) return false;
      if (onlyMissed && (a.missed_streak ?? 0) < 2) return false;
      if (q && !normalize(a.patient_name).includes(q)) return false;
      return true;
    });
    return appointments.length === data.appointments.length ? data : { ...data, appointments };
  }, [data, statusFilter, patientQuery, onlyMissed]);

  function clearFilters() {
    setStatusFilter("");
    setPatientQuery("");
    setOnlyMissed(false);
  }

  const permissions = session.user?.permissions ?? [];
  const canManage = activeMeta?.can_manage ?? permissions.includes("agenda.manage");
  const canWhatsapp = permissions.includes("whatsapp.use");

  // Persistência leve das preferências (visão e filtros).
  useEffect(() => {
    saveAgendaPrefs(prefs);
  }, [prefs]);

  // Relógio da linha "agora" (America/Sao_Paulo).
  useEffect(() => {
    const id = window.setInterval(() => setNow(spNow()), 30_000);
    return () => window.clearInterval(id);
  }, []);

  // Carrega a agenda do período sempre que visão/data/filtros mudam.
  useEffect(() => {
    const seq = ++requestSeqRef.current;
    setLoading(true);
    setError(null);
    api
      .agendaList({ from_date: range.from, to_date: range.to, dentist_id: dentistFilter, chair_id: chairFilter })
      .then((list) => {
        if (seq !== requestSeqRef.current) return;
        setResult({ key, list });
      })
      .catch((err) => {
        if (seq !== requestSeqRef.current) return;
        setError(errorMessage(err));
      })
      .finally(() => {
        if (seq === requestSeqRef.current) setLoading(false);
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, reloadTick]);

  const refresh = useCallback(() => setReloadTick((t) => t + 1), []);

  // Limpa filtros que apontam para dentista/cadeira que não estão mais ativos.
  useEffect(() => {
    if (!meta) return;
    if (prefs.dentistId && !meta.dentists.some((d) => d.id === prefs.dentistId)) {
      setPrefs((p) => ({ ...p, dentistId: "" }));
    }
    if (prefs.chairId && !meta.chairs.some((c) => c.id === prefs.chairId)) {
      setPrefs((p) => ({ ...p, chairId: "" }));
    }
  }, [meta, prefs.dentistId, prefs.chairId]);

  // Mantém o modal de detalhes sincronizado com a versão mais recente vinda do servidor.
  useEffect(() => {
    if (!details || !data) return;
    const fresh = data.appointments.find((a) => a.id === details.id);
    if (fresh && fresh !== details && (fresh.updated_at !== details.updated_at || fresh.has_conflict !== details.has_conflict)) {
      setDetails(fresh);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data]);

  function openNewAppointment(defaults?: {
    date?: string;
    minutes?: number;
    dentistId?: string | null;
    patient?: { id: string; name: string };
  }) {
    if (!canManage) return;
    const date = defaults?.date ?? effectiveDate;
    const minutes =
      defaults?.minutes ??
      (activeMeta
        ? suggestedStartMinutes(activeMeta.clinic_agenda, date, activeMeta.today, parseHHMM(activeMeta.server_time) ?? now.minutes)
        : 8 * 60);
    const dentistId = defaults?.dentistId ?? (view !== "team" ? prefs.dentistId || null : null);
    nonceRef.current += 1;
    setApptRequest({
      nonce: nonceRef.current,
      mode: "create",
      defaults: { date, startMin: minutes, dentistId, patient: defaults?.patient },
    });
  }

  function openEditAppointment(appt: Appointment) {
    setDetails(null);
    nonceRef.current += 1;
    setApptRequest({ nonce: nonceRef.current, mode: "edit", appointment: appt });
  }

  function openNewBlock(defaults?: { date?: string; minutes?: number; dentistId?: string | null }) {
    if (!canManage || !activeMeta) return;
    const date = defaults?.date ?? effectiveDate;
    const start =
      defaults?.minutes ??
      suggestedStartMinutes(activeMeta.clinic_agenda, date, activeMeta.today, parseHHMM(activeMeta.server_time) ?? now.minutes);
    const end = start + 60 <= DAY_MINUTES - 1 ? start + 60 : DAY_MINUTES - 1;
    const dentistId = defaults?.dentistId ?? (view === "team" ? null : prefs.dentistId || null);
    nonceRef.current += 1;
    setBlockRequest({ nonce: nonceRef.current, defaults: { date, startMin: start, endMin: Math.max(start + 5, end), dentistId } });
  }

  function openBlockModal(block: ScheduleBlock) {
    nonceRef.current += 1;
    setBlockRequest({ nonce: nonceRef.current, block });
  }

  // Ações rápidas via paleta de comandos ("Novo agendamento" / "Novo bloqueio").
  useEffect(() => {
    if (!intent || !data || !canManage) return;
    if (intent.nonce === lastIntentRef.current) return;
    lastIntentRef.current = intent.nonce;
    if (intent.action === "new") openNewAppointment();
    else if (intent.action === "new-block") openNewBlock();
    else if (intent.action.startsWith("new-appointment:")) {
      const patientId = intent.action.slice("new-appointment:".length).trim();
      if (patientId) {
        void api
          .patientGet(patientId)
          .then((p) =>
            openNewAppointment({
              patient: { id: p.id, name: (p.nome_social ?? "").trim() || p.nome_completo },
            }),
          )
          .catch((err) => toast.error(errorMessage(err)));
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [intent, data, canManage]);

  function handleAppointmentSaved(saved: SaveAppointmentResult, mode: "create" | "edit") {
    setApptRequest(null);
    if (saved.conflicts.length > 0) {
      toast.success(mode === "create" ? "Encaixe agendado — conflitos sinalizados na agenda." : "Encaixe atualizado — conflitos sinalizados na agenda.");
    } else {
      toast.success(mode === "create" ? "Consulta agendada." : "Agendamento atualizado.");
    }
    refresh();
  }

  async function handleMove(appt: Appointment, target: { date: string; minutes: number; dentistId: string }) {
    if (busyId) return;
    setBusyId(appt.id);
    try {
      const res = await api.appointmentSave({
        id: appt.id,
        patient_id: appt.patient_id,
        dentist_id: target.dentistId,
        chair_id: appt.chair_id,
        procedure_id: appt.procedure_id,
        procedure_label: appt.procedure_label ?? "",
        date: target.date,
        start_time: formatHHMM(target.minutes),
        duration_min: appt.duration_min,
        status: "",
        fit_in: appt.fit_in,
        notes: appt.notes ?? "",
      });
      toast.success(
        `Consulta reagendada para ${formatDateDisplay(target.date)} às ${formatHHMM(target.minutes)}${res.conflicts.length > 0 ? " (encaixe com conflitos)" : ""}.`,
      );
      refresh();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusyId(null);
    }
  }

  async function handleResize(appt: Appointment, durationMin: number) {
    if (busyId) return;
    setBusyId(appt.id);
    try {
      const sp = isoToSP(appt.start_at);
      await api.appointmentSave({
        id: appt.id,
        patient_id: appt.patient_id,
        dentist_id: appt.dentist_id,
        chair_id: appt.chair_id,
        procedure_id: appt.procedure_id,
        procedure_label: appt.procedure_label ?? "",
        date: sp?.date ?? "",
        start_time: sp?.time ?? "",
        duration_min: durationMin,
        status: "",
        fit_in: appt.fit_in,
        notes: appt.notes ?? "",
      });
      toast.success(`Duração alterada para ${durationMin} minutos.`);
      refresh();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusyId(null);
    }
  }

  function handleDetailsChanged(updated: Appointment) {
    setDetails(updated);
    setResult((prev) =>
      prev
        ? {
            ...prev,
            list: {
              ...prev.list,
              appointments: prev.list.appointments.map((a) => (a.id === updated.id ? updated : a)),
            },
          }
        : prev,
    );
    refresh();
  }

  function handleBlockSaved(_block: ScheduleBlock, mode: "create" | "edit") {
    setBlockRequest(null);
    toast.success(mode === "create" ? "Bloqueio criado." : "Bloqueio atualizado.");
    refresh();
  }

  function handleBlockDeleted() {
    setBlockRequest(null);
    toast.success("Bloqueio removido.");
    refresh();
  }

  // Carregamento inicial (sem metadados ainda).
  if (!result) {
    if (error && !loading) {
      return (
        <Callout tone="danger" title="Não foi possível carregar a agenda">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span>{error}</span>
            <Button variant="secondary" size="sm" onClick={refresh}>
              <RefreshCw className="size-3.5" aria-hidden="true" />
              Tentar novamente
            </Button>
          </div>
        </Callout>
      );
    }
    return (
      <div className="card">
        <LoadingBlock label="Carregando agenda..." />
      </div>
    );
  }

  const navTitle =
    view === "month" ? monthLabel(effectiveDate) : view === "week" ? weekRangeLabel(range.from, range.to) : dateLongLabel(effectiveDate);

  return (
    <div className="space-y-4">
      {/* Barra de ferramentas */}
      <div className="card px-4 py-3.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex min-w-0 flex-wrap items-center gap-1.5">
            <Button
              variant="secondary"
              size="sm"
              aria-label="Período anterior"
              title="Período anterior"
              onClick={() => setSelectedDate(shiftDate(view, effectiveDate, -1))}
            >
              <ChevronLeft className="size-4" aria-hidden="true" />
            </Button>
            <Button variant="secondary" size="sm" onClick={() => setSelectedDate(meta?.today ?? now.date)}>
              Hoje
            </Button>
            <Button
              variant="secondary"
              size="sm"
              aria-label="Próximo período"
              title="Próximo período"
              onClick={() => setSelectedDate(shiftDate(view, effectiveDate, 1))}
            >
              <ChevronRight className="size-4" aria-hidden="true" />
            </Button>
            <Input
              type="date"
              aria-label="Ir para a data"
              value={effectiveDate}
              onChange={(e) => {
                if (parseISODate(e.target.value)) setSelectedDate(e.target.value);
              }}
              className="w-[150px]"
            />
            <div className="ml-1 min-w-0">
              <div className="truncate text-[14px] font-semibold text-ink">{navTitle}</div>
              <div className="text-[11px] text-muted">
                {loading
                  ? "Atualizando..."
                  : `${filteredData?.appointments.length ?? 0} agendamento(s)${
                      hasActiveFilters ? ` de ${data?.appointments.length ?? 0}` : ""
                    } · ${data?.blocks.length ?? 0} bloqueio(s)`}
              </div>
            </div>
          </div>

          {canManage ? (
            <div className="flex flex-wrap items-center gap-2">
              <Button variant="secondary" size="sm" onClick={() => openNewBlock()} disabled={!activeMeta}>
                <Ban className="size-3.5" aria-hidden="true" />
                Bloquear horário
              </Button>
              <Button size="sm" onClick={() => openNewAppointment()} disabled={!activeMeta}>
                <CalendarPlus className="size-3.5" aria-hidden="true" />
                Novo agendamento
              </Button>
            </div>
          ) : null}
        </div>

        <div className="mt-3 flex flex-wrap items-center justify-between gap-3 border-t border-border pt-3">
          <div className="flex flex-wrap items-center gap-2">
            <SegmentedControl
              ariaLabel="Modo de visualização da agenda"
              size="sm"
              options={VIEW_OPTIONS}
              value={view}
              onChange={(next) => setPrefs((p) => ({ ...p, view: next }))}
            />
            <Select
              aria-label="Filtrar por dentista"
              title={view === "team" ? "Na visão Equipe todos os dentistas ativos aparecem em colunas" : "Filtrar por dentista"}
              value={view === "team" ? "" : prefs.dentistId}
              disabled={view === "team"}
              onChange={(e) => setPrefs((p) => ({ ...p, dentistId: e.target.value }))}
              className="w-[170px]"
            >
              <option value="">Todos os dentistas</option>
              {meta?.dentists.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.nome}
                </option>
              ))}
            </Select>
            <Select
              aria-label="Filtrar por cadeira"
              title="Filtrar por cadeira"
              value={prefs.chairId}
              onChange={(e) => setPrefs((p) => ({ ...p, chairId: e.target.value }))}
              className="w-[160px]"
            >
              <option value="">Todas as cadeiras</option>
              {meta?.chairs.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </Select>
            <Button
              variant="ghost"
              size="sm"
              aria-label="Atualizar agenda"
              title="Atualizar agenda"
              onClick={refresh}
              disabled={loading}
            >
              <RefreshCw className={cn("size-3.5", loading && "animate-spin")} aria-hidden="true" />
            </Button>
          </div>

          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-muted" aria-label="Legenda de situação">
            {APPOINTMENT_STATUSES.map((status) => (
              <span key={status} className="inline-flex items-center gap-1">
                <span className={cn("size-1.5 rounded-full", statusDotClass(status))} aria-hidden="true" />
                {statusLabel(status)}
              </span>
            ))}
          </div>
        </div>

        <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-border pt-3">
          <Input
            type="search"
            aria-label="Buscar paciente na agenda"
            placeholder="Buscar paciente pelo nome..."
            value={patientQuery}
            onChange={(e) => setPatientQuery(e.target.value)}
            className="w-[220px]"
          />
          <Select
            aria-label="Filtrar por situação"
            title="Filtrar por situação"
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            className="w-[170px]"
          >
            <option value="">Todas as situações</option>
            {APPOINTMENT_STATUSES.map((status) => (
              <option key={status} value={status}>
                {statusLabel(status)}
              </option>
            ))}
          </Select>
          <Checkbox
            checked={onlyMissed}
            onChange={setOnlyMissed}
            label={<span className="text-[12px]">Só com 2+ faltas consecutivas</span>}
          />
          {hasActiveFilters ? (
            <Button variant="ghost" size="sm" onClick={clearFilters}>
              Limpar filtros
            </Button>
          ) : null}
        </div>
      </div>

      {error ? (
        <Callout tone="danger" title="Não foi possível atualizar a agenda">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span>{error}</span>
            <Button variant="secondary" size="sm" onClick={refresh}>
              <RefreshCw className="size-3.5" aria-hidden="true" />
              Tentar novamente
            </Button>
          </div>
        </Callout>
      ) : null}

      {/* Grade / estados */}
      {data ? (
        <>
          {data.appointments.length === 0 && data.blocks.length === 0 && canManage && view !== "month" ? (
            <div className="card flex flex-wrap items-center justify-between gap-3 border-dashed px-4 py-3">
              <p className="text-[12.5px] text-muted">
                Nenhum atendimento neste período. Clique em um horário vazio da grade para agendar ou use “Novo agendamento”.
              </p>
              <Button size="sm" variant="secondary" onClick={() => openNewAppointment()}>
                <CalendarPlus className="size-3.5" aria-hidden="true" />
                Agendar neste dia
              </Button>
            </div>
          ) : null}
          {hasActiveFilters && filteredData && filteredData.appointments.length === 0 && data.appointments.length > 0 ? (
            <div className="card flex flex-wrap items-center justify-between gap-3 border-dashed px-4 py-3">
              <p className="text-[12.5px] text-muted">Nenhum agendamento corresponde aos filtros aplicados.</p>
              <Button variant="secondary" size="sm" onClick={clearFilters}>
                Limpar filtros
              </Button>
            </div>
          ) : null}
          <AgendaGrid
            view={view}
            selectedDate={effectiveDate}
            list={filteredData ?? data}
            chairFilterId={chairFilter}
            canManage={canManage}
            busyId={busyId}
            nowDate={now.date}
            nowMinutes={now.minutes}
            onOpenAppointment={(appt) => setDetails(appt)}
            onOpenBlock={openBlockModal}
            onCreateAt={(slot) => openNewAppointment({ date: slot.date, minutes: slot.minutes, dentistId: slot.dentistId })}
            onMoveAppointment={(appt, target) => void handleMove(appt, target)}
            onResizeAppointment={(appt, duration) => void handleResize(appt, duration)}
            onSelectDay={(date) => {
              setSelectedDate(date);
              setPrefs((p) => ({ ...p, view: "day" }));
            }}
            onCreateDay={(date) => openNewAppointment({ date })}
          />
          <p className="text-[11px] leading-relaxed text-muted">
            Dica: arraste um card para outro horário (ou para a coluna de outro dentista na visão Equipe) e use a alça inferior para alterar
            a duração. Encaixes sobrepostos aparecem lado a lado; conflitos e bloqueios são validados pelo backend.
          </p>
        </>
      ) : loading ? (
        <div className="card">
          <LoadingBlock label="Carregando agenda..." />
        </div>
      ) : null}

      {/* Modais */}
      <AppointmentModal
        open={apptRequest !== null}
        request={apptRequest}
        meta={activeMeta}
        onClose={() => setApptRequest(null)}
        onSaved={handleAppointmentSaved}
      />
      <AppointmentDetailsModal
        appointment={details}
        meta={activeMeta}
        canManage={canManage}
        canWhatsapp={canWhatsapp}
        onClose={() => setDetails(null)}
        onChanged={handleDetailsChanged}
        onEdit={openEditAppointment}
        onWhatsapp={(appt) => {
          setDetails(null);
          setWhatsapp(appt);
        }}
      />
      <BlockModal
        open={blockRequest !== null}
        request={blockRequest}
        meta={activeMeta}
        onClose={() => setBlockRequest(null)}
        onSaved={handleBlockSaved}
        onDeleted={handleBlockDeleted}
      />
      <WhatsappModal
        appointment={whatsapp}
        clinicName={session.clinic_name ?? ""}
        onClose={() => setWhatsapp(null)}
        onUpdated={refresh}
      />
    </div>
  );
}
