import { useEffect, useMemo, useState, type FormEvent } from "react";
import { AlertTriangle, CalendarPlus, Search, UserRound, X } from "lucide-react";
import { Badge, Button, Callout, Checkbox, Field, Input, LoadingBlock, Modal, Select, Textarea } from "../../components/ui";
import { api, errorMessage, IpcError } from "../../lib/ipc";
import { formatPhone, WEEKDAY_SHORT } from "../../lib/format";
import { formatHHMM, isoToSP, parseHHMM, statusLabel, suggestedStartMinutes, weekdayOf } from "../../lib/agenda";
import type { AgendaMeta, Appointment, PatientSummary, SaveAppointmentResult } from "../../lib/types";
import type { AppointmentModalRequest } from "./agendaUi";

const FORM_ID = "appointment-form";

interface SelectedPatient {
  id: string;
  name: string;
}

export interface AppointmentModalProps {
  open: boolean;
  request: AppointmentModalRequest | null;
  meta: AgendaMeta | null;
  onClose: () => void;
  onSaved: (result: SaveAppointmentResult, mode: "create" | "edit") => void;
}

export function AppointmentModal({ open, request, meta, onClose, onSaved }: AppointmentModalProps) {
  const mode = request?.mode ?? "create";

  const [patient, setPatient] = useState<SelectedPatient | null>(null);
  const [patientQuery, setPatientQuery] = useState("");
  const [results, setResults] = useState<PatientSummary[]>([]);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);

  const [dentistId, setDentistId] = useState("");
  const [chairId, setChairId] = useState("");
  const [procedureId, setProcedureId] = useState("");
  const [procedureLabel, setProcedureLabel] = useState("");
  const [date, setDate] = useState("");
  const [startTime, setStartTime] = useState("08:00");
  const [duration, setDuration] = useState("30");
  const [status, setStatus] = useState("AGENDADO");
  const [fitIn, setFitIn] = useState(false);
  const [notes, setNotes] = useState("");

  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [conflict, setConflict] = useState<{ message: string } | null>(null);

  // (Re)inicializa o formulário quando a solicitação de abertura muda.
  useEffect(() => {
    if (!open || !request) return;
    setFormError(null);
    setConflict(null);
    setSaving(false);
    setSearchError(null);
    setResults([]);
    setSearching(false);

    const appt: Appointment | undefined = request.appointment;
    if (request.mode === "edit" && appt) {
      const sp = isoToSP(appt.start_at) ?? { date: "", time: "" };
      setPatient({ id: appt.patient_id, name: appt.patient_name });
      setPatientQuery(appt.patient_name);
      setDentistId(appt.dentist_id);
      setChairId(appt.chair_id ?? "");
      setProcedureId(appt.procedure_id ?? "");
      setProcedureLabel(appt.procedure_label ?? "");
      setDate(sp.date);
      setStartTime(sp.time);
      setDuration(String(appt.duration_min));
      setStatus(appt.status);
      setFitIn(appt.fit_in);
      setNotes(appt.notes ?? "");
      return;
    }

    const agenda = meta?.clinic_agenda;
    const slot = agenda?.slot_minutes ?? 30;
    const targetDate = request.defaults?.date ?? meta?.today ?? "";
    let start = request.defaults?.startMin;
    if (start === undefined) {
      start = agenda
        ? suggestedStartMinutes(agenda, targetDate, meta?.today ?? targetDate, parseHHMM(meta?.server_time ?? "") ?? 8 * 60)
        : 8 * 60;
    }
    const presetPatient = request.defaults?.patient;
    setPatient(presetPatient ? { id: presetPatient.id, name: presetPatient.name } : null);
    setPatientQuery(presetPatient ? presetPatient.name : "");
    setDentistId(request.defaults?.dentistId ?? "");
    setChairId("");
    setProcedureId("");
    setProcedureLabel("");
    setDate(targetDate);
    setStartTime(formatHHMM(start ?? 8 * 60));
    setDuration(String(slot));
    setStatus("AGENDADO");
    setFitIn(false);
    setNotes("");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, request]);

  // Qualquer alteração no formulário invalida avisos de erro/conflito da tentativa anterior.
  useEffect(() => {
    setConflict(null);
    setFormError(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [patient, dentistId, chairId, procedureId, date, startTime, duration, fitIn]);

  // Busca de pacientes ativos com atraso (debounce).
  useEffect(() => {
    if (!open) return;
    const q = patientQuery.trim();
    if (patient || q.length < 2) {
      setResults([]);
      setSearching(false);
      setSearchError(null);
      return;
    }
    let cancelled = false;
    setSearching(true);
    const timer = window.setTimeout(() => {
      api
        .patientsList({ query: q, status: "active" })
        .then((res) => {
          if (cancelled) return;
          setResults(res.items.slice(0, 8));
          setSearchError(null);
        })
        .catch((err) => {
          if (cancelled) return;
          setResults([]);
          setSearchError(errorMessage(err));
        })
        .finally(() => {
          if (!cancelled) setSearching(false);
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open, patientQuery, patient]);

  const procedureGroups = useMemo(() => {
    const map = new Map<string, { id: string; name: string; default_duration_min: number }[]>();
    for (const proc of meta?.procedures ?? []) {
      const list = map.get(proc.category) ?? [];
      list.push(proc);
      map.set(proc.category, list);
    }
    return Array.from(map.entries());
  }, [meta]);

  const dentists = meta?.dentists ?? [];
  const chairs = meta?.chairs ?? [];

  function handlePatientQuery(value: string) {
    setPatientQuery(value);
    if (patient && value !== patient.name) setPatient(null);
    setFormError(null);
  }

  function choosePatient(item: PatientSummary) {
    setPatient({ id: item.id, name: item.nome_completo });
    setPatientQuery(item.nome_completo);
    setResults([]);
    setFormError(null);
  }

  function chooseProcedure(value: string) {
    setProcedureId(value);
    const proc = meta?.procedures.find((p) => p.id === value);
    if (proc) {
      setDuration(String(proc.default_duration_min));
      setProcedureLabel(proc.name);
    }
  }

  async function submit(forceFitIn: boolean) {
    if (saving) return;
    setFormError(null);
    setConflict(null);

    if (!patient) {
      setFormError("Selecione um paciente ativo para o agendamento.");
      return;
    }
    if (!dentistId) {
      setFormError("Selecione o dentista responsável.");
      return;
    }
    if (!date) {
      setFormError("Informe a data do agendamento.");
      return;
    }
    if (!startTime) {
      setFormError("Informe o horário de início.");
      return;
    }
    const durationNum = Number(duration);
    if (!Number.isFinite(durationNum) || !Number.isInteger(durationNum) || durationNum < 5 || durationNum > 600 || durationNum % 5 !== 0) {
      setFormError("Duração inválida: informe um múltiplo de 5 minutos entre 5 e 600.");
      return;
    }

    const payload = {
      id: mode === "edit" ? request?.appointment?.id ?? null : null,
      patient_id: patient.id,
      dentist_id: dentistId,
      chair_id: chairId || null,
      procedure_id: procedureId || null,
      procedure_label: procedureLabel.trim(),
      date,
      start_time: startTime,
      duration_min: durationNum,
      status: mode === "create" ? status : "",
      fit_in: forceFitIn ? true : fitIn,
      notes: notes.trim(),
    };

    setSaving(true);
    try {
      const saved = await api.appointmentSave(payload);
      onSaved(saved, mode);
    } catch (err) {
      if (err instanceof IpcError && err.code === "CONFLICT") {
        const canForce = err.message.toLowerCase().includes("encaixe");
        if (canForce && !forceFitIn) {
          setConflict({ message: err.message });
        } else {
          setFormError(err.message);
        }
      } else {
        setFormError(errorMessage(err));
      }
    } finally {
      setSaving(false);
    }
  }

  function handleSubmit(e: FormEvent) {
    e.preventDefault();
    void submit(false);
  }

  const weekday = date ? weekdayOf(date) : -1;
  const title = mode === "edit" ? "Editar agendamento" : "Novo agendamento";
  const description =
    mode === "edit"
      ? "Altere horário, profissional, cadeira ou procedimento. A situação é alterada pelos detalhes da consulta."
      : "Escolha o paciente, o profissional e o horário. O backend valida conflitos, expediente e bloqueios.";

  const footer = (
    <>
      <Button variant="secondary" onClick={onClose} disabled={saving}>
        Cancelar
      </Button>
      <Button type="submit" form={FORM_ID} loading={saving} disabled={!meta}>
        {mode === "edit" ? "Salvar alterações" : "Agendar consulta"}
      </Button>
    </>
  );

  return (
    <Modal open={open} onClose={saving ? () => undefined : onClose} title={title} description={description} size="lg" footer={footer}>
      {!meta ? (
        <LoadingBlock label="Carregando dados da agenda..." />
      ) : (
        <form id={FORM_ID} onSubmit={handleSubmit} className="space-y-4" noValidate>
          {formError ? (
            <Callout tone="danger" title="Não foi possível salvar o agendamento">
              {formError}
            </Callout>
          ) : null}

          {conflict ? (
            <Callout tone="warning" title="Conflito de horário">
              <div className="space-y-2">
                <p>{conflict.message}</p>
                <Button
                  size="sm"
                  loading={saving}
                  onClick={() => {
                    setFitIn(true);
                    void submit(true);
                  }}
                >
                  <AlertTriangle className="size-3.5" aria-hidden="true" />
                  Salvar como encaixe
                </Button>
              </div>
            </Callout>
          ) : null}

          {/* Paciente */}
          <div className="space-y-2">
            <Field label="Paciente" htmlFor="apptPatient" hint="Digite ao menos 2 letras do nome, CPF ou telefone e selecione o paciente ativo.">
              <Input
                id="apptPatient"
                autoComplete="off"
                leading={<Search className="size-4" aria-hidden="true" />}
                trailing={
                  patient ? (
                    <button
                      type="button"
                      aria-label="Limpar paciente selecionado"
                      title="Trocar de paciente"
                      className="flex size-8 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface-2 hover:text-ink"
                      onClick={() => {
                        setPatient(null);
                        setPatientQuery("");
                        setResults([]);
                      }}
                    >
                      <X className="size-4" aria-hidden="true" />
                    </button>
                  ) : undefined
                }
                value={patientQuery}
                placeholder="Nome, CPF ou telefone do paciente"
                maxLength={120}
                onChange={(e) => handlePatientQuery(e.target.value)}
              />
            </Field>

            {patient ? (
              <div className="flex items-center gap-2 rounded-xl border border-primary/25 bg-primary-50 px-3 py-2 text-[13px] text-primary-600">
                <UserRound className="size-4 shrink-0" aria-hidden="true" />
                <span className="min-w-0 flex-1 truncate font-medium">{patient.name}</span>
                <span className="text-[11px] font-semibold uppercase tracking-wide">Selecionado</span>
              </div>
            ) : null}

            {!patient && patientQuery.trim().length >= 2 ? (
              <div className="overflow-hidden rounded-xl border border-border bg-surface">
                {searching ? (
                  <div className="px-3 py-2.5 text-[12.5px] text-muted">Buscando pacientes...</div>
                ) : searchError ? (
                  <div className="px-3 py-2.5 text-[12.5px] text-danger">{searchError}</div>
                ) : results.length === 0 ? (
                  <div className="px-3 py-2.5 text-[12.5px] text-muted">
                    Nenhum paciente ativo encontrado. Cadastre o paciente em Pacientes ou verifique a busca.
                  </div>
                ) : (
                  <ul className="max-h-52 divide-y divide-border overflow-y-auto" role="listbox" aria-label="Pacientes encontrados">
                    {results.map((item) => (
                      <li key={item.id}>
                        <button
                          type="button"
                          role="option"
                          aria-selected={false}
                          onClick={() => choosePatient(item)}
                          className="flex w-full items-center gap-2 px-3 py-2 text-left transition-colors hover:bg-surface-2"
                        >
                          <span className="min-w-0 flex-1">
                            <span className="block truncate text-[13px] font-medium text-ink">{item.nome_completo}</span>
                            <span className="block truncate text-[11.5px] text-muted">
                              {item.telefone || item.whatsapp ? formatPhone(item.whatsapp || item.telefone) : "Sem telefone"}
                              {item.data_nascimento ? ` · Nasc. ${item.data_nascimento.split("-").reverse().join("/")}` : ""}
                            </span>
                          </span>
                          {item.critical_alert_count > 0 ? <Badge tone="danger">Alerta crítico</Badge> : null}
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            ) : null}
          </div>

          {/* Profissional, cadeira e procedimento */}
          <div className="grid gap-4 sm:grid-cols-3">
            <Field label="Dentista" htmlFor="apptDentist">
              <Select id="apptDentist" value={dentistId} onChange={(e) => setDentistId(e.target.value)}>
                <option value="">Selecione...</option>
                {dentists.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.nome}
                    {d.especialidade ? ` — ${d.especialidade}` : ""}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Cadeira" htmlFor="apptChair">
              <Select id="apptChair" value={chairId} onChange={(e) => setChairId(e.target.value)}>
                <option value="">Sem cadeira definida</option>
                {chairs.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Procedimento" htmlFor="apptProcedure">
              <Select id="apptProcedure" value={procedureId} onChange={(e) => chooseProcedure(e.target.value)}>
                <option value="">Sem procedimento</option>
                {procedureGroups.map(([category, list]) => (
                  <optgroup key={category} label={category}>
                    {list.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name} ({p.default_duration_min} min)
                      </option>
                    ))}
                  </optgroup>
                ))}
              </Select>
            </Field>
          </div>

          <Field label="Descrição na agenda" htmlFor="apptLabel" hint="Texto exibido no card. Se vazio, usa o nome do procedimento selecionado.">
            <Input
              id="apptLabel"
              value={procedureLabel}
              maxLength={160}
              placeholder="Ex.: Limpeza, Avaliação inicial, Retorno..."
              onChange={(e) => setProcedureLabel(e.target.value)}
            />
          </Field>

          {/* Data, hora, duração e status */}
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <Field
              label="Data"
              htmlFor="apptDate"
              hint={weekday >= 0 ? `${WEEKDAY_SHORT[weekday]} — fuso America/Sao_Paulo` : undefined}
            >
              <Input id="apptDate" type="date" value={date} onChange={(e) => setDate(e.target.value)} />
            </Field>
            <Field label="Início" htmlFor="apptTime">
              <Input id="apptTime" type="time" step={300} value={startTime} onChange={(e) => setStartTime(e.target.value)} />
            </Field>
            <Field label="Duração (min)" htmlFor="apptDuration" hint="Múltiplo de 5, entre 5 e 600.">
              <Input
                id="apptDuration"
                type="number"
                inputMode="numeric"
                min={5}
                max={600}
                step={5}
                value={duration}
                onChange={(e) => setDuration(e.target.value)}
              />
            </Field>
            {mode === "create" ? (
              <Field label="Situação inicial" htmlFor="apptStatus">
                <Select id="apptStatus" value={status} onChange={(e) => setStatus(e.target.value)}>
                  <option value="AGENDADO">Agendado</option>
                  <option value="CONFIRMADO">Confirmado</option>
                  <option value="AGUARDANDO">Aguardando</option>
                </Select>
              </Field>
            ) : (
              <Field label="Situação atual" htmlFor="apptStatusReadonly" hint="Altere pelos detalhes da consulta.">
                <Input id="apptStatusReadonly" value={statusLabel(request?.appointment?.status ?? "")} readOnly disabled />
              </Field>
            )}
          </div>

          <Checkbox
            checked={fitIn}
            onChange={(checked) => {
              setFitIn(checked);
              if (checked) setConflict(null);
            }}
            label={
              <span>
                <span className="font-medium text-ink">Encaixe</span>
                <span className="block text-[12px] text-muted">
                  Permite sobrepor a agenda do dentista/cadeira e horários fora do expediente ou no intervalo. Bloqueios e
                  choque com outra consulta do mesmo paciente continuam impedidos.
                </span>
              </span>
            }
            className="rounded-xl border border-border bg-surface-2/50 px-3 py-2.5"
          />

          <Field label="Observações" htmlFor="apptNotes" hint="Administrativas, até 500 caracteres. Não use para prontuário clínico.">
            <Textarea id="apptNotes" rows={2} maxLength={500} value={notes} onChange={(e) => setNotes(e.target.value)} />
          </Field>

          <div className="flex items-start gap-2 rounded-xl border border-border bg-surface-2/50 px-3 py-2 text-[11.5px] leading-relaxed text-muted">
            <CalendarPlus className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            <span>
              Horários são interpretados em America/Sao_Paulo e gravados em UTC. Conflitos de dentista, cadeira, paciente, bloqueios e
              expediente são calculados pelo backend a cada salvamento.
            </span>
          </div>
        </form>
      )}
    </Modal>
  );
}
