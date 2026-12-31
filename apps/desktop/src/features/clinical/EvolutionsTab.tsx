import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  CheckCircle2,
  Clock3,
  FilePlus2,
  FileText,
  Lock,
  MessageSquarePlus,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  ShieldAlert,
  Stethoscope,
  Trash2,
  User,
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
  Modal,
  SectionCard,
  SegmentedControl,
  Select,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { DraftBanner } from "../../components/DraftBanner";
import { useDraftSnapshot } from "../../lib/draft";
import { api, errorMessage } from "../../lib/ipc";
import { ageFromBirthDate, formatDateTimeBR } from "../../lib/format";
import { addDays, spNow } from "../../lib/agenda";
import { odontogramConditionLabel } from "../../lib/clinical";
import { odontogramLayerLabel, odontogramPhaseLabel } from "../../lib/cfo";
import type { Appointment, Dentist, Evolution, EvolutionMaterial, Odontogram, Patient, Session } from "../../lib/types";
import { SignaturePad } from "./SignaturePad";

interface MaterialRow {
  name: string;
  quantity: string;
  unit: string;
  notes: string;
}

interface FormState {
  dentistId: string;
  appointmentId: string;
  toothScope: string;
  description: string;
  materialsList: MaterialRow[];
  toothRegion: string;
  procedures: string;
  intercurrences: string;
  guidance: string;
  examsRequested: string;
  assistantVisto: string;
  justifiedAbsence: boolean;
  unjustifiedAbsence: boolean;
  patientSignatureMode: "NONE" | "PAPER" | "SCREEN";
  signerType: string;
  patientSignature: string;
  plannedIds: string[];
}

const EMPTY_FORM: FormState = {
  dentistId: "",
  appointmentId: "",
  toothScope: "",
  description: "",
  materialsList: [],
  toothRegion: "",
  procedures: "",
  intercurrences: "",
  guidance: "",
  examsRequested: "",
  assistantVisto: "",
  justifiedAbsence: false,
  unjustifiedAbsence: false,
  patientSignatureMode: "NONE",
  signerType: "PATIENT",
  patientSignature: "",
  plannedIds: [],
};

/** Opções de signatário conforme a capacidade civil do paciente (mesma regra do backend/CFO). */
function signerOptionsForPatient(patient: Patient): { id: string; label: string }[] {
  const age = ageFromBirthDate(patient.data_nascimento);
  if (age !== null && age < 16) {
    return [{ id: "RESPONSIBLE", label: "Responsável Legal" }];
  }
  if (age !== null && age < 18) {
    return [{ id: "PATIENT_RESPONSIBLE", label: "Paciente + Responsável Legal" }];
  }
  return [
    { id: "PATIENT", label: "Paciente" },
    { id: "A_ROGO", label: "A rogo (com testemunha)" },
  ];
}

const PATIENT_SIGNATURE_OPTIONS: { id: string; label: string; description: string }[] = [
  { id: "NONE", label: "Sem assinatura do paciente", description: "Registro apenas do profissional" },
  { id: "PAPER", label: "Assinatura em papel", description: "Via física assinada e arquivada" },
  { id: "SCREEN", label: "Assinatura na tela", description: "Assinatura capturada na tela" },
];

/** Valida as linhas estruturadas de materiais antes de enviar (o backend revalida). */
function parseMaterialRows(rows: MaterialRow[]): { error: string | null; materials: EvolutionMaterial[] } {
  const materials: EvolutionMaterial[] = [];
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i];
    const name = row.name.trim();
    const notes = row.notes.trim();
    if (!name && !notes) continue;
    if (!name) {
      return { error: `Informe o nome do material ${i + 1}.`, materials: [] };
    }
    const rawQty = row.quantity.trim();
    const quantity = Number(rawQty);
    if (!rawQty || !Number.isInteger(quantity) || quantity < 1 || quantity > 99999) {
      return { error: `Quantidade do material "${name}" deve ser um número inteiro entre 1 e 99999.`, materials: [] };
    }
    const unit = row.unit.trim();
    if (unit.length > 20) {
      return { error: `Unidade do material "${name}" deve ter no máximo 20 caracteres.`, materials: [] };
    }
    if (notes.length > 200) {
      return { error: `Observações do material "${name}" devem ter no máximo 200 caracteres.`, materials: [] };
    }
    materials.push({ name, quantity, unit: unit || "un", notes });
  }
  if (materials.length > 40) {
    return { error: "Informe no máximo 40 materiais utilizados.", materials: [] };
  }
  return { error: null, materials };
}

function formatEvolutionMaterial(m: EvolutionMaterial): string {
  const unit = m.unit.trim() || "un";
  return `${m.name} — ${m.quantity} ${unit}${m.notes?.trim() ? ` (${m.notes.trim()})` : ""}`;
}

/** Texto exibido para materiais: lista estruturada quando presente; texto legado caso contrário. */
function evolutionMaterialsText(record: Pick<Evolution, "materials" | "materials_used">): string | null {
  const structured = record.materials ?? [];
  const legacy = (record.materials_used ?? "").trim();
  if (structured.length > 0) {
    const summary = structured.map(formatEvolutionMaterial).join("; ");
    return legacy && legacy !== summary ? legacy : summary;
  }
  return legacy || null;
}

