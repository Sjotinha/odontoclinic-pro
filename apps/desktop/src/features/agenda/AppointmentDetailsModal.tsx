import { useCallback, useEffect, useState, type ReactNode } from "react";
import { AlertTriangle, History, MessageCircle, Pencil } from "lucide-react";
import { Badge, Button, Callout, Modal, Textarea } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatDateTimeBR, formatPhone } from "../../lib/format";
import {
  dateLongLabel,
  formatHHMM,
  isoToSP,
  statusActions,
  statusFinal,
  statusLabel,
  statusTone,
} from "../../lib/agenda";
import type { AgendaMeta, Appointment, AppointmentHistory, AppointmentStatus } from "../../lib/types";

export interface AppointmentDetailsModalProps {
  appointment: Appointment | null;
  meta: AgendaMeta | null;
  canManage: boolean;
  canWhatsapp: boolean;
  onClose: () => void;
  onChanged: (appt: Appointment) => void;
  onEdit: (appt: Appointment) => void;
  onWhatsapp: (appt: Appointment) => void;
}

function Info({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0">
      <div className="text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">{label}</div>
      <div className="mt-0.5 text-[13px] font-medium text-ink">{children}</div>
    </div>
  );
}

export function AppointmentDetailsModal({
  appointment,
  meta,
  canManage,
  canWhatsapp,
  onClose,
  onChanged,
  onEdit,
  onWhatsapp,
}: AppointmentDetailsModalProps) {
  const toast = useToast();
  const apptId = appointment?.id ?? null;

  const [history, setHistory] = useState<AppointmentHistory[]>([]);
  const [historyLoading, setHistoryLoading] = useState(false);
  const [historyError, setHistoryError] = useState<string | null>(null);
  const [busyStatus, setBusyStatus] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [cancelMode, setCancelMode] = useState(false);
  const [cancelReason, setCancelReason] = useState("");

  const loadHistory = useCallback(async (id: string) => {
    setHistoryLoading(true);
    setHistoryError(null);
    try {
      const list = await api.appointmentHistoryList(id);
      setHistory(list);
    } catch (err) {
      setHistoryError(errorMessage(err));
    } finally {
      setHistoryLoading(false);
    }
  }, []);

  useEffect(() => {
    setActionError(null);
    setBusyStatus(null);
    setCancelMode(false);
    setCancelReason("");
    setHistory([]);
    if (!apptId) return;
    void loadHistory(apptId);
  }, [apptId, loadHistory]);

  async function changeStatus(status: AppointmentStatus, reason: string) {
    if (!appointment || busyStatus) return;
    setBusyStatus(status);
    setActionError(null);
    try {
      const updated = await api.appointmentSetStatus({ id: appointment.id, status, reason });
      onChanged(updated);
      setCancelMode(false);
      setCancelReason("");
      if (status === "CANCELADO") toast.success("Consulta cancelada.");
      else if (status === "CONCLUIDO") toast.success("Atendimento concluído.");
      else toast.success(`Situação alterada para ${statusLabel(status)}.`);
      void loadHistory(appointment.id);
    } catch (err) {
      const message = errorMessage(err);
      setActionError(message);
      toast.error(message);
    } finally {
      setBusyStatus(null);
    }
  }

  const open = appointment !== null;
  const sp = appointment ? isoToSP(appointment.start_at) : null;
  const contact = appointment ? appointment.patient_whatsapp || appointment.patient_phone : null;
  const when = sp && appointment ? `${dateLongLabel(sp.date)} · ${formatHHMM(sp.minutes)}–${formatHHMM(sp.minutes + appointment.duration_min)}` : "";
  const actions = appointment && canManage && !cancelMode ? statusActions(appointment.status) : [];
  const finalStatus = appointment ? statusFinal(appointment.status) : false;

  const footer = appointment ? (
    <div className="flex w-full flex-wrap items-center justify-between gap-2">
      <div className="flex flex-wrap items-center gap-2">
        {canWhatsapp && contact ? (
          <Button variant="secondary" size="sm" onClick={() => onWhatsapp(appointment)}>
            <MessageCircle className="size-3.5" aria-hidden="true" />
            WhatsApp
          </Button>
        ) : null}
        {canManage && !finalStatus ? (
          <Button variant="secondary" size="sm" onClick={() => onEdit(appointment)} disabled={busyStatus !== null}>
            <Pencil className="size-3.5" aria-hidden="true" />
            Editar
          </Button>
        ) : null}
      </div>
      <Button variant="secondary" size="sm" onClick={onClose}>
        Fechar
      </Button>
    </div>
  ) : undefined;

  return (
    <Modal open={open} onClose={onClose} title={appointment?.patient_name ?? "Consulta"} description={when} size="lg" footer={footer}>
      {appointment ? (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center gap-2">
            <Badge tone={statusTone(appointment.status)}>{statusLabel(appointment.status)}</Badge>
            {appointment.fit_in ? <Badge tone="accent">Encaixe</Badge> : null}
            {appointment.has_conflict ? (
              <Badge tone="danger">
                <AlertTriangle className="size-3" aria-hidden="true" />
                Conflito de horário
              </Badge>
            ) : null}
            {appointment.patient_critical_alerts > 0 ? (
              <Badge tone="danger">{appointment.patient_critical_alerts} alerta(s) crítico(s)</Badge>
            ) : appointment.patient_alert_count > 0 ? (
              <Badge tone="warning">{appointment.patient_alert_count} alerta(s) clínico(s)</Badge>
            ) : null}
          </div>

          {appointment.has_conflict ? (
            <Callout tone="warning" title="Este horário está sinalizado com conflito">
              Sobreposição com outra consulta, bloqueio de agenda ou horário fora do expediente/intervalo. Verifique a grade antes do
              atendimento.
            </Callout>
          ) : null}

          <div className="grid gap-4 rounded-2xl border border-border bg-surface-2/40 p-4 sm:grid-cols-2">
            <Info label="Dentista">
              <span className="inline-flex items-center gap-2">
                <span className="size-2.5 shrink-0 rounded-full" style={{ background: appointment.dentist_color }} aria-hidden="true" />
                {appointment.dentist_name}
              </span>
            </Info>
            <Info label="Cadeira">{appointment.chair_name ?? "Não definida"}</Info>
            <Info label="Procedimento">{appointment.procedure_label || "Não informado"}</Info>
            <Info label="Duração">{appointment.duration_min} minutos</Info>
            <Info label="Contato">{contact ? formatPhone(contact) : "Sem telefone/WhatsApp cadastrado"}</Info>
            <Info label="Situação">
              {statusLabel(appointment.status)}
              {appointment.fit_in ? " · encaixe" : ""}
            </Info>
          </div>

          {appointment.notes?.trim() ? (
            <div className="rounded-2xl border border-border bg-surface px-4 py-3">
              <div className="text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">Observações</div>
              <p className="mt-1 whitespace-pre-wrap text-[13px] leading-relaxed text-ink-soft">{appointment.notes}</p>
            </div>
          ) : null}

          {appointment.cancel_reason ? (
            <Callout tone="danger" title="Motivo do cancelamento">
              {appointment.cancel_reason}
            </Callout>
          ) : null}

          {actionError ? (
            <Callout tone="danger" title="Não foi possível alterar a situação">
              {actionError}
            </Callout>
          ) : null}

          {actions.length > 0 ? (
            <div>
              <div className="mb-2 text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">Alterar situação</div>
              <div className="flex flex-wrap gap-2">
                {actions.map((action) => (
                  <Button
                    key={action.to}
                    size="sm"
                    variant={action.to === "CANCELADO" ? "secondary" : action.to === "CONCLUIDO" || action.to === "CONFIRMADO" ? "primary" : "secondary"}
                    loading={busyStatus === action.to}
                    disabled={busyStatus !== null}
                    className={action.to === "CANCELADO" ? "text-danger" : undefined}
                    onClick={() => {
                      if (action.to === "CANCELADO") {
                        setCancelMode(true);
                        setActionError(null);
                      } else {
                        void changeStatus(action.to, "");
                      }
                    }}
                  >
                    {action.label}
                  </Button>
                ))}
              </div>
            </div>
          ) : canManage && finalStatus ? (
            <p className="text-[12px] text-muted">
              {appointment.status === "CONCLUIDO"
                ? "Atendimento concluído: não pode ser editado nem ter a situação alterada."
                : "Consulta cancelada: não pode ser editada nem ter a situação alterada."}
            </p>
          ) : null}

          {cancelMode ? (
            <div className="space-y-2 rounded-2xl border border-danger-border bg-danger-50 p-3.5">
              <label htmlFor="cancelReason" className="text-[13px] font-semibold text-ink">
                Cancelar consulta
              </label>
              <Textarea
                id="cancelReason"
                rows={2}
                maxLength={300}
                invalid
                placeholder="Motivo do cancelamento (opcional, até 300 caracteres)"
                value={cancelReason}
                onChange={(e) => setCancelReason(e.target.value)}
              />
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  variant="danger"
                  size="sm"
                  loading={busyStatus === "CANCELADO"}
                  disabled={busyStatus !== null}
                  onClick={() => void changeStatus("CANCELADO", cancelReason.trim())}
                >
                  Confirmar cancelamento
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  disabled={busyStatus !== null}
                  onClick={() => {
                    setCancelMode(false);
                    setCancelReason("");
                  }}
                >
                  Voltar
                </Button>
              </div>
            </div>
          ) : null}

          <div>
            <div className="mb-2 flex items-center gap-1.5 text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">
              <History className="size-3.5" aria-hidden="true" />
              Histórico
            </div>
            {historyLoading ? (
              <p className="text-[12.5px] text-muted">Carregando histórico...</p>
            ) : historyError ? (
              <p className="text-[12.5px] text-danger">{historyError}</p>
            ) : history.length === 0 ? (
              <p className="text-[12.5px] text-muted">Sem registros de histórico.</p>
            ) : (
              <ol className="space-y-1.5">
                {history.map((item) => (
                  <li key={item.id} className="rounded-xl border border-border bg-surface-2/50 px-3 py-2">
                    <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-0.5">
                      <span className="text-[12.5px] font-medium text-ink-soft">{item.summary}</span>
                      <span className="shrink-0 text-[11px] text-muted">{formatDateTimeBR(item.created_at)}</span>
                    </div>
                    {item.changed_by_name ? <div className="text-[11px] text-muted">por {item.changed_by_name}</div> : null}
                  </li>
                ))}
              </ol>
            )}
          </div>

          {meta ? (
            <p className="text-[11px] leading-relaxed text-muted">
              Fuso de exibição: America/Sao_Paulo. Horários armazenados em UTC e convertidos pelo backend.
            </p>
          ) : null}
        </div>
      ) : null}
    </Modal>
  );
}
