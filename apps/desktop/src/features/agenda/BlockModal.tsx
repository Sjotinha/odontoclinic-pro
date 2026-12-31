import { useEffect, useState, type FormEvent } from "react";
import { Ban } from "lucide-react";
import { Button, Callout, Field, Input, LoadingBlock, Modal, Select, Textarea } from "../../components/ui";
import { api, errorMessage } from "../../lib/ipc";
import { formatHHMM, parseHHMM } from "../../lib/agenda";
import type { AgendaMeta, ScheduleBlock } from "../../lib/types";
import type { BlockModalRequest } from "./agendaUi";

const FORM_ID = "block-form";

export interface BlockModalProps {
  open: boolean;
  request: BlockModalRequest | null;
  meta: AgendaMeta | null;
  onClose: () => void;
  onSaved: (block: ScheduleBlock, mode: "create" | "edit") => void;
  onDeleted: (id: string) => void;
}

export function BlockModal({ open, request, meta, onClose, onSaved, onDeleted }: BlockModalProps) {
  const editing = Boolean(request?.block);

  const [title, setTitle] = useState("");
  const [dentistId, setDentistId] = useState("");
  const [chairId, setChairId] = useState("");
  const [startDate, setStartDate] = useState("");
  const [startTime, setStartTime] = useState("08:00");
  const [endDate, setEndDate] = useState("");
  const [endTime, setEndTime] = useState("09:00");
  const [notes, setNotes] = useState("");

  const [saving, setSaving] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);

  useEffect(() => {
    if (!open || !request) return;
    setError(null);
    setSaving(false);
    setDeleting(false);
    setConfirmDelete(false);
    const block = request.block;
    if (block) {
      setTitle(block.title);
      setDentistId(block.dentist_id ?? "");
      setChairId(block.chair_id ?? "");
      setStartDate(block.start_date);
      setStartTime(block.start_time);
      setEndDate(block.end_date || block.start_date);
      setEndTime(block.end_time);
      setNotes(block.notes ?? "");
      return;
    }
    const d = request.defaults;
    const start = d?.startMin ?? 8 * 60;
    let end = d?.endMin ?? start + 60;
    if (end <= start) end = start + 60;
    setTitle("");
    setDentistId(d?.dentistId ?? "");
    setChairId("");
    setStartDate(d?.date ?? meta?.today ?? "");
    setStartTime(formatHHMM(start));
    setEndDate(d?.date ?? meta?.today ?? "");
    setEndTime(formatHHMM(end));
    setNotes("");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, request]);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (saving || deleting) return;
    setError(null);
    if (!title.trim()) {
      setError("Informe um título para o bloqueio.");
      return;
    }
    if (!startDate || !endDate) {
      setError("Informe as datas de início e término do bloqueio.");
      return;
    }
    const startMin = parseHHMM(startTime);
    const endMin = parseHHMM(endTime);
    if (startMin === null || endMin === null) {
      setError("Informe horários válidos para início e término.");
      return;
    }
    if (`${endDate}T${endTime}` <= `${startDate}T${startTime}`) {
      setError("O término do bloqueio deve ser posterior ao início.");
      return;
    }
    const payload = {
      id: request?.block?.id ?? null,
      dentist_id: dentistId || null,
      chair_id: chairId || null,
      title: title.trim(),
      start_date: startDate,
      start_time: startTime,
      end_date: endDate,
      end_time: endTime,
      notes: notes.trim(),
      recurrence: "NONE",
    };
    setSaving(true);
    try {
      const saved = await api.scheduleBlockSave(payload);
      onSaved(saved, editing ? "edit" : "create");
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleDelete() {
    if (!request?.block || deleting || saving) return;
    setError(null);
    setDeleting(true);
    try {
      await api.scheduleBlockDelete(request.block.id);
      onDeleted(request.block.id);
    } catch (err) {
      setError(errorMessage(err));
      setConfirmDelete(false);
    } finally {
      setDeleting(false);
    }
  }

  const busy = saving || deleting;
  const titleText = editing ? "Editar bloqueio" : "Novo bloqueio";
  const description = "Reserve um período na agenda. Bloqueios impedem novos agendamentos e encaixes sobre o dentista, a cadeira ou a clínica inteira.";

  const footer = confirmDelete ? (
    <>
      <Button variant="danger" size="sm" className="mr-auto" loading={deleting} onClick={() => void handleDelete()}>
        Confirmar exclusão
      </Button>
      <Button variant="secondary" onClick={() => setConfirmDelete(false)} disabled={deleting}>
        Voltar
      </Button>
    </>
  ) : (
    <>
      {editing ? (
        <Button
          variant="ghost"
          size="sm"
          className="mr-auto text-danger hover:bg-danger-50"
          onClick={() => setConfirmDelete(true)}
          disabled={busy}
        >
          Excluir
        </Button>
      ) : null}
      <Button variant="secondary" onClick={onClose} disabled={busy}>
        Cancelar
      </Button>
      <Button type="submit" form={FORM_ID} loading={saving} disabled={!meta || deleting}>
        {editing ? "Salvar alterações" : "Criar bloqueio"}
      </Button>
    </>
  );

  return (
    <Modal open={open} onClose={busy ? () => undefined : onClose} title={titleText} description={description} size="md" footer={footer}>
      {!meta ? (
        <LoadingBlock label="Carregando dados da agenda..." />
      ) : confirmDelete ? (
        <div className="space-y-3">
          {error ? (
            <Callout tone="danger" title="Não foi possível excluir">
              {error}
            </Callout>
          ) : null}
          <Callout tone="danger" title="Excluir este bloqueio?">
            O bloqueio “{request?.block?.title}” será removido e o horário voltará a aceitar agendamentos. Consultas já existentes não
            são alteradas. Esta ação não pode ser desfeita.
          </Callout>
        </div>
      ) : (
        <form id={FORM_ID} onSubmit={handleSubmit} className="space-y-4" noValidate>
          {error ? (
            <Callout tone="danger" title="Não foi possível salvar o bloqueio">
              {error}
            </Callout>
          ) : null}

          <Field label="Título" htmlFor="blockTitle" hint="Ex.: Reunião de equipe, Manutenção do equipamento, Folga.">
            <Input
              id="blockTitle"
              value={title}
              maxLength={120}
              placeholder="Motivo do bloqueio"
              onChange={(e) => setTitle(e.target.value)}
              autoFocus
            />
          </Field>

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Dentista" htmlFor="blockDentist" hint="Vazio bloqueia todos os dentistas.">
              <Select id="blockDentist" value={dentistId} onChange={(e) => setDentistId(e.target.value)}>
                <option value="">Todos os dentistas / clínica</option>
                {meta.dentists.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.nome}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Cadeira" htmlFor="blockChair" hint="Vazio bloqueia todas as cadeiras.">
              <Select id="blockChair" value={chairId} onChange={(e) => setChairId(e.target.value)}>
                <option value="">Todas as cadeiras</option>
                {meta.chairs.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </Select>
            </Field>
          </div>

          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <Field label="Data inicial" htmlFor="blockStartDate">
              <Input id="blockStartDate" type="date" value={startDate} onChange={(e) => setStartDate(e.target.value)} />
            </Field>
            <Field label="Hora inicial" htmlFor="blockStartTime">
              <Input id="blockStartTime" type="time" step={300} value={startTime} onChange={(e) => setStartTime(e.target.value)} />
            </Field>
            <Field label="Data final" htmlFor="blockEndDate">
              <Input id="blockEndDate" type="date" value={endDate} onChange={(e) => setEndDate(e.target.value)} />
            </Field>
            <Field label="Hora final" htmlFor="blockEndTime">
              <Input id="blockEndTime" type="time" step={300} value={endTime} onChange={(e) => setEndTime(e.target.value)} />
            </Field>
          </div>

          <Field label="Observações" htmlFor="blockNotes" hint="Opcional, até 500 caracteres.">
            <Textarea id="blockNotes" rows={2} maxLength={500} value={notes} onChange={(e) => setNotes(e.target.value)} />
          </Field>

          <div className="flex items-start gap-2 rounded-xl border border-border bg-surface-2/50 px-3 py-2 text-[11.5px] leading-relaxed text-muted">
            <Ban className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            <span>
              O bloqueio vale para o período informado (até 7 dias) em America/Sao_Paulo. Dentista e cadeira vazios bloqueiam a clínica
              inteira; preencha apenas um deles para bloquear somente aquele recurso.
            </span>
          </div>
        </form>
      )}
    </Modal>
  );
}