function MaterialsEditor({
  rows,
  onChange,
  disabled,
  idPrefix,
}: {
  rows: MaterialRow[];
  onChange: (rows: MaterialRow[]) => void;
  disabled?: boolean;
  idPrefix: string;
}) {
  const update = (index: number, patch: Partial<MaterialRow>) => {
    onChange(rows.map((r, i) => (i === index ? { ...r, ...patch } : r)));
  };
  return (
    <div className="space-y-2">
      {rows.map((row, index) => (
        <div
          key={index}
          className="grid gap-2 rounded-xl border border-border bg-surface-2/40 p-2.5 sm:grid-cols-[minmax(0,2fr)_84px_84px_minmax(0,1.4fr)_auto] sm:items-end"
        >
          <Field label={`Material ${index + 1}`} htmlFor={`${idPrefix}-name-${index}`}>
            <Input
              id={`${idPrefix}-name-${index}`}
              value={row.name}
              onChange={(e) => update(index, { name: e.target.value })}
              maxLength={120}
              placeholder="Ex.: Resina composta A2"
              disabled={disabled}
            />
          </Field>
          <Field label="Quantidade" htmlFor={`${idPrefix}-qty-${index}`}>
            <Input
              id={`${idPrefix}-qty-${index}`}
              value={row.quantity}
              onChange={(e) => update(index, { quantity: e.target.value })}
              inputMode="numeric"
              maxLength={5}
              disabled={disabled}
            />
          </Field>
          <Field label="Unidade" htmlFor={`${idPrefix}-unit-${index}`}>
            <Input
              id={`${idPrefix}-unit-${index}`}
              value={row.unit}
              onChange={(e) => update(index, { unit: e.target.value })}
              maxLength={20}
              placeholder="un"
              disabled={disabled}
            />
          </Field>
          <Field label="Observações" htmlFor={`${idPrefix}-notes-${index}`}>
            <Input
              id={`${idPrefix}-notes-${index}`}
              value={row.notes}
              onChange={(e) => update(index, { notes: e.target.value })}
              maxLength={200}
              placeholder="Lote, validade..."
              disabled={disabled}
            />
          </Field>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={() => onChange(rows.filter((_, i) => i !== index))}
            disabled={disabled}
            aria-label={`Remover material ${index + 1}`}
            title="Remover material"
          >
            <Trash2 className="size-3.5" aria-hidden="true" />
          </Button>
        </div>
      ))}
      <Button
        type="button"
        variant="secondary"
        size="sm"
        onClick={() => onChange([...rows, { name: "", quantity: "1", unit: "un", notes: "" }])}
        disabled={disabled || rows.length >= 40}
      >
        <Plus className="size-3.5" aria-hidden="true" />
        Adicionar material
      </Button>
    </div>
  );
}

function AddendumsBlock({ parent }: { parent: Evolution }) {
  if (parent.addendums.length === 0) return null;
  return (
    <div className="mt-3 space-y-2 border-l-2 border-accent/40 pl-3.5">
      {parent.addendums.map((add) => (
        <div key={add.id} className="rounded-xl border border-border bg-surface-2/50 px-3.5 py-3">
          <div className="flex flex-wrap items-center gap-2">
            <Badge tone={add.is_retification ? "danger" : "accent"}>
              {add.is_retification ? (
                <RotateCcw className="size-3" aria-hidden="true" />
              ) : (
                <MessageSquarePlus className="size-3" aria-hidden="true" />
              )}
              {add.is_retification ? "Retificação" : "Adendo"}
            </Badge>
            <span className="text-[11.5px] text-muted">{formatDateTimeBR(add.created_at)}</span>
            {add.created_by_name ? (
              <span className="inline-flex items-center gap-1 text-[11.5px] text-muted">
                <User className="size-3" aria-hidden="true" />
                {add.created_by_name}
              </span>
            ) : null}
          </div>
          {add.retification_reason ? (
            <p className="mt-1.5 text-[12px] font-medium text-danger">Motivo: {add.retification_reason}</p>
          ) : null}
          <p className="mt-2 whitespace-pre-wrap text-[13px] leading-relaxed text-ink">{add.description}</p>
          {add.tooth_region ? (
            <p className="mt-1.5 text-[12px] text-muted">
              <span className="font-semibold text-ink-soft">Região/dentes:</span> {add.tooth_region}
            </p>
          ) : null}
          {add.procedures_performed ? (
            <p className="mt-1 text-[12px] text-muted">
              <span className="font-semibold text-ink-soft">Procedimentos:</span> {add.procedures_performed}
            </p>
          ) : null}
          {add.intercurrences ? (
            <p className="mt-1 text-[12px] text-muted">
              <span className="font-semibold text-ink-soft">Intercorrências:</span> {add.intercurrences}
            </p>
          ) : null}
          {add.guidance ? (
            <p className="mt-1 text-[12px] text-muted">
              <span className="font-semibold text-ink-soft">Orientações:</span> {add.guidance}
            </p>
          ) : null}
          {add.exams_requested ? (
            <p className="mt-1 text-[12px] text-muted">
              <span className="font-semibold text-ink-soft">Exames solicitados:</span> {add.exams_requested}
            </p>
          ) : null}
          {evolutionMaterialsText(add) ? (
            <p className="mt-1.5 text-[12px] text-muted">
              <span className="font-semibold text-ink-soft">Materiais:</span> {evolutionMaterialsText(add)}
            </p>
          ) : null}
        </div>
      ))}
    </div>
  );
}

