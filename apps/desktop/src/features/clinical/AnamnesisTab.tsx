import { useCallback, useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  ClipboardList,
  FileCheck2,
  FileSignature,
  FileText,
  History,
  Plus,
  RefreshCw,
  Save,
  ShieldAlert,
  X,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  Checkbox,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  SectionCard,
  SegmentedControl,
  Select,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { DraftBanner } from "../../components/DraftBanner";
import { useDraftSnapshot } from "../../lib/draft";
import { api, errorMessage } from "../../lib/ipc";
import {
  ANAMNESIS_BOOL_QUESTIONS,
  ANAMNESIS_DESCRIPTION_PAIRS,
  anamnesisFormError,
  bloodPressureAlert,
  bloodPressureError,
  emptyAnamnesisAnswers,
  heartRateAlert,
  heartRateError,
  signedModeLabel,
  signedModeTone,
} from "../../lib/clinical";
import { formatDateTimeBR } from "../../lib/format";
import type { Anamnesis, AnamnesisAnswers, Dentist, Patient, Session } from "../../lib/types";
import { DocumentViewerModal, type ViewerDocumentRef } from "../documents/DocumentViewerModal";
import { SignaturePad } from "./SignaturePad";
import { ANAMNESIS_CFO_BLOCKS } from "../../lib/cfo";
import { AnamnesisCfoForm } from "./AnamnesisCfoForm";

type SignedMode = "NONE" | "PAPER" | "SCREEN";

const SIGNED_MODE_OPTIONS: { id: SignedMode; label: string; description: string }[] = [
  { id: "NONE", label: "Rascunho", description: "Sem assinatura; registra o momento do preenchimento" },
  { id: "PAPER", label: "Papel", description: "Termo impresso e assinado fisicamente pelo paciente" },
  { id: "SCREEN", label: "Na tela", description: "Assinatura manuscrita capturada na tela" },
];

function positiveFlags(answers: Record<string, boolean | string>): { key: string; label: string }[] {
  return ANAMNESIS_BOOL_QUESTIONS.filter((q) => answers[q.key] === true).map((q) => ({ key: String(q.key), label: q.label }));
}

function questionLabel(key: keyof AnamnesisAnswers): string {
  return ANAMNESIS_BOOL_QUESTIONS.find((q) => q.key === key)?.label ?? String(key);
}

function AnamnesisRecordCard({
  record,
  defaultOpen,
  onGeneratePdf,
  pdfBusy = false,
  pdfDisabled = false,
}: {
  record: Anamnesis;
  defaultOpen: boolean;
  onGeneratePdf?: () => void;
  pdfBusy?: boolean;
  pdfDisabled?: boolean;
}) {
  const [open, setOpen] = useState(defaultOpen);
  const flags = positiveFlags(record.answers ?? {});
  const descriptions = ANAMNESIS_DESCRIPTION_PAIRS.filter(
    (p) => record.answers?.[p.bool] === true && String(record.answers?.[p.text] ?? "").trim() !== "",
  );
  const otherInfo = String(record.answers?.outras_informacoes ?? "").trim();
  const isCfo = record.mode === "COMPLETE" || record.mode === "SUMMARY";
  const bpText = (record.blood_pressure ?? "").trim();
  const fcText = record.heart_rate_bpm != null ? String(record.heart_rate_bpm) : "";
  const vitalAlerts = [bloodPressureAlert(bpText), heartRateAlert(fcText)].filter(
    (v): v is string => Boolean(v),
  );
  const cfoBlocks: { key: string; label: string; text: string }[] = isCfo
    ? ANAMNESIS_CFO_BLOCKS.map((b) => {
        const raw = record.blocks?.[b.key];
        let text = "";
        if (typeof raw === "string") text = raw;
        else if (raw && typeof raw === "object") {
          const obj = raw as Record<string, unknown>;
          text = Object.values(obj)
            .map((v) => (typeof v === "string" ? v.trim() : typeof v === "boolean" ? (v ? "Sim" : "Não") : v != null ? String(v) : ""))
            .filter((v) => v.length > 0)
            .join(" · ");
        }
        return { key: b.key, label: b.label, text: text.trim() };
      }).filter((b) => b.text.length > 0)
    : [];
  const cfoInventory = isCfo && record.inventory && typeof record.inventory === "object" ? (record.inventory as Record<string, unknown>) : null;
  const cfoDeclaration =
    isCfo && record.declaration && typeof record.declaration === "object" ? (record.declaration as Record<string, unknown>) : null;

  return (
    <div className="overflow-hidden rounded-2xl border border-border bg-surface">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        className="flex w-full flex-wrap items-center justify-between gap-3 px-4 py-3 text-left transition-colors hover:bg-surface-2/70"
      >
        <div className="flex min-w-0 items-center gap-3">
          <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-primary-50 text-primary-600">
            <FileSignature className="size-4" aria-hidden="true" />
          </span>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[13px] font-semibold text-ink">{formatDateTimeBR(record.created_at)}</span>
              <Badge tone={signedModeTone(record.signed_mode)}>{signedModeLabel(record.signed_mode)}</Badge>
              {isCfo ? (
                <Badge tone="accent">Padrão CFO · {record.mode === "SUMMARY" ? "resumida" : "completa"}</Badge>
              ) : null}
              {record.prefilled_by_patient ? <Badge tone="neutral">Pré-preenchida pelo paciente</Badge> : null}
              {vitalAlerts.length > 0 ? (
                <Badge tone="warning">
                  <AlertTriangle className="size-3" aria-hidden="true" />
                  Sinais vitais alterados
                </Badge>
              ) : null}
              {String(record.declaration && typeof record.declaration === "object" ? (record.declaration as Record<string, unknown>).signer_type ?? "" : "") === "A_ROGO" ? (
                <Badge tone="warning">Assinatura a rogo</Badge>
              ) : null}
              {flags.some((f) => f.key === "alergias") ? (
                <Badge tone="danger">
                  <AlertTriangle className="size-3" aria-hidden="true" />
                  Alergia registrada
                </Badge>
              ) : null}
            </div>
            <p className="mt-0.5 truncate text-[12px] text-muted">
              {record.dentist_name ? `Dentista: ${record.dentist_name} · ` : ""}
              Queixa: {record.chief_complaint}
            </p>
          </div>
        </div>
        <span className="text-[11.5px] font-medium text-muted">{open ? "Ocultar detalhes" : "Ver detalhes"}</span>
      </button>

      {open ? (
        <div className="space-y-4 border-t border-border px-4 py-4">
          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Queixa principal</div>
              <p className="mt-1 whitespace-pre-wrap text-[13px] text-ink">{record.chief_complaint}</p>
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <div>
                <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Pressão arterial</div>
                <p className="mt-1 text-[13px] text-ink">{bpText || "Não informada"}</p>
              </div>
              <div>
                <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Frequência cardíaca</div>
                <p className="mt-1 text-[13px] text-ink">{fcText ? `${fcText} bpm` : "Não informada"}</p>
              </div>
            </div>
          </div>

          {vitalAlerts.length > 0 ? (
            <Callout tone="warning" title="Atenção aos sinais vitais">
              <ul className="list-disc space-y-1 pl-4 text-[12.5px]">
                {vitalAlerts.map((msg) => (
                  <li key={msg}>{msg}</li>
                ))}
              </ul>
            </Callout>
          ) : null}

          <div>
            <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Respostas positivas</div>
            {flags.length === 0 ? (
              <p className="mt-1 text-[13px] text-ink-soft">Nenhuma condição assinalada.</p>
            ) : (
              <div className="mt-2 flex flex-wrap gap-1.5">
                {flags.map((f) => (
                  <Badge key={f.key} tone={f.key === "alergias" ? "danger" : "warning"}>
                    {f.label}
                  </Badge>
                ))}
              </div>
            )}
          </div>

          {descriptions.length > 0 ? (
            <div className="grid gap-3 sm:grid-cols-2">
              {descriptions.map((p) => (
                <div key={String(p.text)} className="rounded-xl border border-border bg-surface-2/50 px-3 py-2">
                  <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">{p.label}</div>
                  <p className="mt-1 whitespace-pre-wrap text-[13px] text-ink">{String(record.answers?.[p.text] ?? "")}</p>
                </div>
              ))}
            </div>
          ) : null}

          {otherInfo ? (
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Outras informações</div>
              <p className="mt-1 whitespace-pre-wrap text-[13px] text-ink">{otherInfo}</p>
            </div>
          ) : null}

          {record.observations ? (
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Observações</div>
              <p className="mt-1 whitespace-pre-wrap text-[13px] text-ink">{record.observations}</p>
            </div>
          ) : null}

          {cfoBlocks.length > 0 ? (
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Blocos da anamnese CFO</div>
              <div className="mt-2 grid gap-3 sm:grid-cols-2">
                {cfoBlocks.map((b) => (
                  <div key={b.key} className="rounded-xl border border-border bg-surface px-3 py-2">
                    <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">{b.label}</div>
                    <p className="mt-1 whitespace-pre-wrap text-[12.5px] text-ink">{b.text}</p>
                  </div>
                ))}
              </div>
            </div>
          ) : null}

          {cfoInventory ? (
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Inventário odontológico</div>
              <dl className="mt-2 grid gap-x-4 gap-y-2 text-[12px] sm:grid-cols-2">
                {([
                  ["estado_denticao", "Estado da dentição"],
                  ["dentes_presentes", "Dentes presentes"],
                  ["dentes_ausentes", "Dentes ausentes"],
                  ["restauracoes", "Restaurações / reabilitações"],
                  ["protese", "Próteses"],
                  ["aparelho", "Aparelho ortodôntico"],
                  ["observacoes", "Observações"],
                ] as [string, string][]).map(([k, label]) => {
                  const v = cfoInventory[k];
                  let text = "";
                  if (Array.isArray(v)) text = v.filter((x) => typeof x === "string").join(", ");
                  else if (typeof v === "string") text = v.trim();
                  if (!text) return null;
                  return (
                    <div key={k}>
                      <dt className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-muted">{label}</dt>
                      <dd className="whitespace-pre-wrap text-ink-soft">{text}</dd>
                    </div>
                  );
                })}
              </dl>
            </div>
          ) : null}

          {cfoDeclaration && String(cfoDeclaration.text ?? "").trim() ? (
            <div className="rounded-xl border border-border bg-surface-2/50 px-3 py-2">
              <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Declaração de veracidade</div>
              <p className="mt-1 whitespace-pre-wrap text-[12.5px] text-ink">{String(cfoDeclaration.text ?? "")}</p>
              <p className="mt-1 text-[11.5px] text-muted">
                {cfoDeclaration.accepted ? "Aceita" : "Não aceita"}
                {String(cfoDeclaration.signer_name ?? "").trim() ? ` · signatário: ${String(cfoDeclaration.signer_name)}` : ""}
                {String(cfoDeclaration.signer_document ?? "").trim() ? ` (${String(cfoDeclaration.signer_document)})` : ""}
                {String(cfoDeclaration.responsible_name ?? "").trim() ? ` · Responsável Legal: ${String(cfoDeclaration.responsible_name)}` : ""}
                {String(cfoDeclaration.witness_name ?? "").trim() ? ` · testemunha: ${String(cfoDeclaration.witness_name)} (${String(cfoDeclaration.witness_document ?? "")})` : ""}
                {cfoDeclaration.fingerprint_collected ? " · impressão digital colhida" : ""}
                {String(cfoDeclaration.place ?? "").trim() ? ` · ${String(cfoDeclaration.place)}` : ""}
              </p>
            </div>
          ) : null}

          {record.signature_data ? (
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Assinatura do paciente</div>
              <img
                src={record.signature_data}
                alt="Assinatura do paciente registrada na anamnese"
                className="mt-2 h-[120px] w-auto max-w-full rounded-xl border border-border bg-white object-contain p-2"
              />
            </div>
          ) : null}

          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 border-t border-border pt-3 text-[11.5px] text-muted">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
              <span>
                Assinado em: <span className="font-medium text-ink-soft">{formatDateTimeBR(record.signed_at)}</span>
              </span>
              <span>
                Registrado em: <span className="font-medium text-ink-soft">{formatDateTimeBR(record.created_at)}</span>
              </span>
              <span className="inline-flex items-center gap-1" title={`SHA-256 do snapshot: ${record.content_sha256}`}>
                <FileCheck2 className="size-3.5 text-success" aria-hidden="true" />
                Hash: <code className="rounded bg-surface-2 px-1.5 py-0.5 font-mono text-[10.5px]">{record.content_sha256.slice(0, 16)}…</code>
              </span>
            </div>
            {onGeneratePdf ? (
              <Button
                variant="secondary"
                size="sm"
                loading={pdfBusy}
                disabled={pdfDisabled}
                onClick={() => onGeneratePdf()}
                title={pdfDisabled && !pdfBusy ? "Paciente arquivado não pode receber novos documentos" : "Gerar PDF imutável desta versão da anamnese"}
              >
                {!pdfBusy ? <FileText className="size-3.5" aria-hidden="true" /> : null}
                Gerar PDF
              </Button>
            ) : null}
          </div>
        </div>
      ) : null}
    </div>
  );
}

export function AnamnesisTab({
  patient,
  session,
  canManage,
  onPatientUpdated,
}: {
  patient: Patient;
  session: Session;
  canManage: boolean;
  onPatientUpdated?: () => void;
}) {
  const toast = useToast();
  const [records, setRecords] = useState<Anamnesis[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const requestRef = useRef(0);

  const [dentists, setDentists] = useState<Dentist[]>([]);
  const [formOpen, setFormOpen] = useState(false);
  const [formKind, setFormKind] = useState<"LEGACY" | "CFO">("LEGACY");
  const autoOpenedRef = useRef<string | null>(null);

  const [answers, setAnswers] = useState<AnamnesisAnswers>(() => emptyAnamnesisAnswers());
  const [bloodPressure, setBloodPressure] = useState("");
  const [heartRate, setHeartRate] = useState("");
  const [chiefComplaint, setChiefComplaint] = useState("");
  const [observations, setObservations] = useState("");
  const [dentistId, setDentistId] = useState(session.user?.dentist_id ?? "");
  const [signedMode, setSignedMode] = useState<SignedMode>("NONE");
  const [signature, setSignature] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const legacyDraftKey = formOpen && formKind === "LEGACY" ? `anamnese-simples:${patient.id}` : null;
  const legacyDraftInitial = {
    answers: emptyAnamnesisAnswers(),
    bloodPressure: "",
    heartRate: "",
    chiefComplaint: "",
    observations: "",
    dentistId: session.user?.dentist_id ?? "",
    signedMode: "NONE" as SignedMode,
    signature: "",
  };
  const legacyDraft = useDraftSnapshot(
    legacyDraftKey,
    legacyDraftInitial,
    { answers, bloodPressure, heartRate, chiefComplaint, observations, dentistId, signedMode, signature },
    (d) => {
      setAnswers({ ...emptyAnamnesisAnswers(), ...(d.answers ?? {}) });
      setBloodPressure(d.bloodPressure ?? "");
      setHeartRate(d.heartRate ?? "");
      setChiefComplaint(d.chiefComplaint ?? "");
      setObservations(d.observations ?? "");
      setDentistId(d.dentistId ?? "");
      setSignedMode(d.signedMode ?? "NONE");
      setSignature(d.signature ?? "");
    },
    "anamnese (simplificada)",
  );

  const [pdfBusyId, setPdfBusyId] = useState<string | null>(null);
  const [viewerDoc, setViewerDoc] = useState<ViewerDocumentRef | null>(null);
  const canIssueDocuments = (session.user?.permissions ?? []).includes("documents.issue");

  const handleGeneratePdf = async (record: Anamnesis) => {
    if (pdfBusyId) return;
    setPdfBusyId(record.id);
    try {
      const issued = await api.documentIssueAnamnesis({ anamnesis_id: record.id });
      toast.success(`PDF “${issued.title}” gerado e arquivado com hash de integridade.`);
      setViewerDoc({
        id: issued.id,
        title: issued.title,
        patient_name: issued.patient_name,
        category: issued.category,
      });
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPdfBusyId(null);
    }
  };

  const resetForm = useCallback(() => {
    setAnswers(emptyAnamnesisAnswers());
    setBloodPressure("");
    setHeartRate("");
    setChiefComplaint("");
    setObservations("");
    setDentistId(session.user?.dentist_id ?? "");
    setSignedMode("NONE");
    setSignature("");
    setFormError(null);
  }, [session.user?.dentist_id]);

  // Ao trocar de paciente: fecha o formulário e limpa o estado.
  useEffect(() => {
    setFormOpen(false);
    autoOpenedRef.current = null;
    resetForm();
  }, [patient.id, resetForm]);

  useEffect(() => {
    if (!canManage) return;
    let cancelled = false;
    api
      .dentistsList()
      .then((list) => {
        if (!cancelled) setDentists(list.filter((d) => d.active));
      })
      .catch(() => {
        if (!cancelled) setDentists([]);
      });
    return () => {
      cancelled = true;
    };
  }, [canManage]);

  const load = useCallback(async () => {
    const reqId = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      const list = await api.anamnesisList(patient.id);
      if (reqId === requestRef.current) setRecords(list);
    } catch (err) {
      if (reqId === requestRef.current) setError(errorMessage(err));
    } finally {
      if (reqId === requestRef.current) setLoading(false);
    }
  }, [patient.id]);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  // Abre o formulário automaticamente quando o paciente ainda não tem anamnese.
  useEffect(() => {
    if (records !== null && records.length === 0 && canManage && patient.active && autoOpenedRef.current !== patient.id) {
      autoOpenedRef.current = patient.id;
      setFormOpen(true);
    }
  }, [records, canManage, patient.id, patient.active]);

  const setBool = (key: keyof AnamnesisAnswers, value: boolean) => {
    setAnswers((prev) => {
      const next = { ...prev, [key]: value };
      if (!value) {
        const pair = ANAMNESIS_DESCRIPTION_PAIRS.find((p) => p.bool === key);
        if (pair) next[pair.text] = "";
      }
      return next;
    });
  };

  const setText = (key: keyof AnamnesisAnswers, value: string) => {
    setAnswers((prev) => ({ ...prev, [key]: value }));
  };

  const openForm = (kind: "LEGACY" | "CFO" = "LEGACY") => {
    resetForm();
    setFormKind(kind);
    setFormOpen(true);
  };

  const handleSave = async () => {
    const localError = anamnesisFormError(answers, chiefComplaint, signedMode, signature, bloodPressure, heartRate);
    if (localError) {
      setFormError(localError);
      return;
    }
    setFormError(null);
    setSaving(true);
    try {
      const saved = await api.anamnesisSave({
        patient_id: patient.id,
        dentist_id: dentistId || null,
        answers,
        blood_pressure: bloodPressure,
        heart_rate_bpm: heartRate.trim() ? Number(heartRate.trim()) : null,
        chief_complaint: chiefComplaint,
        observations,
        signed_mode: signedMode,
        signature_data: signedMode === "SCREEN" ? signature : "",
      });
      toast.success(
        saved.signed_mode === "NONE"
          ? "Anamnese registrada como rascunho."
          : "Anamnese registrada e assinada.",
      );
      legacyDraft.clearDraft();
      setFormOpen(false);
      resetForm();
      setReloadKey((k) => k + 1);
      onPatientUpdated?.();
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const conditionQuestions = ANAMNESIS_BOOL_QUESTIONS.filter((q) => q.group === "condicao");
  const isActive = patient.active;

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<ClipboardList className="size-[18px]" aria-hidden="true" />}
        title="Anamnese"
        subtitle="Registro clínico imutável e versionado; cada novo preenchimento gera uma nova versão com hash de integridade"
        tone="accent"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading && records !== null}>
              {!(loading && records !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage ? (
              <>
                <Button variant="secondary" size="sm" onClick={() => openForm("CFO")} disabled={!isActive || formOpen}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Nova anamnese CFO
                </Button>
                <Button size="sm" onClick={() => openForm("LEGACY")} disabled={!isActive || formOpen}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Nova anamnese (simplificada)
                </Button>
              </>
            ) : null}
          </>
        }
      >
        <Callout tone="primary" icon={<ShieldAlert className="size-4" aria-hidden="true" />} title="Registro append-only">
          Anamneses não podem ser editadas nem excluídas. Para atualizar as informações, registre uma nova versão. Se houver
          alergia assinalada, o alerta crítico do paciente é sincronizado automaticamente.
        </Callout>

        {!isActive && canManage ? (
          <Callout tone="warning" className="mt-3" title="Paciente arquivado">
            Novos registros de anamnese estão bloqueados enquanto o paciente estiver arquivado.
          </Callout>
        ) : null}
        {!canManage ? (
          <p className="mt-3 text-[12px] text-muted">Seu perfil possui acesso somente para visualização da anamnese.</p>
        ) : null}

        {formOpen && canManage && formKind === "CFO" ? (
          <AnamnesisCfoForm
            patient={patient}
            session={session}
            dentists={dentists}
            onCancel={() => setFormOpen(false)}
            onSaved={() => {
              setFormOpen(false);
              setReloadKey((k) => k + 1);
              onPatientUpdated?.();
            }}
          />
        ) : formOpen && canManage ? (
          <div className="mt-4 rounded-2xl border border-primary/25 bg-primary-50/30 p-4">
            <div className="mb-4 flex items-center justify-between gap-2">
              <div>
                <h4 className="text-[14px] font-semibold text-ink">Nova versão da anamnese</h4>
                <p className="text-[12px] text-muted">Preencha as respostas; os campos de descrição são obrigatórios quando a opção é assinalada.</p>
              </div>
              <Button variant="ghost" size="sm" onClick={() => setFormOpen(false)} disabled={saving}>
                <X className="size-3.5" aria-hidden="true" />
                Cancelar
              </Button>
            </div>

            <DraftBanner
              restored={legacyDraft.restored}
              onDiscard={legacyDraft.discardDraft}
              label="Rascunho da anamnese recuperado"
              description="As respostas preenchidas foram preservadas após bloqueio ou saída da tela. Revise antes de registrar."
              className="mb-4"
            />

            <div className="space-y-4">
              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Queixa principal" htmlFor="anam-queixa">
                  <Input
                    id="anam-queixa"
                    value={chiefComplaint}
                    onChange={(e) => setChiefComplaint(e.target.value)}
                    placeholder="Motivo principal da consulta"
                    maxLength={500}
                  />
                </Field>
                <Field
                  label="Pressão arterial (opcional)"
                  htmlFor="anam-pa"
                  hint={
                    (bloodPressureAlert(bloodPressure) && !bloodPressureError(bloodPressure)
                      ? bloodPressureAlert(bloodPressure)
                      : null) ?? "Formato sistólica/diastólica, por exemplo 120/80 mmHg."
                  }
                  error={formError ? (bloodPressureError(bloodPressure) ?? undefined) : undefined}
                >
                  <Input
                    id="anam-pa"
                    value={bloodPressure}
                    onChange={(e) => {
                      setBloodPressure(e.target.value);
                      setFormError(null);
                    }}
                    placeholder="Ex.: 120/80 mmHg"
                    maxLength={20}
                    invalid={
                      bloodPressureAlert(bloodPressure) !== null ||
                      (formError !== null && bloodPressureError(bloodPressure) !== null)
                    }
                  />
                </Field>
                <Field
                  label="Frequência cardíaca (opcional)"
                  htmlFor="anam-fc"
                  hint={
                    heartRateError(heartRate) ??
                    heartRateAlert(heartRate) ??
                    "Em bpm; faixa de referência em repouso: 60-100 bpm."
                  }
                  error={formError ? (heartRateError(heartRate) ?? undefined) : undefined}
                >
                  <Input
                    id="anam-fc"
                    type="number"
                    inputMode="numeric"
                    min={20}
                    max={260}
                    value={heartRate}
                    onChange={(e) => {
                      setHeartRate(e.target.value);
                      setFormError(null);
                    }}
                    placeholder="Ex.: 72"
                    maxLength={3}
                    invalid={
                      heartRateError(heartRate) !== null ||
                      heartRateAlert(heartRate) !== null ||
                      (formError !== null && heartRateError(heartRate) !== null)
                    }
                  />
                </Field>
                <Field label="Dentista responsável" htmlFor="anam-dentista">
                  <Select id="anam-dentista" value={dentistId} onChange={(e) => setDentistId(e.target.value)}>
                    <option value="">Não informar</option>
                    {dentists.map((d) => (
                      <option key={d.id} value={d.id}>
                        {d.nome}
                      </option>
                    ))}
                  </Select>
                </Field>
              </div>

              <div>
                <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">História clínica</h5>
                <div className="grid gap-2.5 sm:grid-cols-2">
                  {ANAMNESIS_DESCRIPTION_PAIRS.map((pair) => (
                    <div key={String(pair.bool)} className="rounded-xl border border-border bg-surface p-3">
                      <Checkbox
                        checked={answers[pair.bool] === true}
                        onChange={(v) => setBool(pair.bool, v)}
                        label={<span className="font-medium text-ink">{questionLabel(pair.bool)}</span>}
                      />
                      {answers[pair.bool] === true ? (
                        <div className="mt-2">
                          <Textarea
                            rows={2}
                            value={String(answers[pair.text] ?? "")}
                            onChange={(e) => setText(pair.text, e.target.value)}
                            placeholder={pair.placeholder}
                            maxLength={2000}
                            invalid={
                              String(answers[pair.text] ?? "").trim() === "" && formError !== null
                            }
                            aria-label={pair.label}
                          />
                        </div>
                      ) : null}
                    </div>
                  ))}
                </div>
              </div>

              <div>
                <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Condições e antecedentes</h5>
                <div className="grid gap-x-4 gap-y-2 rounded-xl border border-border bg-surface p-3 sm:grid-cols-3">
                  {conditionQuestions.map((q) => (
                    <Checkbox
                      key={String(q.key)}
                      checked={answers[q.key] === true}
                      onChange={(v) => setBool(q.key, v)}
                      label={q.label}
                    />
                  ))}
                </div>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Outras informações" htmlFor="anam-outras">
                  <Textarea
                    id="anam-outras"
                    rows={2}
                    value={String(answers.outras_informacoes ?? "")}
                    onChange={(e) => setText("outras_informacoes", e.target.value)}
                    placeholder="Informações relevantes não abordadas acima"
                    maxLength={2000}
                  />
                </Field>
                <Field label="Observações do profissional" htmlFor="anam-obs">
                  <Textarea
                    id="anam-obs"
                    rows={2}
                    value={observations}
                    onChange={(e) => setObservations(e.target.value)}
                    placeholder="Observações clínicas complementares"
                    maxLength={2000}
                  />
                </Field>
              </div>

              <div>
                <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Assinatura do termo</h5>
                <SegmentedControl
                  options={SIGNED_MODE_OPTIONS}
                  value={signedMode}
                  onChange={(v) => {
                    setSignedMode(v);
                    if (v !== "SCREEN") setSignature("");
                    setFormError(null);
                  }}
                  ariaLabel="Forma de assinatura da anamnese"
                />
                {signedMode === "SCREEN" ? (
                  <div className="mt-3 max-w-xl">
                    <SignaturePad value={signature} onChange={setSignature} disabled={saving} />
                  </div>
                ) : (
                  <p className="mt-2 text-[12px] text-muted">
                    {signedMode === "PAPER"
                      ? "A forma de assinatura será registrada como “papel”; a via física assinada deve ser arquivada no prontuário."
                      : "Rascunho: o registro será salvo sem data de assinatura. Para assinar depois, crie uma nova versão."}
                  </p>
                )}
              </div>

              {formError ? (
                <Callout tone="danger" title="Não foi possível salvar">
                  {formError}
                </Callout>
              ) : null}

              <div className="flex flex-wrap items-center justify-end gap-2">
                <Button variant="secondary" onClick={() => setFormOpen(false)} disabled={saving}>
                  Cancelar
                </Button>
                <Button onClick={() => void handleSave()} loading={saving}>
                  {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
                  Registrar anamnese
                </Button>
              </div>
            </div>
          </div>
        ) : null}
      </SectionCard>

      <div>
        <div className="mb-3 flex items-center gap-2">
          <History className="size-4 text-muted" aria-hidden="true" />
          <h3 className="text-[14px] font-semibold text-ink">Histórico de versões</h3>
          {records ? <Badge tone="neutral">{records.length} registro(s)</Badge> : null}
        </div>

        {error ? (
          <Callout tone="danger" title="Falha ao carregar a anamnese">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{error}</span>
              <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
                Tentar novamente
              </Button>
            </div>
          </Callout>
        ) : records === null && loading ? (
          <LoadingBlock label="Carregando anamnese..." />
        ) : records && records.length === 0 ? (
          <EmptyState
            icon={<ClipboardList className="size-5" aria-hidden="true" />}
            title="Nenhuma anamnese registrada"
            description={
              canManage
                ? "Preencha a primeira anamnese do paciente para documentar alergias, medicamentos e histórico clínico."
                : "Ainda não há anamnese registrada para este paciente."
            }
          />
        ) : (
          <div className="space-y-3">
            {(records ?? []).map((r, idx) => (
              <AnamnesisRecordCard
                key={r.id}
                record={r}
                defaultOpen={idx === 0}
                onGeneratePdf={canIssueDocuments ? () => void handleGeneratePdf(r) : undefined}
                pdfBusy={pdfBusyId === r.id}
                pdfDisabled={pdfBusyId !== null || !isActive}
              />
            ))}
          </div>
        )}
      </div>

      <DocumentViewerModal doc={viewerDoc} onClose={() => setViewerDoc(null)} />
    </div>
  );
}
