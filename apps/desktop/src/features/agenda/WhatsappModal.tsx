import { useEffect, useMemo, useRef, useState } from "react";
import { CheckCircle2, Copy, ExternalLink, MessageCircle, RefreshCw } from "lucide-react";
import { Button, Callout, Field, Input, Modal, SegmentedControl, Select, Textarea } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatPhone, maskPhoneInput } from "../../lib/format";
import { formatDateDisplay, isoToSP, statusLabel } from "../../lib/agenda";
import { whatsappCategoryLabel } from "../../lib/documents";
import type { Appointment, AppointmentWhatsappInput, WhatsappRender, WhatsappTemplate } from "../../lib/types";

type MessageKind = "confirm" | "reminder" | "reschedule";

const KIND_OPTIONS: { id: MessageKind; label: string }[] = [
  { id: "confirm", label: "Confirmação" },
  { id: "reminder", label: "Lembrete" },
  { id: "reschedule", label: "Reagendamento" },
];

const KIND_CATEGORY: Record<MessageKind, AppointmentWhatsappInput["kind"]> = {
  confirm: "CONFIRMACAO",
  reminder: "LEMBRETE",
  reschedule: "REAGENDAMENTO",
};

const FALLBACK_DRAFT = "Olá, {{paciente}}!";

/** Variáveis da consulta enviadas ao backend para preencher os placeholders do modelo. */
function appointmentVariables(appt: Appointment): Record<string, string> {
  const sp = isoToSP(appt.start_at);
  return {
    data: sp ? formatDateDisplay(sp.date) : "",
    hora: sp?.time ?? "",
    procedimento: appt.procedure_label ?? "",
    dentista: appt.dentist_name ?? "",
  };
}

/**
 * Copia texto para a área de transferência com limite de tempo. Em WebViews sem foco a
 * API assíncrona pode nunca resolver; nesse caso cai para o comando legado e, se ambos
 * falharem, o link permanece visível no modal para cópia manual.
 */
async function copyToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      const ok = await Promise.race<boolean>([
        navigator.clipboard.writeText(text).then(() => true),
        new Promise<boolean>((resolve) => window.setTimeout(() => resolve(false), 1200)),
      ]);
      if (ok) return true;
    }
  } catch {
    // segue para o fallback
  }
  try {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.top = "-1000px";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(area);
    return ok;
  } catch {
    return false;
  }
}

export interface WhatsappModalProps {
  appointment: Appointment | null;
  clinicName: string;
  onClose: () => void;
  /** Chamado quando a consulta é marcada como confirmada (recarrega a agenda). */
  onUpdated?: () => void;
}