type CorrectionMode = "ADDENDUM" | "RETIFICATION";

export function EvolutionsTab({
  patient,
  session,
  canManage,
  requestedAction,
}: {
  patient: Patient;
  session: Session;
  canManage: boolean;
  /** Atalho do cabeçalho clínico: abre o formulário de nova evolução. */
  requestedAction?: { nonce: number } | null;
}) {
  const toast = useToast();
  const [list, setList] = useState<Evolution[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const requestRef = useRef(0);

  const [odontogram, setOdontogram] = useState<Odontogram | null>(null);
  const [dentists, setDentists] = useState<Dentist[]>([]);
  const [appointments, setAppointments] = useState<Appointment[]>([]);
  const signerOptions = useMemo(() => signerOptionsForPatient(patient), [patient]);
  const defaultSignerType = signerOptions[0]?.id ?? "PATIENT";
  const [formOpen, setFormOpen] = useState(false);
  const [form, setForm] = useState<FormState>(EMPTY_FORM);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const [correctionFor, setCorrectionFor] = useState<Evolution | null>(null);
  const [correctionMode, setCorrectionMode] = useState<CorrectionMode>("ADDENDUM");
  const [corrReason, setCorrReason] = useState("");
  const [corrDescription, setCorrDescription] = useState("");
  const [corrMaterialsList, setCorrMaterialsList] = useState<MaterialRow[]>([]);
  const [corrRegion, setCorrRegion] = useState("");
  const [corrProcedures, setCorrProcedures] = useState("");
  const [corrIntercurrences, setCorrIntercurrences] = useState("");
  const [corrGuidance, setCorrGuidance] = useState("");
  const [corrExams, setCorrExams] = useState("");
  const [corrError, setCorrError] = useState<string | null>(null);
  const [savingCorr, setSavingCorr] = useState(false);

  const defaultDentistId = session.user?.dentist_id ?? "";

  const evoDraftInitial = useMemo<FormState>(() => ({ ...EMPTY_FORM, dentistId: defaultDentistId }), [defaultDentistId]);
  const evoDraft = useDraftSnapshot<FormState>(
    formOpen ? `evolucao:${patient.id}` : null,
    evoDraftInitial,
    form,
    (d) =>
      setForm({
        ...EMPTY_FORM,
        ...d,
        materialsList: Array.isArray(d.materialsList) ? d.materialsList : [],
        dentistId: d.dentistId || defaultDentistId,
      }),
    "evolução clínica",
  );

  const load = useCallback(async () => {
    const reqId = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      const res = await api.evolutionsList(patient.id);
      if (reqId === requestRef.current) setList(res);
    } catch (err) {
      if (reqId === requestRef.current) setError(errorMessage(err));
    } finally {
      if (reqId === requestRef.current) setLoading(false);
    }
  }, [patient.id]);

  const loadOdontogram = useCallback(async () => {
    try {
      const res = await api.odontogramGet(patient.id);
      setOdontogram(res);
    } catch {
      setOdontogram(null);
    }
  }, [patient.id]);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  useEffect(() => {
    void loadOdontogram();
  }, [loadOdontogram, reloadKey]);

  useEffect(() => {
    setList(null);
    setFormOpen(false);
    setCorrectionFor(null);
    setOdontogram(null);
  }, [patient.id]);

  useEffect(() => {
    if (!canManage) return;
    let cancelled = false;
    api
      .dentistsList()
      .then((res) => {
        if (!cancelled) setDentists(res.filter((d) => d.active));
      })
      .catch(() => {
        if (!cancelled) setDentists([]);
      });
    return () => {
      cancelled = true;
    };
  }, [canManage]);

  // Agendamentos recentes/futuros do paciente para vincular a evolução (opcional).
  useEffect(() => {
    if (!canManage) return;
    let cancelled = false;
    const today = spNow().date;
    api
      .agendaList({ from_date: addDays(today, -365), to_date: addDays(today, 30) })
      .then((res) => {
        if (cancelled) return;
        const own = res.appointments
          .filter((a) => a.patient_id === patient.id)
          .sort((a, b) => (a.start_at < b.start_at ? 1 : -1));
        setAppointments(own);
      })
      .catch(() => {
        if (!cancelled) setAppointments([]);
      });
    return () => {
      cancelled = true;
    };
  }, [canManage, patient.id]);

  const plannedEntries = useMemo(
    () => (odontogram?.entries ?? []).filter((e) => e.is_current && e.phase === "PLANNED" && e.tooth_code !== null),
    [odontogram],
  );

  const openNew = () => {
    setForm({ ...EMPTY_FORM, materialsList: [], dentistId: defaultDentistId, signerType: defaultSignerType });
    setFormError(null);
    setFormOpen(true);
  };

  useEffect(() => {
    if (!requestedAction || !canManage || !patient.active) return;
    openNew();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestedAction?.nonce]);

  const handleSave = async () => {
    if (!form.description.trim()) {
      setFormError("Informe a descrição da evolução clínica.");
      return;
    }
    if (!form.dentistId && !defaultDentistId) {
      setFormError("Selecione o dentista responsável.");
      return;
    }
    if (form.patientSignatureMode === "SCREEN" && !form.patientSignature.startsWith("data:image/png;base64,")) {
      setFormError("Desenhe a assinatura do paciente na tela ou altere a forma de assinatura.");
      return;
    }
    if (form.justifiedAbsence && form.unjustifiedAbsence) {
      setFormError("Não é possível marcar ausência justificada e injustificada ao mesmo tempo.");
      return;
    }
    const signerType = form.patientSignatureMode === "NONE" ? "PATIENT" : form.signerType;
    if (form.patientSignatureMode !== "NONE" && !signerOptions.some((o) => o.id === signerType)) {
      setFormError("Selecione o signatário adequado à capacidade civil do paciente.");
      return;
    }
    if (form.patientSignatureMode !== "NONE" && signerType === "A_ROGO" && !form.assistantVisto.trim()) {
      setFormError("Assinatura a rogo exige testemunha: informe o nome no campo Visto do assistente (testemunha).");
      return;
    }
    const parsedMaterials = parseMaterialRows(form.materialsList);
    if (parsedMaterials.error) {
      setFormError(parsedMaterials.error);
      return;
    }
    setFormError(null);
    setSaving(true);
    try {
      const plannedLabel =
        form.plannedIds.length > 0
          ? plannedEntries
              .filter((e) => form.plannedIds.includes(e.id))
              .map((e) => e.tooth_code)
              .filter((c): c is string => Boolean(c))
              .join(", ")
          : "";
      await api.evolutionSave({
        patient_id: patient.id,
        dentist_id: form.dentistId || defaultDentistId,
        appointment_id: form.appointmentId || null,
        tooth_scope: form.toothScope || form.toothRegion || plannedLabel,
        description: form.description,
        materials_used: "",
        materials: parsedMaterials.materials,
        tooth_region: form.toothRegion,
        procedures_performed: form.procedures,
        intercurrences: form.intercurrences,
        guidance: form.guidance,
        exams_requested: form.examsRequested,
        justified_absence: form.justifiedAbsence,
        unjustified_absence: form.unjustifiedAbsence,
        patient_signature_mode: form.patientSignatureMode,
        patient_signature_data: form.patientSignatureMode === "SCREEN" ? form.patientSignature : "",
        patient_signer_type: form.patientSignatureMode === "NONE" ? "PATIENT" : form.signerType,
        assistant_visto: form.assistantVisto,
        planned_odontogram_entry_ids: form.plannedIds,
      });
      toast.success(
        form.plannedIds.length > 0
          ? "Evolução registrada e itens planejados convertidos em executados."
          : "Evolução clínica registrada.",
      );
      evoDraft.clearDraft();
      setFormOpen(false);
      setForm(EMPTY_FORM);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const openCorrection = (evo: Evolution, mode: CorrectionMode) => {
    setCorrectionFor(evo);
    setCorrectionMode(mode);
    setCorrReason("");
    setCorrDescription("");
    setCorrMaterialsList([]);
    setCorrRegion(evo.tooth_region ?? evo.tooth_scope ?? "");
    setCorrProcedures("");
    setCorrIntercurrences("");
    setCorrGuidance("");
    setCorrExams("");
    setCorrError(null);
  };

  const handleCorrection = async () => {
    if (!correctionFor) return;
    if (!corrReason.trim()) {
      setCorrError("Informe o motivo (obrigatório: o registro original nunca é apagado).");
      return;
    }
    if (!corrDescription.trim()) {
      setCorrError("Descreva o adendo/retificação.");
      return;
    }
    const parsedMaterials = parseMaterialRows(corrMaterialsList);
    if (parsedMaterials.error) {
      setCorrError(parsedMaterials.error);
      return;
    }
    setCorrError(null);
    setSavingCorr(true);
    try {
      const input = {
        evolution_id: correctionFor.id,
        description: corrDescription,
        materials_used: "",
        materials: parsedMaterials.materials,
        reason: corrReason.trim(),
        tooth_region: corrRegion,
        procedures_performed: corrProcedures,
        intercurrences: corrIntercurrences,
        guidance: corrGuidance,
        exams_requested: corrExams,
      };
      if (correctionMode === "RETIFICATION") {
        await api.evolutionRetify(input);
        toast.success("Retificação registrada com motivo, data e autoria; o registro original foi preservado.");
      } else {
        await api.evolutionAddendumAdd(input);
        toast.success("Adendo registrado com motivo, data e autoria.");
      }
      setCorrectionFor(null);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setCorrError(errorMessage(err));
    } finally {
      setSavingCorr(false);
    }
  };

  const isActive = patient.active;
  const togglePlanned = (id: string) => {
    setForm((f) => ({
      ...f,
      plannedIds: f.plannedIds.includes(id) ? f.plannedIds.filter((x) => x !== id) : [...f.plannedIds, id],
    }));
  };

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<FileText className="size-[18px]" aria-hidden="true" />}
        title="Evolução clínica"
        subtitle="Registros imutáveis (FAQ 08 do Manual CFO): correções e complementos apenas por adendo ou retificação motivada"
        tone="accent"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading && list !== null}>
              {!(loading && list !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage ? (
              <Button size="sm" onClick={openNew} disabled={!isActive}>
                <Plus className="size-3.5" aria-hidden="true" />
                Nova evolução
              </Button>
            ) : null}
          </>
        }
      >
        <div className="flex flex-wrap items-center gap-2 text-[12px] text-muted">
          <Badge tone="primary">
            <Lock className="size-3" aria-hidden="true" />
            Registro imutável
          </Badge>
          <span>
            Após salvar, o texto original não pode ser editado nem excluído. Correções são registradas por adendo ou retificação
            com motivo, data, autor e vínculo ao registro original.
          </span>
        </div>
        {canManage && !isActive ? (
          <Callout tone="warning" className="mt-3" title="Paciente arquivado">
            Novas evoluções estão bloqueadas enquanto o paciente estiver arquivado.
          </Callout>
        ) : null}
        {!canManage ? (
          <p className="mt-3 text-[12px] text-muted">Seu perfil possui acesso somente para visualização da evolução clínica.</p>
        ) : null}

        <div className="mt-4">
          {error ? (
            <Callout tone="danger" title="Falha ao carregar a evolução clínica">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span>{error}</span>
                <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
                  Tentar novamente
                </Button>
              </div>
            </Callout>
          ) : list === null && loading ? (
            <LoadingBlock label="Carregando evolução clínica..." />
          ) : list && list.length === 0 ? (
            <EmptyState
              icon={<FileText className="size-5" aria-hidden="true" />}
              title="Nenhuma evolução registrada"
              description={
                canManage
                  ? "Registre a evolução do atendimento com descrição, localização e materiais utilizados."
                  : "Ainda não há evolução clínica registrada para este paciente."
              }
            />
          ) : (
            <div className="space-y-3">
              {(list ?? []).map((evo) => (
                <article key={evo.id} className="rounded-2xl border border-border bg-surface p-4">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-[13px] font-semibold text-ink">{formatDateTimeBR(evo.created_at)}</span>
                        {evo.tooth_scope ? <Badge tone="primary">{evo.tooth_scope}</Badge> : null}
                        {evo.is_retification ? (
                          <Badge tone="danger">
                            <RotateCcw className="size-3" aria-hidden="true" />
                            Retificação
                          </Badge>
                        ) : null}
                        {evo.is_locked ? (
                          <Badge tone="neutral">
                            <Lock className="size-3" aria-hidden="true" />
                            Imutável
                          </Badge>
                        ) : (
                          <Badge tone="success">
                            <Clock3 className="size-3" aria-hidden="true" />
                            Registrado
                          </Badge>
                        )}
                        {evo.addendums.length > 0 ? (
                          <Badge tone="accent">{evo.addendums.length} adendo(s)/retificação(ões)</Badge>
                        ) : null}
                        {evo.justified_absence ? <Badge tone="warning">Ausência justificada</Badge> : null}
                        {evo.unjustified_absence ? <Badge tone="danger">Ausência injustificada</Badge> : null}
                        {evo.has_patient_signature ? <Badge tone="success">Assinatura do paciente</Badge> : null}
                      </div>
                      <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11.5px] text-muted">
                        {evo.dentist_name ? (
                          <span className="inline-flex items-center gap-1">
                            <Stethoscope className="size-3" aria-hidden="true" />
                            {evo.dentist_name}
                          </span>
                        ) : null}
                        {evo.created_by_name ? (
                          <span className="inline-flex items-center gap-1">
                            <User className="size-3" aria-hidden="true" />
                            Registrado por {evo.created_by_name}
                          </span>
                        ) : null}
                        {evo.parent_evolution_id ? <span>Vinculado ao registro original</span> : null}
                      </p>
                    </div>
                    <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                      {canManage && isActive && evo.can_add_addendum && !evo.parent_evolution_id ? (
                        <>
                          <Button variant="secondary" size="sm" onClick={() => openCorrection(evo, "ADDENDUM")}>
                            <MessageSquarePlus className="size-3.5" aria-hidden="true" />
                            Adendo
                          </Button>
                          <Button variant="secondary" size="sm" onClick={() => openCorrection(evo, "RETIFICATION")}>
                            <RotateCcw className="size-3.5" aria-hidden="true" />
                            Retificar
                          </Button>
                        </>
                      ) : null}
                    </div>
                  </div>

                  {evo.retification_reason ? (
                    <p className="mt-2 rounded-lg border border-danger-border bg-danger-50 px-2.5 py-1.5 text-[12px] font-medium text-danger">
                      Motivo da retificação: {evo.retification_reason}
                    </p>
                  ) : null}

                  <p className="mt-3 whitespace-pre-wrap text-[13.5px] leading-relaxed text-ink">{evo.description}</p>

                  <dl className="mt-2 grid gap-x-5 gap-y-1 text-[12px] text-muted sm:grid-cols-2">
                    {evo.tooth_region && evo.tooth_region !== evo.tooth_scope ? (
                      <div>
                        <dt className="inline font-semibold text-ink-soft">Região/dentes: </dt>
                        <dd className="inline">{evo.tooth_region}</dd>
                      </div>
                    ) : null}
                    {evo.procedures_performed ? (
                      <div>
                        <dt className="inline font-semibold text-ink-soft">Procedimentos: </dt>
                        <dd className="inline">{evo.procedures_performed}</dd>
                      </div>
                    ) : null}
                    {evo.intercurrences ? (
                      <div>
                        <dt className="inline font-semibold text-ink-soft">Intercorrências: </dt>
                        <dd className="inline">{evo.intercurrences}</dd>
                      </div>
                    ) : null}
                    {evo.guidance ? (
                      <div>
                        <dt className="inline font-semibold text-ink-soft">Orientações: </dt>
                        <dd className="inline">{evo.guidance}</dd>
                      </div>
                    ) : null}
                    {evo.exams_requested ? (
                      <div>
                        <dt className="inline font-semibold text-ink-soft">Exames solicitados: </dt>
                        <dd className="inline">{evo.exams_requested}</dd>
                      </div>
                    ) : null}
                    {evolutionMaterialsText(evo) ? (
                      <div>
                        <dt className="inline font-semibold text-ink-soft">Materiais utilizados: </dt>
                        <dd className="inline">{evolutionMaterialsText(evo)}</dd>
                      </div>
                    ) : null}
                    {evo.assistant_visto ? (
                      <div>
                        <dt className="inline font-semibold text-ink-soft">Visto do assistente: </dt>
                        <dd className="inline">{evo.assistant_visto}</dd>
                      </div>
                    ) : null}
                  </dl>

                  <AddendumsBlock parent={evo} />
                </article>
              ))}
            </div>
          )}
        </div>
      </SectionCard>

      {/* Modal de nova evolução */}
      <Modal
        open={formOpen}
        onClose={() => {
          if (!saving) setFormOpen(false);
        }}
        title="Nova evolução clínica"
        description="Registro imutável após salvar. Achados planejados do odontograma selecionados abaixo passam a executados."
        size="lg"
        footer={
          <>
            <Button variant="secondary" onClick={() => setFormOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button onClick={() => void handleSave()} loading={saving}>
              {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
              Registrar evolução
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <DraftBanner
            restored={evoDraft.restored}
            onDiscard={evoDraft.discardDraft}
            label="Rascunho da evolução recuperado"
            description="O texto em andamento foi preservado após bloqueio ou saída da tela. Revise antes de registrar."
          />
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Dentista responsável" htmlFor="evo-dentist">
              <Select
                id="evo-dentist"
                value={form.dentistId}
                onChange={(e) => setForm((f) => ({ ...f, dentistId: e.target.value }))}
                disabled={saving}
              >
                <option value="">Selecione...</option>
                {dentists.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.nome}
                  </option>
                ))}
              </Select>
            </Field>
            <Field
              label="Agendamento relacionado (opcional)"
              htmlFor="evo-appointment"
              hint="Vincula a evolução ao atendimento da agenda do paciente."
            >
              <Select
                id="evo-appointment"
                value={form.appointmentId}
                onChange={(e) => setForm((f) => ({ ...f, appointmentId: e.target.value }))}
                disabled={saving}
              >
                <option value="">Sem vínculo com agendamento</option>
                {appointments.map((a) => (
                  <option key={a.id} value={a.id}>
                    {formatDateTimeBR(a.start_at)} · {a.procedure_label || a.dentist_name}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          {appointments.length === 0 ? (
            <p className="-mt-2 text-[11.5px] text-muted">
              Nenhum agendamento recente/futuro encontrado para este paciente.
            </p>
          ) : null}
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Localização / dentes (opcional)" htmlFor="evo-scope" hint="Ex.: Dente 16, arcada superior, região anterior">
              <Input
                id="evo-scope"
                value={form.toothScope}
                onChange={(e) => setForm((f) => ({ ...f, toothScope: e.target.value }))}
                maxLength={120}
                disabled={saving}
              />
            </Field>
            <Field label="Região / dentes (detalhado)" htmlFor="evo-region">
              <Input
                id="evo-region"
                value={form.toothRegion}
                onChange={(e) => setForm((f) => ({ ...f, toothRegion: e.target.value }))}
                maxLength={200}
                disabled={saving}
              />
            </Field>
          </div>
          <Field label="Descrição do atendimento" htmlFor="evo-desc">
            <Textarea
              id="evo-desc"
              rows={5}
              value={form.description}
              onChange={(e) => setForm((f) => ({ ...f, description: e.target.value }))}
              placeholder="Procedimento realizado, achados clínicos, orientações e plano..."
              maxLength={4000}
              disabled={saving}
            />
          </Field>
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Procedimentos realizados" htmlFor="evo-proc">
              <Textarea
                id="evo-proc"
                rows={2}
                value={form.procedures}
                onChange={(e) => setForm((f) => ({ ...f, procedures: e.target.value }))}
                maxLength={2000}
                disabled={saving}
              />
            </Field>
            <Field label="Intercorrências" htmlFor="evo-inter">
              <Textarea
                id="evo-inter"
                rows={2}
                value={form.intercurrences}
                onChange={(e) => setForm((f) => ({ ...f, intercurrences: e.target.value }))}
                maxLength={2000}
                disabled={saving}
              />
            </Field>
            <Field label="Orientações ao paciente" htmlFor="evo-guide">
              <Textarea
                id="evo-guide"
                rows={2}
                value={form.guidance}
                onChange={(e) => setForm((f) => ({ ...f, guidance: e.target.value }))}
                maxLength={2000}
                disabled={saving}
              />
            </Field>
            <Field label="Exames solicitados" htmlFor="evo-exams">
              <Textarea
                id="evo-exams"
                rows={2}
                value={form.examsRequested}
                onChange={(e) => setForm((f) => ({ ...f, examsRequested: e.target.value }))}
                maxLength={2000}
                disabled={saving}
              />
            </Field>
          </div>
          <div>
            <h5 className="mb-1.5 text-[12px] font-semibold text-ink-soft">Materiais utilizados (estruturado, opcional)</h5>
            <p className="mb-2 text-[11.5px] text-muted">
              Registre nome, quantidade, unidade e observações de cada material. O resumo é incluído automaticamente no
              prontuário e na cópia integral.
            </p>
            <MaterialsEditor rows={form.materialsList} onChange={(rows) => setForm((f) => ({ ...f, materialsList: rows }))} disabled={saving} idPrefix="evo-mat" />
          </div>
          <Field label="Visto do assistente (opcional)" htmlFor="evo-visto" hint="Nome/registro de quem auxiliou o atendimento.">
            <Input
              id="evo-visto"
              value={form.assistantVisto}
              onChange={(e) => setForm((f) => ({ ...f, assistantVisto: e.target.value }))}
              maxLength={160}
              disabled={saving}
            />
          </Field>

          <div className="grid gap-2 sm:grid-cols-2">
            <div className="rounded-xl border border-border bg-surface p-3">
              <Checkbox
                checked={form.justifiedAbsence}
                onChange={(v) => setForm((f) => ({ ...f, justifiedAbsence: v, unjustifiedAbsence: v ? false : f.unjustifiedAbsence }))}
                disabled={saving}
                label={<span className="font-medium text-ink">Ausência justificada</span>}
              />
            </div>
            <div className="rounded-xl border border-border bg-surface p-3">
              <Checkbox
                checked={form.unjustifiedAbsence}
                onChange={(v) => setForm((f) => ({ ...f, unjustifiedAbsence: v, justifiedAbsence: v ? false : f.justifiedAbsence }))}
                disabled={saving}
                label={<span className="font-medium text-ink">Ausência injustificada</span>}
              />
            </div>
          </div>

          {plannedEntries.length > 0 ? (
            <div className="rounded-2xl border border-primary/25 bg-primary-50/30 p-3">
              <div className="mb-2 flex items-center gap-2">
                <CheckCircle2 className="size-4 text-primary" aria-hidden="true" />
                <h5 className="text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">
                  Achados planejados do odontograma executados nesta sessão
                </h5>
              </div>
              <p className="mb-2 text-[11.5px] text-muted">
                Marcar um item cria o registro executado (fase Executado) vinculado a esta evolução, sem alterar o planejado nem o
                inicial.
              </p>
              <ul className="max-h-52 space-y-1.5 overflow-y-auto pr-1">
                {plannedEntries.map((entry) => (
                  <li key={entry.id} className="rounded-lg border border-border bg-surface px-2.5 py-2">
                    <Checkbox
                      checked={form.plannedIds.includes(entry.id)}
                      onChange={() => togglePlanned(entry.id)}
                      disabled={saving}
                      label={
                        <span className="text-[12px] text-ink">
                          <strong>Dente {entry.tooth_code}</strong> · {odontogramConditionLabel(entry.condition)} ·{" "}
                          {odontogramLayerLabel(entry.layer)} · {odontogramPhaseLabel(entry.phase)}
                        </span>
                      }
                    />
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          <div>
            <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Assinatura do paciente (opcional)</h5>
            <SegmentedControl
              options={PATIENT_SIGNATURE_OPTIONS}
              value={form.patientSignatureMode}
              onChange={(v) => {
                setForm((f) => ({
                  ...f,
                  patientSignatureMode: v as FormState["patientSignatureMode"],
                  signerType: signerOptions.some((o) => o.id === f.signerType) ? f.signerType : defaultSignerType,
                  patientSignature: v === "SCREEN" ? f.patientSignature : "",
                }));
                setFormError(null);
              }}
              ariaLabel="Forma de assinatura do paciente na evolução"
            />
            {form.patientSignatureMode !== "NONE" ? (
              <div className="mt-3 max-w-md">
                <Field
                  label="Quem assina"
                  htmlFor="evo-signer"
                  hint={
                    signerOptions.length === 1
                      ? "Definido pela capacidade civil do paciente (idade)."
                      : "Escolha o paciente ou assinatura a rogo (exige testemunha no visto do assistente)."
                  }
                >
                  <Select
                    id="evo-signer"
                    value={signerOptions.some((o) => o.id === form.signerType) ? form.signerType : defaultSignerType}
                    onChange={(e) => setForm((f) => ({ ...f, signerType: e.target.value }))}
                    disabled={saving}
                  >
                    {signerOptions.map((o) => (
                      <option key={o.id} value={o.id}>
                        {o.label}
                      </option>
                    ))}
                  </Select>
                </Field>
              </div>
            ) : null}
            {form.patientSignatureMode === "SCREEN" ? (
              <div className="mt-3 max-w-xl">
                <SignaturePad
                  value={form.patientSignature}
                  onChange={(dataUrl) => setForm((f) => ({ ...f, patientSignature: dataUrl }))}
                  disabled={saving}
                />
              </div>
            ) : null}
          </div>

          {formError ? (
            <Callout tone="danger" title="Não foi possível salvar">
              {formError}
            </Callout>
          ) : null}
        </div>
      </Modal>

      {/* Modal de adendo / retificação */}
      <Modal
        open={correctionFor !== null}
        onClose={() => {
          if (!savingCorr) setCorrectionFor(null);
        }}
        title={correctionMode === "RETIFICATION" ? "Retificar evolução clínica" : "Adicionar adendo"}
        description="O registro original é preservado integralmente. A correção é vinculada a ele com motivo, data e autoria."
        size="lg"
        footer={
          <>
            <Button variant="secondary" onClick={() => setCorrectionFor(null)} disabled={savingCorr}>
              Cancelar
            </Button>
            <Button onClick={() => void handleCorrection()} loading={savingCorr}>
              {!savingCorr ? <FilePlus2 className="size-4" aria-hidden="true" /> : null}
              {correctionMode === "RETIFICATION" ? "Registrar retificação" : "Registrar adendo"}
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {correctionFor ? (
            <div className="rounded-xl border border-border bg-surface-2/50 px-3.5 py-2.5 text-[12px] text-muted">
              <span className="font-semibold text-ink-soft">Registro de {formatDateTimeBR(correctionFor.created_at)}:</span>{" "}
              <span className="line-clamp-2">{correctionFor.description}</span>
            </div>
          ) : null}
          <Callout
            tone={correctionMode === "RETIFICATION" ? "danger" : "primary"}
            icon={<ShieldAlert className="size-4" aria-hidden="true" />}
            title={correctionMode === "RETIFICATION" ? "Retificação (FAQ 08)" : "Adendo"}
          >
            {correctionMode === "RETIFICATION"
              ? "A retificação corrige informação incorreta do registro original. O motivo é obrigatório e fica visível no prontuário e no PDF."
              : "O adendo complementa o registro sem alterar o texto original. O motivo é obrigatório."}
          </Callout>
          <Field label="Motivo (obrigatório)" htmlFor="corr-reason">
            <Textarea
              id="corr-reason"
              rows={2}
              value={corrReason}
              onChange={(e) => setCorrReason(e.target.value)}
              placeholder={
                correctionMode === "RETIFICATION"
                  ? "Ex.: correção do dente registrado incorretamente na descrição"
                  : "Ex.: complemento sobre a conduta após retorno"
              }
              maxLength={1000}
              disabled={savingCorr}
              invalid={corrError !== null && corrReason.trim() === ""}
            />
          </Field>
          <Field label={correctionMode === "RETIFICATION" ? "Texto retificado" : "Descrição do adendo"} htmlFor="corr-desc">
            <Textarea
              id="corr-desc"
              rows={4}
              value={corrDescription}
              onChange={(e) => setCorrDescription(e.target.value)}
              placeholder={correctionMode === "RETIFICATION" ? "Descreva a informação correta" : "Complemento ou esclarecimento..."}
              maxLength={4000}
              disabled={savingCorr}
              invalid={corrError !== null && corrDescription.trim() === ""}
            />
          </Field>
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Região / dentes" htmlFor="corr-region">
              <Input
                id="corr-region"
                value={corrRegion}
                onChange={(e) => setCorrRegion(e.target.value)}
                maxLength={200}
                disabled={savingCorr}
              />
            </Field>
            <Field label="Procedimentos realizados" htmlFor="corr-proc">
              <Input
                id="corr-proc"
                value={corrProcedures}
                onChange={(e) => setCorrProcedures(e.target.value)}
                maxLength={1000}
                disabled={savingCorr}
              />
            </Field>
            <Field label="Intercorrências" htmlFor="corr-inter">
              <Input
                id="corr-inter"
                value={corrIntercurrences}
                onChange={(e) => setCorrIntercurrences(e.target.value)}
                maxLength={1000}
                disabled={savingCorr}
              />
            </Field>
            <Field label="Orientações" htmlFor="corr-guide">
              <Input
                id="corr-guide"
                value={corrGuidance}
                onChange={(e) => setCorrGuidance(e.target.value)}
                maxLength={1000}
                disabled={savingCorr}
              />
            </Field>
            <Field label="Exames solicitados" htmlFor="corr-exams">
              <Input
                id="corr-exams"
                value={corrExams}
                onChange={(e) => setCorrExams(e.target.value)}
                maxLength={1000}
                disabled={savingCorr}
              />
            </Field>
          </div>
          <div>
            <h5 className="mb-1.5 text-[12px] font-semibold text-ink-soft">Materiais utilizados (estruturado, opcional)</h5>
            <MaterialsEditor rows={corrMaterialsList} onChange={setCorrMaterialsList} disabled={savingCorr} idPrefix="corr-mat" />
          </div>
          {corrError ? (
            <Callout tone="danger" title="Não foi possível registrar">
              {corrError}
            </Callout>
          ) : null}
        </div>
      </Modal>
    </div>
  );
}
