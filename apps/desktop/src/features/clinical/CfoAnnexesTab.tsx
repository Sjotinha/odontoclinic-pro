import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Ban,
  FilePlus2,
  FileText,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  Send,
  Trash2,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  Checkbox,
  Field,
  Input,
  LoadingBlock,
  Modal,
  SectionCard,
  Select,
  Switch,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { DraftBanner } from "../../components/DraftBanner";
import { clearDraftKey, useDraftSnapshot } from "../../lib/draft";
import { api, errorMessage } from "../../lib/ipc";
import {
  annexStatusLabel,
  annexStatusTone,
  capacityLabel,
  CERTIFICATE_KINDS,
  SIGNED_MODE_OPTIONS,
  SIGNER_TYPE_OPTIONS,
} from "../../lib/cfo";
import { formatDateTimeBR } from "../../lib/format";
import type {
  CfoAnnex,
  CfoAnnexInput,
  CfoAnnexIssueInput,
  CfoAnnexTemplate,
  Medication,
  Patient,
  PatientRetention,
  Session,
} from "../../lib/types";
import { DocumentViewerModal, type ViewerDocumentRef } from "../documents/DocumentViewerModal";
import { SignaturePad } from "./SignaturePad";

type Payload = Record<string, unknown>;

function todayIso(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

function sv(payload: Payload, key: string): string {
  const v = payload[key];
  if (typeof v === "string") return v;
  if (typeof v === "number") return String(v);
  return "";
}

function bv(payload: Payload, key: string): boolean {
  return payload[key] === true;
}

function cleanPayload(payload: Payload): Payload {
  return JSON.parse(JSON.stringify(payload)) as Payload;
}

function defaultPayload(type: string): Payload {
  const today = todayIso();
  switch (type) {
    case "CONTRACT":
      return {
        object: "",
        procedures: "",
        payment_terms: "",
        fine_percent_bps: 200,
        interest_percent_bps_month: 100,
        deadline_days: 30,
        guarantee_days: 90,
        forum_city: "",
        date: today,
        observations: "",
        witnesses: [
          { name: "", document: "" },
          { name: "", document: "" },
        ],
      };
    case "TCLE":
      return {
        procedure_name: "",
        specialty: "",
        indication: "",
        procedure_description: "",
        alternatives: "",
        risks: "",
        benefits: "",
        duration: "",
        care: "",
        questions: "",
        observations: "",
        date: today,
      };
    case "COMPLEMENTARY_EXAMS":
      return {
        record_date: today,
        exam_name: "",
        origin: "CLINIC",
        justification: "",
        interpretation: "",
        delivery_ack: false,
        notes: "",
        date: today,
      };
    case "IMAGING":
      return {
        record_date: today,
        kind: "",
        justification: "",
        storage_location: "",
        notes: "",
        date: today,
      };
    case "CERTIFICATE":
      return {
        certificate_kind: "DECLARACAO_COMPARECIMENTO_PACIENTE",
        purpose: "",
        date: today,
        time_start: "",
        time_end: "",
        period: "",
        absence_amount: "",
        absence_unit: "HOURS",
        has_cid: false,
        cid_code: "",
        rest_hours: "",
        absence_days: 0,
        absence_days_extenso: "",
        companion_name: "",
        companion_document: "",
        companion_relation: "",
        patient_condition: "",
        responsible_name: "",
        responsible_document: "",
        employer: "",
        observations: "",
      };
    case "PRESCRIPTION":
      return {
        prescription_type: "SIMPLES",
        medication: "",
        posology: "",
        instructions: "",
        notes: "",
        date: today,
      };
    case "REFERRAL":
      return {
        referral_kind: "MEDICAL",
        specialty: "",
        teeth_fdi: "",
        summary: "",
        procedure_name: "",
        anesthesia: "local",
        duration: "",
        return_intent: "WITH_RETURN",
        observations: "",
        date: today,
      };
    case "DELIVERY_RECEIPT":
      return {
        recipient_name: "",
        recipient_document: "",
        recipient_relation: "",
        delivery_means: "PHYSICAL",
        original_or_copy: "COPY",
        items: [{ document: "", details: "" }],
        notes: "",
        date: today,
      };
    case "IMAGE_AUTHORIZATION":
      return {
        subject_type: "ADULT",
        purposes: "",
        means: "",
        responsible_name: "",
        responsible_document: "",
        responsible_rg: "",
        responsible_estado_civil: "",
        responsible_address: "",
        minor_name: "",
        minor_rg: "",
        minor_document: "",
        estado_civil: "",
        rg: "",
        cpf: "",
        address: "",
        date: today,
      };
    default:
      return { date: today };
  }
}

/** Campos de texto controlados (definidos fora do componente para não perder foco). */
function PText({
  payload,
  onSet,
  k,
  label,
  placeholder,
  maxLength = 200,
  className,
  hint,
  type,
}: {
  payload: Payload;
  onSet: (key: string, value: unknown) => void;
  k: string;
  label: string;
  placeholder?: string;
  maxLength?: number;
  className?: string;
  hint?: string;
  type?: string;
}) {
  return (
    <Field label={label} htmlFor={`anx-${k}`} className={className} hint={hint}>
      <Input
        id={`anx-${k}`}
        type={type}
        value={sv(payload, k)}
        onChange={(e) => onSet(k, e.target.value)}
        placeholder={placeholder}
        maxLength={maxLength}
      />
    </Field>
  );
}

function PArea({
  payload,
  onSet,
  k,
  label,
  placeholder,
  rows = 3,
  className,
}: {
  payload: Payload;
  onSet: (key: string, value: unknown) => void;
  k: string;
  label: string;
  placeholder?: string;
  rows?: number;
  className?: string;
}) {
  return (
    <Field label={label} htmlFor={`anx-${k}`} className={className}>
      <Textarea
        id={`anx-${k}`}
        rows={rows}
        value={sv(payload, k)}
        onChange={(e) => onSet(k, e.target.value)}
        placeholder={placeholder}
        maxLength={6000}
      />
    </Field>
  );
}

function PSelect({
  payload,
  onSet,
  k,
  label,
  options,
  className,
}: {
  payload: Payload;
  onSet: (key: string, value: unknown) => void;
  k: string;
  label: string;
  options: { value: string; label: string }[];
  className?: string;
}) {
  return (
    <Field label={label} htmlFor={`anx-${k}`} className={className}>
      <Select id={`anx-${k}`} value={sv(payload, k)} onChange={(e) => onSet(k, e.target.value)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </Select>
    </Field>
  );
}

function PNum({
  payload,
  onNum,
  k,
  label,
  min,
  max,
  hint,
  placeholder,
  className,
}: {
  payload: Payload;
  onNum: (key: string, raw: string) => void;
  k: string;
  label: string;
  min?: number;
  max?: number;
  hint?: string;
  placeholder?: string;
  className?: string;
}) {
  return (
    <Field label={label} htmlFor={`anx-${k}`} hint={hint} className={className}>
      <Input
        id={`anx-${k}`}
        type="number"
        inputMode="numeric"
        min={min}
        max={max}
        value={sv(payload, k)}
        onChange={(e) => onNum(k, e.target.value)}
        placeholder={placeholder}
      />
    </Field>
  );
}

function PCheck({
  payload,
  onSet,
  k,
  label,
  className,
}: {
  payload: Payload;
  onSet: (key: string, value: unknown) => void;
  k: string;
  label: string;
  className?: string;
}) {
  return (
    <div className={`rounded-xl border border-border bg-surface p-3 ${className ?? ""}`}>
      <Checkbox checked={bv(payload, k)} onChange={(v) => onSet(k, v)} label={<span className="font-medium text-ink">{label}</span>} />
    </div>
  );
}

export function CfoAnnexesTab({
  patient,
  session,
  requestedType,
}: {
  patient: Patient;
  session: Session;
  requestedType?: { type: string; nonce: number } | null;
}) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canWrite = perms.includes("documents.issue");
  const canSeePdf = perms.includes("documents.view") || canWrite;

  const [templates, setTemplates] = useState<CfoAnnexTemplate[]>([]);
  const [list, setList] = useState<CfoAnnex[] | null>(null);
  const [retention, setRetention] = useState<PatientRetention | null>(null);
  const [retentionError, setRetentionError] = useState<string | null>(null);
  const [medications, setMedications] = useState<Medication[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);

  const [editingId, setEditingId] = useState<string | null>(null);
  const [annexType, setAnnexType] = useState("CONTRACT");
  const [title, setTitle] = useState("");
  const [payload, setPayload] = useState<Payload>(() => defaultPayload("CONTRACT"));
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const [issueFor, setIssueFor] = useState<CfoAnnex | null>(null);
  const [signedMode, setSignedMode] = useState("PAPER");
  const [signerType, setSignerType] = useState("PATIENT");
  const [signerName, setSignerName] = useState("");
  const [signerDocument, setSignerDocument] = useState("");
  const [witnessName, setWitnessName] = useState("");
  const [witnessDocument, setWitnessDocument] = useState("");
  const [fingerprintCollected, setFingerprintCollected] = useState(false);
  const [twoCopies, setTwoCopies] = useState(true);
  const [signatureData, setSignatureData] = useState("");
  const [patientSignatureData, setPatientSignatureData] = useState("");
  const [issuing, setIssuing] = useState(false);
  const [issueError, setIssueError] = useState<string | null>(null);
  const [allergyAck, setAllergyAck] = useState(false);

  const [revokeFor, setRevokeFor] = useState<CfoAnnex | null>(null);
  const [revokeReason, setRevokeReason] = useState("");
  const [revoking, setRevoking] = useState(false);
  const [revokeError, setRevokeError] = useState<string | null>(null);

  const [viewerDoc, setViewerDoc] = useState<ViewerDocumentRef | null>(null);
  const [draftTypeNonce, setDraftTypeNonce] = useState(0);

  const annexDraftType = draftTypeNonce ? `${annexType}:${draftTypeNonce}` : annexType;
  const annexDraftInitial = useMemo(() => ({ title: "", payload: defaultPayload(annexType) }), [annexDraftType]);
  const annexDraft = useDraftSnapshot(
    `anexo:${patient.id}:${editingId ?? "novo"}:${annexDraftType}`,
    annexDraftInitial,
    { title, payload },
    (d) => {
      setTitle(d.title ?? "");
      setPayload({ ...defaultPayload(annexType), ...(d.payload ?? {}) });
    },
    "anexo CFO",
  );
  const annexDraftKeyFor = (id: string | null, type: string, nonce = 0) =>
    `anexo:${patient.id}:${id ?? "novo"}:${nonce ? `${type}:${nonce}` : type}`;

  const fetchList = useCallback(async () => {
    const res = await api.cfoAnnexList(patient.id);
    setList(res);
  }, [patient.id]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setRetentionError(null);
    Promise.allSettled([
      api.cfoAnnexTemplates(),
      api.cfoAnnexList(patient.id),
      api.patientRetention(patient.id),
      api.medicationsList({ query: "", include_inactive: false }),
    ])
      .then(([tplRes, listRes, retRes, medRes]) => {
        if (cancelled) return;
        let firstError: string | null = null;
        if (tplRes.status === "fulfilled") setTemplates(tplRes.value);
        else firstError = firstError ?? errorMessage(tplRes.reason);
        if (listRes.status === "fulfilled") setList(listRes.value);
        else firstError = firstError ?? errorMessage(listRes.reason);
        if (retRes.status === "fulfilled") setRetention(retRes.value);
        else {
          setRetention(null);
          setRetentionError(errorMessage(retRes.reason));
        }
        if (medRes.status === "fulfilled") setMedications(medRes.value);
        if (firstError) setError(firstError);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [patient.id, reloadKey]);

  useEffect(() => {
    setEditingId(null);
    setPayload(defaultPayload(annexType));
    setTitle("");
    setFormError(null);
    setViewerDoc(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [patient.id]);

  // Atalho vindo do cabeçalho clínico (Prescrever, Atestado, TCLE, Encaminhar).
  useEffect(() => {
    if (!requestedType) return;
    setEditingId(null);
    setAnnexType(requestedType.type);
    setPayload(defaultPayload(requestedType.type));
    setTitle("");
    setFormError(null);
    setDraftTypeNonce((n) => n + 1);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestedType?.nonce]);

  const template = useMemo(() => templates.find((t) => t.annex_type === annexType), [templates, annexType]);
  const isActive = patient.active;
  const prescriptionHasAbbreviation = useMemo(() => {
    if (annexType !== "PRESCRIPTION") return false;
    const text = `${sv(payload, "posology")} ${sv(payload, "medication")}`.toLowerCase();
    return /\b(\d+\s*\/\s*\d+\s*h|bid|tid|qid|qd|qhs|prn|ac|pc|vo|ev)\b/.test(text);
  }, [annexType, payload]);

  const setValue = useCallback((key: string, value: unknown) => {
    setPayload((prev) => ({ ...prev, [key]: value }));
    setFormError(null);
  }, []);

  const setNumber = useCallback((key: string, raw: string) => {
    setPayload((prev) => {
      const next = { ...prev };
      if (raw.trim() === "") {
        delete next[key];
      } else {
        const n = Number(raw.replace(",", "."));
        next[key] = Number.isFinite(n) ? Math.round(n) : raw;
      }
      return next;
    });
  }, []);

  const startNew = (type?: string) => {
    const t = type ?? annexType;
    annexDraft.clearDraft();
    clearDraftKey(annexDraftKeyFor(null, t));
    setEditingId(null);
    setAnnexType(t);
    setTitle("");
    setPayload(defaultPayload(t));
    setFormError(null);
    setDraftTypeNonce((n) => n + 1);
  };

  const startEdit = (annex: CfoAnnex) => {
    annexDraft.clearDraft();
    clearDraftKey(annexDraftKeyFor(annex.id, annex.annex_type));
    setEditingId(annex.id);
    setAnnexType(annex.annex_type);
    setTitle(annex.title);
    setPayload({ ...defaultPayload(annex.annex_type), ...annex.payload });
    setFormError(null);
    setDraftTypeNonce((n) => n + 1);
    window.scrollTo({ top: 0, behavior: "smooth" });
  };

  const handleSave = async () => {
    if (!canWrite || saving) return;
    setFormError(null);
    if (!isActive) {
      setFormError("Paciente arquivado não pode receber novos anexos CFO.");
      return;
    }
    const input: CfoAnnexInput = {
      id: editingId,
      patient_id: patient.id,
      dentist_id: session.user?.dentist_id ?? null,
      annex_type: annexType,
      title: title.trim(),
      payload: cleanPayload(payload),
    };
    setSaving(true);
    try {
      const res = await api.cfoAnnexSave(input);
      toast.success(editingId ? "Rascunho do anexo atualizado." : "Rascunho do anexo salvo.");
      annexDraft.clearDraft();
      setEditingId(res.id);
      setTitle(res.title);
      setPayload({ ...defaultPayload(res.annex_type), ...res.payload });
      setDraftTypeNonce((n) => n + 1);
      await fetchList();
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const openIssue = (annex: CfoAnnex) => {
    setIssueFor(annex);
    setSignedMode("PAPER");
    const policy = retention?.signature_policy;
    setSignerType(policy?.capacity === "UNDER_16" ? "RESPONSIBLE" : policy?.capacity === "BETWEEN_16_18" ? "PATIENT_RESPONSIBLE" : "PATIENT");
    setSignerName("");
    setSignerDocument("");
    setWitnessName("");
    setWitnessDocument("");
    setFingerprintCollected(false);
    setTwoCopies(annex.annex_type !== "DELIVERY_RECEIPT");
    setSignatureData("");
    setPatientSignatureData("");
    setAllergyAck(false);
    setIssueError(null);
  };

  const issueAllergies =
    issueFor?.annex_type === "PRESCRIPTION"
      ? patient.alerts.filter((a) => a.ativo && a.tipo.toUpperCase() === "ALERGIA")
      : [];

  const submitIssue = async () => {
    if (!issueFor || issuing) return;
    setIssueError(null);
    if (issueAllergies.length > 0 && !allergyAck) {
      setIssueError("Confirme a ciência do alerta de alergia antes de emitir a prescrição.");
      return;
    }
    if (signedMode === "NONE") {
      setIssueError("A emissão final exige assinatura em papel ou na tela.");
      return;
    }
    if (signedMode === "SCREEN") {
      const needsPatient = ["CONTRACT", "TCLE", "IMAGE_AUTHORIZATION", "CERTIFICATE", "DELIVERY_RECEIPT"].includes(
        issueFor.annex_type,
      );
      if (!signatureData.startsWith("data:image/png;base64,")) {
        setIssueError("Desenhe a assinatura do profissional na tela ou selecione a assinatura em papel.");
        return;
      }
      if (needsPatient && !patientSignatureData.startsWith("data:image/png;base64,")) {
        setIssueError("Desenhe a assinatura do paciente/responsável legal na tela.");
        return;
      }
    }
    if (signedMode !== "NONE" && signerType === "A_ROGO") {
      if (!signerName.trim() || !witnessName.trim() || !witnessDocument.trim() || !fingerprintCollected) {
        setIssueError("Assinatura a rogo exige signatário, testemunha (nome e documento) e impressão digital do paciente.");
        return;
      }
    }
    const input: CfoAnnexIssueInput = {
      id: issueFor.id,
      signed_mode: signedMode,
      signature_data: signatureData,
      patient_signature_data: patientSignatureData,
      signer_type: signerType,
      signer_name: signerName.trim(),
      signer_document: signerDocument.trim(),
      witness_name: witnessName.trim(),
      witness_document: witnessDocument.trim(),
      fingerprint_collected: fingerprintCollected,
      two_copies: twoCopies,
      allergy_acknowledged: allergyAck,
    };
    setIssuing(true);
    try {
      const res = await api.cfoAnnexIssue(input);
      toast.success(
        res.annex_type === "IMAGE_AUTHORIZATION"
          ? "Autorização de imagem emitida e ativada."
          : "Anexo emitido em PDF imutável e arquivado.",
      );
      setIssueFor(null);
      await fetchList();
      if (res.issued_document_id) {
        setViewerDoc({ id: res.issued_document_id, title: res.title, patient_name: res.patient_name, category: res.annex_type });
      }
    } catch (err) {
      setIssueError(errorMessage(err));
    } finally {
      setIssuing(false);
    }
  };

  const submitRevoke = async () => {
    if (!revokeFor || revoking) return;
    setRevokeError(null);
    if (!revokeReason.trim()) {
      setRevokeError("Informe o motivo da revogação.");
      return;
    }
    setRevoking(true);
    try {
      await api.cfoAnnexRevoke({ id: revokeFor.id, reason: revokeReason.trim() });
      toast.success("Revogação registrada com motivo, data e autoria.");
      setRevokeFor(null);
      setRevokeReason("");
      await fetchList();
    } catch (err) {
      setRevokeError(errorMessage(err));
    } finally {
      setRevoking(false);
    }
  };

  const openIssuedPdf = (annex: CfoAnnex) => {
    if (!annex.issued_document_id) return;
    setViewerDoc({ id: annex.issued_document_id, title: annex.title, patient_name: annex.patient_name, category: annex.annex_type });
  };

  const certKind = sv(payload, "certificate_kind");
  const isAtestado = ["ATESTADO", "ATESTADO_CID", "ATESTADO_MENOR"].includes(certKind);
  const isMinorCert = certKind === "ATESTADO_MENOR";
  const isCompanion = certKind === "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE";
  const isFollowup = certKind === "DECLARACAO_ACOMPANHAMENTO";
  const isWorkDecl = certKind === "DECLARACAO_TRABALHO";

  const witnesses = Array.isArray(payload.witnesses) ? (payload.witnesses as Record<string, unknown>[]) : [];
  const setWitness = (idx: number, key: "name" | "document", value: string) => {
    const next = [0, 1].map((i) => ({ name: "", document: "", ...(witnesses[i] ?? {}) }));
    next[idx] = { ...next[idx], [key]: value };
    setValue("witnesses", next);
  };
  const deliveryItems = Array.isArray(payload.items) ? (payload.items as Record<string, unknown>[]) : [];
  const setDeliveryItems = (items: Record<string, unknown>[]) => setValue("items", items);
  const updateDeliveryItem = (idx: number, key: "document" | "details", value: string) => {
    const next = deliveryItems.map((it) => ({ ...it }));
    while (next.length <= idx) next.push({ document: "", details: "" });
    next[idx] = { ...next[idx], [key]: value };
    setDeliveryItems(next);
  };

  if (loading && list === null && !error) {
    return <LoadingBlock label="Carregando modelos e anexos CFO..." />;
  }

  if (error && list === null) {
    return (
      <Callout tone="danger" title="Falha ao carregar os anexos CFO">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <span>{error}</span>
          <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
            Tentar novamente
          </Button>
        </div>
      </Callout>
    );
  }

  return (
    <div className="space-y-4">
      {!isActive ? (
        <Callout tone="warning" title="Paciente arquivado">
          Novos anexos e emissões estão bloqueados enquanto o paciente estiver arquivado. Documentos já emitidos permanecem
          consultáveis.
        </Callout>
      ) : null}
      {!canWrite ? (
        <Callout tone="primary" title="Somente leitura">
          Seu perfil não possui permissão para criar ou emitir anexos CFO (requer documentos: emitir). Você pode consultar os
          anexos e PDFs já emitidos.
        </Callout>
      ) : null}

      {/* Editor de anexo */}
      {canWrite ? (
        <SectionCard
          icon={<FilePlus2 className="size-[18px]" aria-hidden="true" />}
          title={editingId ? "Editar rascunho de anexo CFO" : "Novo anexo CFO"}
          subtitle="Modelos dos Anexos 2 a 10 do Manual do Prontuário do Paciente (CFO, 2026) — os dados ficam estruturados e o PDF é imutável após a emissão"
          tone="accent"
          actions={
            <>
              <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading}>
                {!loading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
                Atualizar
              </Button>
              {editingId ? (
                <Button variant="secondary" size="sm" onClick={() => startNew(annexType)} disabled={saving}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Novo rascunho
                </Button>
              ) : null}
            </>
          }
        >
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Tipo de anexo" htmlFor="anx-type">
              <Select
                id="anx-type"
                value={annexType}
                disabled={editingId !== null}
                onChange={(e) => {
                  const t = e.target.value;
                  setAnnexType(t);
                  setPayload(defaultPayload(t));
                  setTitle("");
                  setFormError(null);
                }}
              >
                {templates.map((t) => (
                  <option key={t.annex_type} value={t.annex_type}>
                    {t.label}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Título do documento" htmlFor="anx-title" hint="Deixe vazio para usar o nome padrão do anexo.">
              <Input
                id="anx-title"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={template?.label ?? "Título"}
                maxLength={160}
              />
            </Field>
          </div>

          {template ? (
            <>
              <p className="mt-2 text-[12px] text-muted">{template.description}</p>
              {template.editor_notes.length > 0 ? (
                <Callout tone="primary" icon={<AlertTriangle className="size-4" aria-hidden="true" />} title="Observações do modelo — apenas no editor (nunca saem no PDF)">
                  <ul className="list-disc space-y-1 pl-4 text-[12px]">
                    {template.editor_notes.map((n, i) => (
                      <li key={i}>{n}</li>
                    ))}
                  </ul>
                </Callout>
              ) : null}
            </>
          ) : null}

          <DraftBanner
            restored={annexDraft.restored}
            onDiscard={annexDraft.discardDraft}
            label="Rascunho do anexo CFO recuperado"
            description="Os dados preenchidos foram preservados após bloqueio ou saída da tela. Revise antes de salvar ou emitir."
            className="mt-4"
          />

          <div className="mt-4 space-y-4">
            {annexType === "CONTRACT" ? (
              <>
                <PArea payload={payload} onSet={setValue} k="object" label="Objeto do contrato" placeholder="Tratamento odontológico indicado após avaliação clínica" rows={2} />
                <PArea payload={payload} k="procedures" onSet={setValue} label="Procedimentos contratados" placeholder="Liste os procedimentos, dentes e materiais previstos" rows={3} />
                <div className="grid gap-3 sm:grid-cols-3">
                  <PNum payload={payload} onNum={setNumber} k="total_value_cents" label="Valor total (centavos)" min={0} hint="Ex.: 150000 = R$ 1.500,00" />
                  <PNum payload={payload} onNum={setNumber} k="fine_percent_bps" label="Multa por atraso (%)" min={0} max={100} hint="Em pontos-base: 200 = 2%" />
                  <PNum payload={payload} onNum={setNumber} k="interest_percent_bps_month" label="Juros ao mês (%)" min={0} max={100} hint="Em pontos-base: 100 = 1%" />
                  <PNum payload={payload} onNum={setNumber} k="deadline_days" label="Prazo de conclusão (dias)" min={0} />
                  <PNum payload={payload} onNum={setNumber} k="guarantee_days" label="Garantia (dias)" min={0} />
                  <PText payload={payload} onSet={setValue} k="forum_city" label="Comarca do foro" placeholder="Ex.: São Paulo/SP" />
                </div>
                <PArea payload={payload} onSet={setValue} k="payment_terms" label="Forma de pagamento" placeholder="Ex.: entrada + parcelas, formas aceitas, vencimentos" rows={2} />
                <div>
                  <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Testemunhas (opcional)</h5>
                  <div className="grid gap-3 sm:grid-cols-2">
                    {[0, 1].map((idx) => (
                      <div key={idx} className="rounded-xl border border-border bg-surface p-3">
                        <p className="mb-2 text-[11.5px] font-semibold text-ink-soft">Testemunha {idx + 1}</p>
                        <div className="grid gap-2">
                          <Input value={String(witnesses[idx]?.name ?? "")} onChange={(e) => setWitness(idx, "name", e.target.value)} placeholder="Nome completo" aria-label={`Nome da testemunha ${idx + 1}`} maxLength={160} />
                          <Input value={String(witnesses[idx]?.document ?? "")} onChange={(e) => setWitness(idx, "document", e.target.value)} placeholder="CPF / RG" aria-label={`Documento da testemunha ${idx + 1}`} maxLength={30} />
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
                <PArea payload={payload} onSet={setValue} k="observations" label="Observações / disposições gerais" rows={2} />
                <PText payload={payload} onSet={setValue} k="date" label="Data do contrato" type="date" />
              </>
            ) : null}

            {annexType === "TCLE" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-2">
                  <PText payload={payload} onSet={setValue} k="procedure_name" label="Procedimento indicado" placeholder="Ex.: exodontia do dente 38" />
                  <PText payload={payload} onSet={setValue} k="specialty" label="Especialidade" placeholder="Ex.: Cirurgia bucomaxilofacial" />
                </div>
                <PArea payload={payload} onSet={setValue} k="indication" label="1. Diagnóstico e indicação clínica" rows={2} />
                <PArea payload={payload} onSet={setValue} k="procedure_description" label="2. Descrição do procedimento e anestesia" rows={2} />
                <PArea payload={payload} onSet={setValue} k="alternatives" label="3. Alternativas de tratamento" rows={2} />
                <PArea payload={payload} onSet={setValue} k="risks" label="4. Riscos e possíveis complicações" rows={3} />
                <div className="grid gap-3 sm:grid-cols-2">
                  <PArea payload={payload} onSet={setValue} k="benefits" label="5. Benefícios esperados" rows={2} />
                  <PArea payload={payload} onSet={setValue} k="duration" label="6. Duração e retornos" rows={2} />
                </div>
                <PArea payload={payload} onSet={setValue} k="care" label="7. Cuidados e orientações" rows={2} />
                <PArea payload={payload} onSet={setValue} k="questions" label="Perguntas e esclarecimentos" rows={2} />
                <PArea payload={payload} onSet={setValue} k="observations" label="8. Observações" rows={2} />
                <PText payload={payload} onSet={setValue} k="date" label="Data" type="date" />
              </>
            ) : null}

            {annexType === "COMPLEMENTARY_EXAMS" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-2">
                  <PText payload={payload} onSet={setValue} k="exam_name" label="Exame" placeholder="Ex.: radiografia panorâmica, tomografia, exame laboratorial" />
                  <PText payload={payload} onSet={setValue} k="record_date" label="Data do registro" type="date" />
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="origin"
                    label="Origem do exame"
                    options={[
                      { value: "CLINIC", label: "Solicitado pela clínica" },
                      { value: "PATIENT", label: "Trazido pelo paciente" },
                    ]}
                  />
                  <PText payload={payload} onSet={setValue} k="date" label="Data do documento" type="date" />
                </div>
                <PArea payload={payload} onSet={setValue} k="justification" label="Justificativa clínica" rows={2} />
                <PArea payload={payload} onSet={setValue} k="interpretation" label="Resultado / interpretação clínica" rows={3} />
                <PArea payload={payload} onSet={setValue} k="notes" label="Observações" rows={2} />
                <PCheck payload={payload} onSet={setValue} k="delivery_ack" label="Entrega / ciência do resultado registrada ao paciente" />
              </>
            ) : null}

            {annexType === "IMAGING" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-2">
                  <PText payload={payload} onSet={setValue} k="kind" label="Tipo de imagem / registro" placeholder="Ex.: fotografia intraoral, escaneamento, enceramento" />
                  <PText payload={payload} onSet={setValue} k="record_date" label="Data do registro" type="date" />
                  <PText payload={payload} onSet={setValue} k="storage_location" label="Local de guarda / armazenamento" placeholder="Ex.: pasta física, servidor da clínica" />
                  <PText payload={payload} onSet={setValue} k="date" label="Data do documento" type="date" />
                </div>
                <PArea payload={payload} onSet={setValue} k="justification" label="Justificativa clínica" rows={2} />
                <PArea payload={payload} onSet={setValue} k="notes" label="Observações" rows={2} />
              </>
            ) : null}

            {annexType === "CERTIFICATE" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-2">
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="certificate_kind"
                    label="Tipo de documento (modelo do Anexo 6)"
                    options={CERTIFICATE_KINDS.map((k) => ({ value: k.code, label: k.label }))}
                  />
                  <PText payload={payload} onSet={setValue} k="purpose" label="Fim específico (obrigatório)" placeholder="Ex.: trabalhista, escolar, desportivo, acompanhamento" />
                  <PText payload={payload} onSet={setValue} k="date" label="Data do atendimento" type="date" />
                  <PText payload={payload} onSet={setValue} k="period" label="Período" placeholder="Ex.: manhã, tarde, integral" />
                  <PText payload={payload} onSet={setValue} k="time_start" label="Hora inicial" placeholder="08:00" maxLength={10} />
                  <PText payload={payload} onSet={setValue} k="time_end" label="Hora final" placeholder="11:30" maxLength={10} />
                </div>

                {isMinorCert ? (
                  <>
                    <div className="grid gap-3 sm:grid-cols-2">
                      <PText payload={payload} onSet={setValue} k="responsible_name" label="Nome do Responsável Legal" />
                      <PText payload={payload} onSet={setValue} k="responsible_document" label="Documento do Responsável Legal" />
                      <PNum payload={payload} onNum={setNumber} k="absence_days" label="Dias de repouso" min={0} max={365} />
                      <PText
                        payload={payload}
                        onSet={setValue}
                        k="absence_days_extenso"
                        label="Dias por extenso (obrigatório)"
                        placeholder="Ex.: três"
                      />
                      <PText
                        payload={payload}
                        onSet={setValue}
                        k="cid_code"
                        label="Código CID-11 (obrigatório)"
                        placeholder="Ex.: DA08.0"
                        maxLength={20}
                      />
                    </div>
                  </>
                ) : isAtestado ? (
                  <>
                    <div className="grid gap-3 sm:grid-cols-2">
                      <PText
                        payload={payload}
                        onSet={setValue}
                        k="absence_amount"
                        label="Tempo de afastamento por extenso (obrigatório)"
                        placeholder="Ex.: 2 (dois) dias"
                      />
                      <PSelect
                        payload={payload}
                        onSet={setValue}
                        k="absence_unit"
                        label="Unidade do afastamento"
                        options={[
                          { value: "HOURS", label: "Horas" },
                          { value: "DAYS", label: "Dias" },
                        ]}
                      />
                      <PText
                        payload={payload}
                        onSet={setValue}
                        k="cid_code"
                        label="Código CID-11 (obrigatório)"
                        placeholder="Ex.: DA08.0"
                        maxLength={20}
                      />
                      <PText payload={payload} onSet={setValue} k="rest_hours" label="Repouso recomendado (horas)" placeholder="Ex.: 24" maxLength={20} />
                    </div>
                  </>
                ) : null}

                {isCompanion ? (
                  <div className="grid gap-3 sm:grid-cols-3">
                    <PText payload={payload} onSet={setValue} k="companion_name" label="Nome do acompanhante (obrigatório)" />
                    <PText payload={payload} onSet={setValue} k="companion_document" label="Documento do acompanhante" />
                    <PText payload={payload} onSet={setValue} k="companion_relation" label="Parentesco / relação" />
                    <PText payload={payload} onSet={setValue} k="patient_condition" label="Condição do paciente (se menor, idoso ou incapaz)" className="sm:col-span-3" />
                  </div>
                ) : null}

                {isFollowup ? (
                  <div className="grid gap-3 sm:grid-cols-2">
                    <PText payload={payload} onSet={setValue} k="responsible_name" label="Nome do Responsável Legal" />
                    <PText payload={payload} onSet={setValue} k="responsible_document" label="Documento do Responsável Legal" />
                  </div>
                ) : null}

                {isWorkDecl ? (
                  <PText payload={payload} onSet={setValue} k="employer" label="Empresa / empregador" placeholder="Nome da empresa" />
                ) : null}

                <PArea payload={payload} onSet={setValue} k="observations" label="Observações" rows={2} />
              </>
            ) : null}

            {annexType === "PRESCRIPTION" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-2">
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="prescription_type"
                    label="Tipo de receita"
                    options={[
                      { value: "SIMPLES", label: "Receituário simples" },
                      { value: "CONTROLE_ESPECIAL", label: "Receituário de controle especial (Notificação B em 2 vias)" },
                    ]}
                  />
                  <PText payload={payload} onSet={setValue} k="date" label="Data" type="date" />
                </div>
                {medications.length > 0 ? (
                  <Field
                    label="Selecionar do catálogo de medicamentos"
                    htmlFor="anx-medication-catalog"
                    hint="Preenche o medicamento e a posologia com o texto do catálogo; revise antes de salvar."
                  >
                    <Select
                      id="anx-medication-catalog"
                      value=""
                      onChange={(e) => {
                        const med = medications.find((m) => m.id === e.target.value);
                        if (!med) return;
                        const label = [med.name, med.concentration].filter(Boolean).join(" ");
                        setPayload((prev) => ({
                          ...prev,
                          medication: label,
                          posology: med.recipe_extenso || sv(prev, "posology"),
                        }));
                        setFormError(null);
                      }}
                    >
                      <option value="">Escolha um medicamento do catálogo...</option>
                      {medications.map((m) => (
                        <option key={m.id} value={m.id}>
                          {m.name}
                          {m.concentration ? ` — ${m.concentration}` : ""}
                          {m.presentation ? ` (${m.presentation})` : ""}
                        </option>
                      ))}
                    </Select>
                  </Field>
                ) : null}
                <PText payload={payload} onSet={setValue} k="medication" label="Medicamento" placeholder="Ex.: Amoxicilina 500 mg — 21 cápsulas" />
                <PArea payload={payload} onSet={setValue} k="posology" label="Posologia" placeholder="Ex.: Tomar 1 cápsula de 8 em 8 horas por 7 dias." rows={2} />
                {prescriptionHasAbbreviation ? (
                  <Callout tone="warning" title="Possível abreviação na posologia">
                    Evite abreviaturas (ex.: 8/8h, 12/12h, bid, tid, qd). Escreva a posologia por extenso para reduzir erros de
                    interpretação.
                  </Callout>
                ) : null}
                {sv(payload, "prescription_type") === "CONTROLE_ESPECIAL" ? (
                  <Callout tone="accent" title="Controle especial">
                    A emissão gera Notificação de Receita B e receituário em 2 vias. Confirme que o endereço do paciente está
                    completo no cadastro.
                  </Callout>
                ) : null}
                <PArea payload={payload} onSet={setValue} k="instructions" label="Orientações" rows={2} />
                <PArea payload={payload} onSet={setValue} k="notes" label="Observações" rows={2} />
              </>
            ) : null}

            {annexType === "REFERRAL" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-2">
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="referral_kind"
                    label="Tipo de encaminhamento"
                    options={[
                      { value: "MEDICAL", label: "Encaminhamento médico (avaliação / parecer)" },
                      { value: "DENTAL", label: "Encaminhamento odontológico especializado" },
                    ]}
                  />
                  <PText payload={payload} onSet={setValue} k="specialty" label="Especialidade / área (obrigatório)" placeholder="Ex.: Cardiologia, Ortodontia" />
                  <PText payload={payload} onSet={setValue} k="procedure_name" label="Procedimento odontológico planejado (obrigatório)" placeholder="Ex.: exodontia de terceiro molar incluso" />
                  <PText payload={payload} onSet={setValue} k="teeth_fdi" label="Dentes / regiões (FDI)" placeholder="Ex.: 38, 48" />
                  <PText payload={payload} onSet={setValue} k="anesthesia" label="Anestesia" placeholder="Ex.: local" />
                  <PText payload={payload} onSet={setValue} k="duration" label="Duração aproximada (horas)" placeholder="Ex.: 1" />
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="return_intent"
                    label="Retorno"
                    options={[
                      { value: "WITH_RETURN", label: "Com retorno ao profissional assistente" },
                      { value: "WITHOUT_RETURN", label: "Sem retorno (paciente fica com o destinatário)" },
                    ]}
                  />
                  <PText payload={payload} onSet={setValue} k="date" label="Data" type="date" />
                </div>
                <PArea payload={payload} onSet={setValue} k="summary" label="Resumo clínico / achados da anamnese (obrigatório)" rows={3} />
                <PArea payload={payload} onSet={setValue} k="observations" label="Observações" rows={2} />
              </>
            ) : null}

            {annexType === "DELIVERY_RECEIPT" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-3">
                  <PText payload={payload} onSet={setValue} k="recipient_name" label="Nome do recebedor (obrigatório)" />
                  <PText payload={payload} onSet={setValue} k="recipient_document" label="Documento do recebedor" />
                  <PText payload={payload} onSet={setValue} k="recipient_relation" label="Relação com o paciente" placeholder="Ex.: paciente, mãe, responsável legal" />
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="delivery_means"
                    label="Meio de entrega"
                    options={[
                      { value: "PHYSICAL", label: "Meio físico" },
                      { value: "DIGITAL", label: "Arquivo digital" },
                      { value: "EMAIL", label: "Correio eletrônico (e-mail)" },
                    ]}
                  />
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="original_or_copy"
                    label="Natureza"
                    options={[
                      { value: "COPY", label: "Cópia" },
                      { value: "ORIGINAL", label: "Documento original" },
                    ]}
                  />
                  <PText payload={payload} onSet={setValue} k="date" label="Data da entrega" type="date" />
                </div>
                <div>
                  <div className="mb-2 flex items-center justify-between gap-2">
                    <h5 className="text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Itens entregues (ao menos 1)</h5>
                    <Button variant="secondary" size="sm" onClick={() => setDeliveryItems([...deliveryItems, { document: "", details: "" }])}>
                      <Plus className="size-3.5" aria-hidden="true" />
                      Adicionar item
                    </Button>
                  </div>
                  <div className="space-y-2">
                    {deliveryItems.map((it, idx) => (
                      <div key={idx} className="grid gap-2 rounded-xl border border-border bg-surface p-3 sm:grid-cols-[1fr_1fr_auto]">
                        <Input
                          value={String(it.document ?? "")}
                          onChange={(e) => updateDeliveryItem(idx, "document", e.target.value)}
                          placeholder="Documento (ex.: radiografia panorâmica, modelo de estudo)"
                          aria-label={`Item ${idx + 1} — documento`}
                          maxLength={200}
                        />
                        <Input
                          value={String(it.details ?? "")}
                          onChange={(e) => updateDeliveryItem(idx, "details", e.target.value)}
                          placeholder="Detalhes (ex.: 1 via, arquivo PDF, caixa superior)"
                          aria-label={`Item ${idx + 1} — detalhes`}
                          maxLength={200}
                        />
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => setDeliveryItems(deliveryItems.filter((_, i) => i !== idx))}
                          disabled={deliveryItems.length <= 1}
                          aria-label={`Remover item ${idx + 1}`}
                        >
                          <Trash2 className="size-3.5" aria-hidden="true" />
                        </Button>
                      </div>
                    ))}
                  </div>
                </div>
                <PArea payload={payload} onSet={setValue} k="notes" label="Observações" rows={2} />
              </>
            ) : null}

            {annexType === "IMAGE_AUTHORIZATION" ? (
              <>
                <div className="grid gap-3 sm:grid-cols-2">
                  <PSelect
                    payload={payload}
                    onSet={setValue}
                    k="subject_type"
                    label="Titular da autorização"
                    options={[
                      { value: "ADULT", label: "Paciente maior de idade" },
                      { value: "MINOR", label: "Paciente menor de 18 anos (assinatura do Responsável Legal)" },
                    ]}
                  />
                  <PText payload={payload} onSet={setValue} k="date" label="Data" type="date" />
                </div>
                <PArea payload={payload} onSet={setValue} k="purposes" label="Finalidades específicas (obrigatório)" placeholder="Ex.: divulgação de caso clínico em redes sociais e site da clínica, sem identificação" rows={2} />
                <PArea payload={payload} onSet={setValue} k="means" label="Meios de divulgação (obrigatório)" placeholder="Ex.: Instagram, site institucional, materiais educativos" rows={2} />
                {sv(payload, "subject_type") === "MINOR" ? (
                  <>
                    <div className="grid gap-3 sm:grid-cols-2">
                      <PText payload={payload} onSet={setValue} k="responsible_name" label="Nome do Responsável Legal (obrigatório)" />
                      <PText payload={payload} onSet={setValue} k="responsible_document" label="CPF do Responsável Legal" />
                      <PText payload={payload} onSet={setValue} k="responsible_rg" label="RG do Responsável Legal" />
                      <PText payload={payload} onSet={setValue} k="responsible_estado_civil" label="Estado civil do Responsável Legal" />
                      <PText payload={payload} onSet={setValue} k="minor_name" label="Nome do paciente menor" className="sm:col-span-2" placeholder={patient.nome_completo} />
                      <PText payload={payload} onSet={setValue} k="minor_rg" label="RG do paciente menor" />
                      <PText payload={payload} onSet={setValue} k="minor_document" label="CPF do paciente menor" />
                      <PText payload={payload} onSet={setValue} k="responsible_address" label="Endereço do Responsável Legal" className="sm:col-span-2" />
                    </div>
                  </>
                ) : (
                  <div className="grid gap-3 sm:grid-cols-2">
                    <PText payload={payload} onSet={setValue} k="estado_civil" label="Estado civil" placeholder="Ex.: solteiro(a)" />
                    <PText payload={payload} onSet={setValue} k="rg" label="RG" />
                    <PText payload={payload} onSet={setValue} k="cpf" label="CPF" />
                    <PText payload={payload} onSet={setValue} k="address" label="Endereço" className="sm:col-span-2" />
                  </div>
                )}
                <Callout tone="primary" title="Revogação a qualquer tempo">
                  A autorização pode ser revogada a qualquer tempo; registre a revogação no anexo emitido para que a clínica deixe de
                  usar os dados e, quando possível, remova publicações autorizadas.
                </Callout>
              </>
            ) : null}

            {formError ? (
              <Callout tone="danger" title="Não foi possível salvar o rascunho">
                {formError}
              </Callout>
            ) : null}

            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3">
              <span className="text-[11.5px] text-muted">
                {editingId
                  ? "Rascunho em edição — após a emissão o documento se torna imutável."
                  : "Salve como rascunho; a emissão em PDF ocorre na lista de anexos abaixo."}
              </span>
              <div className="flex flex-wrap gap-2">
                {editingId ? (
                  <Button variant="secondary" onClick={() => startNew(annexType)} disabled={saving}>
                    Limpar
                  </Button>
                ) : null}
                <Button onClick={() => void handleSave()} loading={saving} disabled={!canWrite || !isActive}>
                  {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
                  Salvar rascunho
                </Button>
              </div>
            </div>
          </div>
        </SectionCard>
      ) : null}

      {/* Lista de anexos */}
      <SectionCard
        icon={<FileText className="size-[18px]" aria-hidden="true" />}
        title="Anexos CFO do paciente"
        subtitle="Rascunhos, documentos emitidos, autorizações ativas e revogações"
        tone="primary"
      >
        {list && list.length === 0 ? (
          <p className="rounded-xl border border-dashed border-border px-4 py-6 text-center text-[12.5px] text-muted">
            {canWrite
              ? "Nenhum anexo CFO registrado. Escolha um modelo acima e salve o primeiro rascunho."
              : "Nenhum anexo CFO registrado para este paciente."}
          </p>
        ) : (
          <ul className="space-y-2.5">
            {(list ?? []).map((annex) => {
              const isDraft = annex.status === "DRAFT";
              const canRevoke = (annex.status === "ISSUED" || annex.status === "ACTIVE") && canWrite;
              const canEdit = isDraft && canWrite && isActive;
              const issuedMeta = annex.payload._issue as Record<string, unknown> | undefined;
              const revokedMeta = annex.payload._revocation as Record<string, unknown> | undefined;
              return (
                <li key={annex.id} className="rounded-2xl border border-border bg-surface p-3.5">
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <h4 className="text-[13px] font-semibold text-ink">{annex.title}</h4>
                        <Badge tone={annexStatusTone(annex.status)}>{annexStatusLabel(annex.status)}</Badge>
                        <span className="text-[11px] text-muted">{annex.annex_label}</span>
                      </div>
                      <p className="mt-1 text-[11.5px] text-muted">
                        Criado em {formatDateTimeBR(annex.created_at)}
                        {annex.created_by_name ? ` por ${annex.created_by_name}` : ""}
                        {issuedMeta && typeof issuedMeta.issued_at === "string"
                          ? ` · emitido em ${formatDateTimeBR(issuedMeta.issued_at)}${typeof issuedMeta.issued_by_name === "string" ? ` por ${issuedMeta.issued_by_name}` : ""}`
                          : ""}
                      </p>
                      {revokedMeta ? (
                        <p className="mt-1 rounded-lg border border-danger-border bg-danger-50 px-2 py-1 text-[11.5px] text-danger">
                          Revogado em {typeof revokedMeta.revoked_at === "string" ? formatDateTimeBR(revokedMeta.revoked_at) : "—"}
                          {typeof revokedMeta.revoked_by_name === "string" ? ` por ${revokedMeta.revoked_by_name}` : ""}:{" "}
                          {String(revokedMeta.reason ?? "")}
                        </p>
                      ) : null}
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      {canEdit ? (
                        <Button variant="secondary" size="sm" onClick={() => startEdit(annex)} disabled={saving}>
                          <Pencil className="size-3.5" aria-hidden="true" />
                          Editar
                        </Button>
                      ) : null}
                      {isDraft && canWrite ? (
                        <Button size="sm" onClick={() => openIssue(annex)} disabled={!isActive}>
                          <Send className="size-3.5" aria-hidden="true" />
                          Emitir PDF
                        </Button>
                      ) : null}
                      {annex.issued_document_id && canSeePdf ? (
                        <Button variant="secondary" size="sm" onClick={() => openIssuedPdf(annex)}>
                          <FileText className="size-3.5" aria-hidden="true" />
                          Abrir PDF
                        </Button>
                      ) : null}
                      {canRevoke ? (
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => {
                            setRevokeFor(annex);
                            setRevokeReason("");
                            setRevokeError(null);
                          }}
                        >
                          <Ban className="size-3.5" aria-hidden="true" />
                          Revogar
                        </Button>
                      ) : null}
                    </div>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </SectionCard>

      {/* Modal de emissão */}
      <Modal
        open={issueFor !== null}
        onClose={() => {
          if (!issuing) setIssueFor(null);
        }}
        title={issueFor ? `Emitir ${issueFor.title}` : "Emitir anexo"}
        description="A emissão gera PDF imutável com hash SHA-256, arquiva o documento e registra auditoria."
        size="lg"
        footer={
          <div className="flex flex-wrap justify-end gap-2">
            <Button variant="secondary" onClick={() => setIssueFor(null)} disabled={issuing}>
              Cancelar
            </Button>
            <Button onClick={() => void submitIssue()} loading={issuing}>
              {!issuing ? <Send className="size-4" aria-hidden="true" /> : null}
              Emitir agora
            </Button>
          </div>
        }
      >
        {issueFor ? (
          <div className="space-y-4">
            {retention ? (
              <Callout tone="primary" title="Capacidade civil e assinatura">
                <p>
                  <strong>{retention.patient_name}</strong> — {capacityLabel(retention.signature_policy.capacity)}
                  {retention.age_years !== null ? ` (${retention.age_years} ano(s))` : ""}. {retention.signature_policy.warning}
                </p>
                {issueFor.annex_type === "IMAGE_AUTHORIZATION" && sv(issueFor.payload, "subject_type") === "MINOR" ? (
                  <p className="mt-1 font-semibold text-primary-700">
                    Anexo 10 para menor: assinatura do <strong>Responsável Legal</strong> (nunca do paciente menor).
                  </p>
                ) : null}
              </Callout>
            ) : null}
            {!retention && retentionError ? (
              <Callout tone="warning" title="Não foi possível carregar a capacidade civil">
                {retentionError} Você ainda pode emitir, mas confira manualmente a assinatura exigida do responsável legal
                quando aplicável.
              </Callout>
            ) : null}

            {issueAllergies.length > 0 ? (
              <Callout tone="danger" title="Alerta de alergia — paciente com alergia ativa">
                <p>
                  {issueAllergies.map((a) => `${a.descricao} (${a.severidade})`).join("; ")}. O alerta será impresso no
                  receituário; confirme a ciência antes de emitir.
                </p>
                <div className="mt-2">
                  <Checkbox
                    checked={allergyAck}
                    onChange={setAllergyAck}
                    disabled={issuing}
                    label="Confirmo que avaliei as alergias ativas e tenho ciência do alerta para esta prescrição."
                  />
                </div>
              </Callout>
            ) : null}

            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Forma de assinatura" htmlFor="issue-signed-mode">
                <Select
                  id="issue-signed-mode"
                  value={signedMode}
                  onChange={(e) => {
                    setSignedMode(e.target.value);
                    setIssueError(null);
                  }}
                  disabled={issuing}
                >
                  {SIGNED_MODE_OPTIONS.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Quem assina (capacidade civil)" htmlFor="issue-signer-type">
                <Select id="issue-signer-type" value={signerType} onChange={(e) => setSignerType(e.target.value)} disabled={issuing}>
                  {SIGNER_TYPE_OPTIONS.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Nome do signatário (opcional)" htmlFor="issue-signer-name" hint="Vazio = nome do paciente ou do responsável cadastrado.">
                <Input id="issue-signer-name" value={signerName} onChange={(e) => setSignerName(e.target.value)} disabled={issuing} maxLength={160} />
              </Field>
              <Field label="Documento do signatário (opcional)" htmlFor="issue-signer-doc">
                <Input id="issue-signer-doc" value={signerDocument} onChange={(e) => setSignerDocument(e.target.value)} disabled={issuing} maxLength={30} />
              </Field>
            </div>

            {signedMode !== "NONE" && signerType === "A_ROGO" ? (
              <div className="rounded-2xl border border-warning-border bg-warning-50/40 p-3">
                <p className="mb-2 text-[12px] font-medium text-warning">
                  Assinatura a rogo: o paciente não assina; é obrigatória a impressão digital do paciente e a testemunha. A
                  testemunha sozinha não substitui a manifestação do paciente.
                </p>
                <div className="grid gap-3 sm:grid-cols-2">
                  <Field label="Nome da testemunha (obrigatório)" htmlFor="issue-witness-name">
                    <Input id="issue-witness-name" value={witnessName} onChange={(e) => setWitnessName(e.target.value)} disabled={issuing} maxLength={160} />
                  </Field>
                  <Field label="Documento da testemunha (obrigatório)" htmlFor="issue-witness-doc">
                    <Input id="issue-witness-doc" value={witnessDocument} onChange={(e) => setWitnessDocument(e.target.value)} disabled={issuing} maxLength={30} />
                  </Field>
                </div>
                <div className="mt-3">
                  <Switch
                    checked={fingerprintCollected}
                    onChange={setFingerprintCollected}
                    disabled={issuing}
                    label="Impressão digital do paciente colhida na via física"
                    description="Obrigatória para assinatura a rogo."
                  />
                </div>
              </div>
            ) : null}

            {signedMode === "SCREEN" ? (
              <div className="space-y-3">
                <div>
                  <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Assinatura do profissional</h5>
                  <SignaturePad value={signatureData} onChange={setSignatureData} disabled={issuing} />
                </div>
                {["CONTRACT", "TCLE", "IMAGE_AUTHORIZATION", "CERTIFICATE", "DELIVERY_RECEIPT"].includes(
                  issueFor.annex_type,
                ) ? (
                  <div>
                    <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">
                      {issueFor.annex_type === "IMAGE_AUTHORIZATION" && sv(issueFor.payload, "subject_type") === "MINOR"
                        ? "Assinatura do Responsável Legal"
                        : signerType === "RESPONSIBLE" || signerType === "PATIENT_RESPONSIBLE"
                          ? "Assinatura do Responsável Legal"
                          : "Assinatura do paciente"}
                    </h5>
                    <SignaturePad value={patientSignatureData} onChange={setPatientSignatureData} disabled={issuing} />
                  </div>
                ) : null}
              </div>
            ) : signedMode === "PAPER" ? (
              <p className="text-[12px] text-muted">
                A forma de assinatura será registrada como papel; as vias físicas assinadas devem ser arquivadas no prontuário.
              </p>
            ) : null}

            <div className="rounded-xl border border-border bg-surface p-3">
              <Switch
                checked={
                  issueFor.annex_type === "PRESCRIPTION" && sv(issueFor.payload, "prescription_type") === "CONTROLE_ESPECIAL"
                    ? true
                    : twoCopies
                }
                onChange={setTwoCopies}
                disabled={
                  issuing ||
                  issueFor.annex_type === "DELIVERY_RECEIPT" ||
                  (issueFor.annex_type === "PRESCRIPTION" && sv(issueFor.payload, "prescription_type") === "CONTROLE_ESPECIAL")
                }
                label={
                  issueFor.annex_type === "PRESCRIPTION" && sv(issueFor.payload, "prescription_type") === "CONTROLE_ESPECIAL"
                    ? "Notificação de Receita B em 2 vias (retenção pela farmácia e paciente)"
                    : "Emitir em duas vias idênticas (via do paciente e via do profissional/arquivo)"
                }
                description={
                  issueFor.annex_type === "DELIVERY_RECEIPT"
                    ? "O recibo de entrega é emitido em via única (Anexo 9)."
                    : issueFor.annex_type === "PRESCRIPTION" && sv(issueFor.payload, "prescription_type") === "CONTROLE_ESPECIAL"
                      ? "A Notificação de Receita B é emitida em 2 vias (1ª via retida pela farmácia e 2ª via do paciente), conforme legislação sanitária."
                      : "Padrão do Manual CFO: contrato, TCLE, atestados, receitas e autorização em duas vias."
                }
              />
            </div>

            {issueError ? (
              <Callout tone="danger" title="Não foi possível emitir o anexo">
                {issueError}
              </Callout>
            ) : null}
          </div>
        ) : null}
      </Modal>

      {/* Modal de revogação */}
      <Modal
        open={revokeFor !== null}
        onClose={() => {
          if (!revoking) setRevokeFor(null);
        }}
        title={revokeFor ? `Revogar ${revokeFor.title}` : "Revogar anexo"}
        description="A revogação não apaga o documento emitido: registra motivo, data e autoria no anexo e na auditoria."
        size="md"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setRevokeFor(null)} disabled={revoking}>
              Cancelar
            </Button>
            <Button variant="danger" onClick={() => void submitRevoke()} loading={revoking}>
              <Ban className="size-4" aria-hidden="true" />
              Registrar revogação
            </Button>
          </div>
        }
      >
        <div className="space-y-3">
          <p className="text-[12.5px] text-ink-soft">
            O PDF original permanece arquivado e imutável (com hash SHA-256). A revogação é um registro adicional para
            autorizações revogadas ou documentos substituídos/corrigidos.
          </p>
          <Field label="Motivo da revogação (obrigatório)" htmlFor="revoke-reason">
            <Textarea
              id="revoke-reason"
              rows={3}
              value={revokeReason}
              onChange={(e) => setRevokeReason(e.target.value)}
              placeholder="Ex.: revogação da autorização de uso de imagem solicitada pelo paciente em 30/12/2026."
              maxLength={1000}
              invalid={revokeError !== null && revokeReason.trim() === ""}
            />
          </Field>
          {revokeError ? (
            <Callout tone="danger" title="Não foi possível revogar">
              {revokeError}
            </Callout>
          ) : null}
        </div>
      </Modal>

      <DocumentViewerModal doc={viewerDoc} onClose={() => setViewerDoc(null)} />
    </div>
  );
}