export function WhatsappModal({ appointment, onClose, onUpdated }: WhatsappModalProps) {
  // `clinicName` permanece na interface pública por compatibilidade com a Agenda;
  // o nome da clínica é resolvido pelo backend ao renderizar o modelo.
  const toast = useToast();
  const apptId = appointment?.id ?? null;
  const [kind, setKind] = useState<MessageKind>("confirm");
  const [templates, setTemplates] = useState<WhatsappTemplate[] | null>(null);
  const [templatesError, setTemplatesError] = useState<string | null>(null);
  const [templatesLoading, setTemplatesLoading] = useState(false);
  const [templateId, setTemplateId] = useState("");
  const [phone, setPhone] = useState("");
  const [draft, setDraft] = useState("");
  const [preview, setPreview] = useState<WhatsappRender | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [busy, setBusy] = useState<"open" | "copy" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [linkUrl, setLinkUrl] = useState<string | null>(null);
  const [copyFailed, setCopyFailed] = useState(false);
  // Pergunta explícita após abrir/copiar: o uso já foi auditado; a confirmação é opcional.
  const [confirmPrompt, setConfirmPrompt] = useState<{ channel: "OPEN" | "COPY" } | null>(null);
  const [confirmBusy, setConfirmBusy] = useState(false);
  const [confirmError, setConfirmError] = useState<string | null>(null);
  const [confirmAnswered, setConfirmAnswered] = useState<string | null>(null);
  const linkInputRef = useRef<HTMLInputElement>(null);
  const previewReqRef = useRef(0);
  const loadReqRef = useRef(0);

  const activeTemplates = useMemo(() => (templates ?? []).filter((t) => t.active), [templates]);

  // Ao abrir/trocar de consulta: reinicia estado, carrega modelos ativos e escolhe o de confirmação.
  useEffect(() => {
    const appt = appointment;
    if (!appt) {
      setPreview(null);
      setPreviewError(null);
      setPreviewLoading(false);
      return;
    }
    const loadReq = ++loadReqRef.current;
    previewReqRef.current += 1;
    setKind("confirm");
    setPhone(maskPhoneInput(appt.patient_whatsapp || appt.patient_phone || ""));
    setDraft("");
    setPreview(null);
    setPreviewError(null);
    setPreviewLoading(false);
    setBusy(null);
    setError(null);
    setLinkUrl(null);
    setCopyFailed(false);
    setConfirmPrompt(null);
    setConfirmBusy(false);
    setConfirmError(null);
    setConfirmAnswered(null);
    setTemplateId("");
    setTemplates(null);
    setTemplatesError(null);
    setTemplatesLoading(true);

    api
      .whatsappTemplatesList(false)
      .then((list) => {
        if (loadReq !== loadReqRef.current) return;
        setTemplates(list);
        const active = list.filter((t) => t.active);
        const first = active.find((t) => t.category === KIND_CATEGORY.confirm) ?? active[0] ?? null;
        if (first) {
          setTemplateId(first.id);
          setDraft(first.body_template);
        } else {
          setDraft(FALLBACK_DRAFT);
        }
      })
      .catch((err) => {
        if (loadReq !== loadReqRef.current) return;
        setTemplates([]);
        setTemplatesError(errorMessage(err));
        setDraft(FALLBACK_DRAFT);
      })
      .finally(() => {
        if (loadReq === loadReqRef.current) setTemplatesLoading(false);
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [apptId]);

  // Prévia preenchida e sanitizada pelo backend (debounce).
  useEffect(() => {
    if (!appointment) return;
    const reqId = ++previewReqRef.current;
    if (!draft.trim()) {
      setPreview(null);
      setPreviewError("Informe a mensagem.");
      setPreviewLoading(false);
      return;
    }
    setPreviewLoading(true);
    const timer = window.setTimeout(() => {
      api
        .whatsappTemplateRender({
          template_id: null,
          body: draft,
          patient_id: appointment.patient_id,
          phone,
          dentist_id: appointment.dentist_id || null,
          variables: appointmentVariables(appointment),
        })
        .then((res) => {
          if (reqId !== previewReqRef.current) return;
          setPreview(res);
          setPreviewError(null);
        })
        .catch((err) => {
          if (reqId !== previewReqRef.current) return;
          setPreview(null);
          setPreviewError(errorMessage(err));
        })
        .finally(() => {
          if (reqId === previewReqRef.current) setPreviewLoading(false);
        });
    }, 350);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [apptId, draft, phone]);

  const renderNow = async (appt: Appointment): Promise<WhatsappRender> => {
    const rendered = await api.whatsappTemplateRender({
      template_id: null,
      body: draft,
      patient_id: appt.patient_id,
      phone,
      dentist_id: appt.dentist_id || null,
      variables: appointmentVariables(appt),
    });
    previewReqRef.current += 1;
    setPreview(rendered);
    setPreviewError(null);
    setPreviewLoading(false);
    return rendered;
  };

  function changeKind(next: MessageKind) {
    setKind(next);
    const category = KIND_CATEGORY[next];
    const tpl = (templates ?? []).find((t) => t.active && t.category === category) ?? null;
    if (tpl) {
      setTemplateId(tpl.id);
      setDraft(tpl.body_template);
    } else {
      setTemplateId("");
      setDraft(FALLBACK_DRAFT);
    }
    setError(null);
    setLinkUrl(null);
    setCopyFailed(false);
  }

  function changeTemplate(id: string) {
    setTemplateId(id);
    const tpl = (templates ?? []).find((t) => t.id === id) ?? null;
    if (tpl) setDraft(tpl.body_template);
    setError(null);
    setLinkUrl(null);
    setCopyFailed(false);
  }

  /** Registra na auditoria o uso da mensagem (usuário, data, tipo e modelo), sem alterar o status. */
  async function registerUsage(channel: "OPEN" | "COPY") {
    if (!appointment) return;
    await api.appointmentWhatsappContact({
      appointment_id: appointment.id,
      template_id: templateId || null,
      kind: KIND_CATEGORY[kind],
      channel,
      mark_confirmed: false,
    });
  }

  function afterUsageRegistered(channel: "OPEN" | "COPY") {
    setConfirmError(null);
    setConfirmAnswered(null);
    if (appointment?.status === "AGENDADO") {
      setConfirmPrompt({ channel });
    } else {
      setConfirmAnswered(
        `Uso da mensagem registrado na auditoria. Como a consulta está com status ${statusLabel(
          appointment?.status ?? "",
        )}, o status não foi alterado.`,
      );
    }
  }

  async function answerConfirm(markConfirmed: boolean) {
    if (!appointment || !confirmPrompt || confirmBusy) return;
    if (!markConfirmed) {
      setConfirmPrompt(null);
      setConfirmAnswered("Status da consulta mantido. O uso da mensagem já está registrado na auditoria.");
      return;
    }
    setConfirmBusy(true);
    setConfirmError(null);
    try {
      await api.appointmentWhatsappContact({
        appointment_id: appointment.id,
        template_id: templateId || null,
        kind: KIND_CATEGORY[kind],
        channel: confirmPrompt.channel,
        mark_confirmed: true,
      });
      setConfirmPrompt(null);
      setConfirmAnswered(
        "Consulta marcada como confirmada. Usuário, data, tipo da mensagem e modelo usado foram registrados na auditoria.",
      );
      toast.success("Consulta marcada como confirmada.");
      onUpdated?.();
    } catch (err) {
      setConfirmError(errorMessage(err));
    } finally {
      setConfirmBusy(false);
    }
  }

  async function handleOpen() {
    if (busy || confirmBusy || !appointment) return;
    setBusy("open");
    setError(null);
    setConfirmError(null);
    try {
      const rendered = await renderNow(appointment);
      const link = await api.whatsappOpen(rendered.phone, rendered.message);
      setLinkUrl(link.url);
      toast.success(`WhatsApp aberto no navegador padrão (${formatPhone(link.phone)}). Confira a mensagem e envie.`);
      try {
        await registerUsage("OPEN");
        afterUsageRegistered("OPEN");
      } catch (auditErr) {
        setConfirmPrompt(null);
        setConfirmError(errorMessage(auditErr));
      }
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }

  async function handleCopy() {
    if (busy || confirmBusy || !appointment) return;
    setBusy("copy");
    setError(null);
    setCopyFailed(false);
    setConfirmError(null);
    try {
      const rendered = await renderNow(appointment);
      setLinkUrl(rendered.url);
      const copied = await copyToClipboard(rendered.url);
      if (copied) {
        setCopyFailed(false);
        toast.success("Link do WhatsApp copiado.");
      } else {
        setCopyFailed(true);
        // Foca e seleciona o link para facilitar Ctrl+C.
        window.setTimeout(() => {
          linkInputRef.current?.focus();
          linkInputRef.current?.select();
        }, 50);
      }
      try {
        await registerUsage("COPY");
        afterUsageRegistered("COPY");
      } catch (auditErr) {
        setConfirmPrompt(null);
        setConfirmError(errorMessage(auditErr));
      }
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }

  const sp = appointment ? isoToSP(appointment.start_at) : null;
  const actionLocked = busy !== null || confirmBusy;
  const footer = (
    <>
      <Button variant="secondary" onClick={onClose} disabled={actionLocked}>
        Fechar
      </Button>
      <Button variant="secondary" loading={busy === "copy"} disabled={actionLocked} onClick={() => void handleCopy()}>
        {busy !== "copy" ? <Copy className="size-3.5" aria-hidden="true" /> : null}
        Copiar link
      </Button>
      <Button loading={busy === "open"} disabled={actionLocked} onClick={() => void handleOpen()}>
        {busy !== "open" ? <ExternalLink className="size-3.5" aria-hidden="true" /> : null}
        Abrir WhatsApp
      </Button>
    </>
  );

  return (
    <Modal
      open={appointment !== null}
      onClose={actionLocked ? () => undefined : onClose}
      title="Enviar mensagem pelo WhatsApp"
      description={
        appointment
          ? `${appointment.patient_name} · ${sp ? `${formatDateDisplay(sp.date)} às ${sp.time}` : ""} com ${appointment.dentist_name}`
          : undefined
      }
      size="lg"
      footer={footer}
    >
      {appointment ? (
        <div className="space-y-4">
          {error ? (
            <Callout tone="danger" title="Não foi possível preparar a mensagem">
              {error}
            </Callout>
          ) : null}

          {confirmError ? (
            <Callout tone="danger" title="Não foi possível registrar a confirmação">
              {confirmError}
            </Callout>
          ) : null}

          {confirmPrompt ? (
            <section
              aria-label="Confirmar consulta após mensagem de WhatsApp"
              className="rounded-xl border border-accent/35 bg-accent/5 px-4 py-3.5"
            >
              <h3 className="text-[13px] font-semibold text-ink">Marcar consulta como confirmada?</h3>
              <p className="mt-1 text-[12px] leading-relaxed text-muted">
                A mensagem foi aberta/copiada pelo WhatsApp e o uso já foi registrado na auditoria (usuário, data, tipo e
                modelo). Deseja também marcar esta consulta como <strong className="font-semibold text-ink">Confirmada</strong>?
              </p>
              <div className="mt-3 flex flex-wrap gap-2">
                <Button size="sm" loading={confirmBusy} disabled={confirmBusy} onClick={() => void answerConfirm(true)}>
                  {!confirmBusy ? <CheckCircle2 className="size-3.5" aria-hidden="true" /> : null}
                  Sim, marcar como confirmada
                </Button>
                <Button variant="secondary" size="sm" disabled={confirmBusy} onClick={() => void answerConfirm(false)}>
                  Não, manter status atual
                </Button>
              </div>
            </section>
          ) : null}

          {confirmAnswered ? (
            <Callout tone="success" title="Registro concluído">
              {confirmAnswered}
            </Callout>
          ) : null}

          {templatesError ? (
            <Callout tone="warning" title="Modelos de WhatsApp indisponíveis">
              {templatesError} Você ainda pode escrever uma mensagem personalizada; o backend continuará validando o telefone e o texto.
            </Callout>
          ) : null}

          <Field
            label="Número do WhatsApp"
            htmlFor="waPhone"
            hint="DDD + número. O backend valida, normaliza e acrescenta o código 55 quando necessário."
          >
            <Input
              id="waPhone"
              value={phone}
              inputMode="tel"
              maxLength={16}
              placeholder="(11) 98765-4321"
              onChange={(e) => {
                setPhone(maskPhoneInput(e.target.value));
                setError(null);
                setLinkUrl(null);
              }}
            />
          </Field>

          <div className="grid gap-3 md:grid-cols-2">
            <div>
              <div className="mb-2 text-[13px] font-medium text-ink-soft">Tipo de mensagem</div>
              <SegmentedControl ariaLabel="Tipo de mensagem" options={KIND_OPTIONS} value={kind} onChange={changeKind} size="sm" />
            </div>
            <Field label="Modelo" htmlFor="waTemplate" hint={`${activeTemplates.length} modelo(s) ativo(s) disponível(is)`}>
              <Select
                id="waTemplate"
                value={templateId}
                onChange={(e) => changeTemplate(e.target.value)}
                disabled={templatesLoading || activeTemplates.length === 0}
              >
                <option value="">Mensagem personalizada</option>
                {activeTemplates.map((tpl) => (
                  <option key={tpl.id} value={tpl.id}>
                    {whatsappCategoryLabel(tpl.category)} — {tpl.title}
                  </option>
                ))}
              </Select>
            </Field>
          </div>

          <Field
            label="Mensagem (editável)"
            htmlFor="waMessage"
            hint={`${draft.length}/1000 caracteres · use placeholders como {{paciente}}, {{clinica}}, {{data}}, {{hora}}, {{dentista}} ou {{procedimento}}; o backend preenche e sanitiza.`}
          >
            <Textarea
              id="waMessage"
              rows={4}
              maxLength={1000}
              value={draft}
              disabled={templatesLoading && draft === ""}
              onChange={(e) => {
                setDraft(e.target.value);
                if (templateId) setTemplateId("");
                setError(null);
                setLinkUrl(null);
              }}
            />
          </Field>

          <div>
            <div className="mb-1.5 flex items-center justify-between gap-2">
              <span className="text-[12.5px] font-medium text-ink-soft">Prévia preenchida</span>
              {previewLoading ? (
                <span className="inline-flex items-center gap-1.5 text-[11.5px] text-muted">
                  <RefreshCw className="size-3.5 animate-spin" aria-hidden="true" />
                  Atualizando...
                </span>
              ) : null}
            </div>
            {previewError ? (
              <div className="rounded-xl border border-warning/30 bg-warning-50/50 px-3 py-2.5 text-[12px] leading-relaxed text-warning">
                {previewError}
              </div>
            ) : preview ? (
              <div className="space-y-2">
                <div className="whitespace-pre-wrap break-words rounded-xl border border-border bg-surface-2/50 px-3 py-2.5 text-[12.5px] leading-relaxed text-ink">
                  {preview.message}
                </div>
                <div className="text-[11px] text-muted">
                  Telefone normalizado: <span className="font-medium text-ink-soft">{formatPhone(preview.phone)}</span> · Paciente:{" "}
                  <span className="font-medium text-ink-soft">{preview.patient_name}</span>
                </div>
              </div>
            ) : (
              <div className="rounded-xl border border-dashed border-border bg-surface-2/40 px-3 py-2.5 text-[12px] text-muted">
                {draft.trim()
                  ? "Informe um telefone válido para visualizar a mensagem preenchida."
                  : "Digite a mensagem para visualizar a prévia."}
              </div>
            )}
          </div>

          {linkUrl ? (
            <Field
              label="Link gerado (wa.me)"
              htmlFor="waLink"
              hint={
                copyFailed
                  ? "Não foi possível copiar automaticamente. O link está selecionado: pressione Ctrl+C para copiar."
                  : "Link validado pelo backend e pronto para envio."
              }
            >
              <Input
                id="waLink"
                ref={linkInputRef}
                readOnly
                value={linkUrl}
                onFocus={(e) => e.currentTarget.select()}
                className="font-mono text-[11.5px]"
              />
            </Field>
          ) : null}

          {copyFailed ? (
            <Callout tone="warning" title="Cópia automática indisponível">
              O link foi gerado acima. Selecione-o e copie com Ctrl+C, ou use “Abrir WhatsApp”.
            </Callout>
          ) : null}

          <div className="flex items-start gap-2 rounded-xl border border-border bg-surface-2/50 px-3 py-2 text-[11.5px] leading-relaxed text-muted">
            <MessageCircle className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
            <span>
              “Abrir WhatsApp” abre o wa.me no navegador padrão do Windows com a mensagem pré-preenchida; o envio é confirmado por você no
              WhatsApp Web ou aplicativo. Nada é enviado automaticamente e nenhum dado sai do computador antes disso.
            </span>
          </div>
        </div>
      ) : null}
    </Modal>
  );
}
