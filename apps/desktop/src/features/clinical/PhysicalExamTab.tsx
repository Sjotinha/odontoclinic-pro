import { useCallback, useEffect, useMemo, useState } from "react";
import { Plus, RefreshCw, Save, Stethoscope, X } from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  SectionCard,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { DraftBanner } from "../../components/DraftBanner";
import { useDraftSnapshot } from "../../lib/draft";
import { api, errorMessage } from "../../lib/ipc";
import { bloodPressureAlert, heartRateAlert, heartRateError, parseBloodPressure } from "../../lib/clinical";
import { formatDateTimeBR } from "../../lib/format";
import type { Patient, PhysicalExam, PhysicalExamInput, Session } from "../../lib/types";

const EMPTY_FORM = {
  id: "",
  examDate: "",
  biotype: "",
  heartRate: "",
  bloodPressure: "",
  ambulation: "",
  emotionalState: "",
  facialSymmetry: "",
  lymphNodes: "",
  extraoral: "",
  intraoral: "",
  occlusionAngle: "",
  anteriorGuidance: "",
  laterality: "",
  occlusalInterferences: "",
  dtm: "",
  diagnosis: "",
  notes: "",
};

function localInputFromDate(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function localInputFromIso(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return localInputFromDate(d);
}

export function PhysicalExamTab({
  patient,
  session,
  canManage,
}: {
  patient: Patient;
  session: Session;
  canManage: boolean;
}) {
  const toast = useToast();
  const [list, setList] = useState<PhysicalExam[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [formOpen, setFormOpen] = useState(false);
  const [form, setForm] = useState(EMPTY_FORM);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const examDraftInitial = useMemo(() => ({ ...EMPTY_FORM, examDate: localInputFromDate(new Date()) }), [formOpen]);
  const examDraft = useDraftSnapshot(
    formOpen && !form.id ? `exame-fisico:${patient.id}` : null,
    examDraftInitial,
    form,
    (d) => setForm({ ...EMPTY_FORM, ...d }),
    "exame clínico",
  );

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.physicalExamList(patient.id);
      setList(res);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [patient.id]);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  const editable = canManage && patient.active;
  const set = (key: keyof typeof EMPTY_FORM, value: string) => setForm((f) => ({ ...f, [key]: value }));

  const openNew = () => {
    setForm({ ...EMPTY_FORM, examDate: localInputFromDate(new Date()) });
    setFormError(null);
    setFormOpen(true);
  };
  void examDraft;

  const openEdit = (exam: PhysicalExam) => {
    setForm({
      id: exam.id,
      examDate: localInputFromIso(exam.exam_date),
      biotype: exam.biotype,
      heartRate: exam.heart_rate_bpm !== null ? String(exam.heart_rate_bpm) : "",
      bloodPressure: exam.blood_pressure,
      ambulation: exam.ambulation,
      emotionalState: exam.emotional_state,
      facialSymmetry: exam.facial_symmetry,
      lymphNodes: exam.lymph_nodes,
      extraoral: exam.extraoral,
      intraoral: exam.intraoral,
      occlusionAngle: exam.occlusion_angle,
      anteriorGuidance: exam.anterior_guidance,
      laterality: exam.laterality,
      occlusalInterferences: exam.occlusal_interferences,
      dtm: exam.dtm,
      diagnosis: exam.diagnosis,
      notes: exam.notes,
    });
    setFormError(null);
    setFormOpen(true);
  };

  const handleSave = async () => {
    if (!editable || saving) return;
    setFormError(null);
    if (!form.examDate) {
      setFormError("Informe a data e hora do exame clínico.");
      return;
    }
    let heartRate: number | null = null;
    if (form.heartRate.trim()) {
      const n = Number(form.heartRate.trim());
      if (!Number.isFinite(n) || !Number.isInteger(n) || n < 20 || n > 260) {
        setFormError("Frequência cardíaca deve ser um inteiro entre 20 e 260 bpm.");
        return;
      }
      heartRate = n;
    }
    if (form.bloodPressure.trim()) {
      const bp = parseBloodPressure(form.bloodPressure);
      if (!bp) {
        setFormError("Pressão arterial inválida. Use o formato sistólica/diastólica, por exemplo: 120/80 mmHg.");
        return;
      }
      if (bp.systolic < 60 || bp.systolic > 260 || bp.diastolic < 30 || bp.diastolic > 160 || bp.systolic <= bp.diastolic) {
        setFormError("Pressão arterial fora da faixa plausível (sistólica 60–260, diastólica 30–160, sistólica maior que diastólica).");
        return;
      }
    }
    setFormError(null);
    const examDate = new Date(form.examDate);
    if (Number.isNaN(examDate.getTime())) {
      setFormError("Data do exame clínico inválida.");
      return;
    }
    const input: PhysicalExamInput = {
      id: form.id || null,
      patient_id: patient.id,
      dentist_id: session.user?.dentist_id ?? null,
      exam_date: examDate.toISOString(),
      biotype: form.biotype,
      heart_rate_bpm: heartRate,
      blood_pressure: form.bloodPressure,
      ambulation: form.ambulation,
      emotional_state: form.emotionalState,
      facial_symmetry: form.facialSymmetry,
      lymph_nodes: form.lymphNodes,
      extraoral: form.extraoral,
      intraoral: form.intraoral,
      occlusion_angle: form.occlusionAngle,
      anterior_guidance: form.anteriorGuidance,
      laterality: form.laterality,
      occlusal_interferences: form.occlusalInterferences,
      dtm: form.dtm,
      diagnosis: form.diagnosis,
      notes: form.notes,
      extra: {},
    };
    setSaving(true);
    try {
      await api.physicalExamSave(input);
      toast.success(form.id ? "Exame clínico atualizado." : "Exame clínico registrado.");
      examDraft.clearDraft();
      setFormOpen(false);
      setForm(EMPTY_FORM);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const summaryRows = (exam: PhysicalExam): [string, string][] =>
    [
      ["Biotipo", exam.biotype],
      ["Frequência cardíaca", exam.heart_rate_bpm !== null ? `${exam.heart_rate_bpm} bpm` : ""],
      ["Pressão arterial", exam.blood_pressure],
      ["Deambulação", exam.ambulation],
      ["Estado emocional", exam.emotional_state],
      ["Simetria facial", exam.facial_symmetry],
      ["Linfonodos", exam.lymph_nodes],
      ["Exame extraoral", exam.extraoral],
      ["Exame intraoral", exam.intraoral],
      ["Classificação de Angle", exam.occlusion_angle],
      ["Guia anterior", exam.anterior_guidance],
      ["Lateralidade", exam.laterality],
      ["Interferências oclusais", exam.occlusal_interferences],
      ["DTM", exam.dtm],
      ["Hipótese diagnóstica", exam.diagnosis],
      ["Observações", exam.notes],
    ].filter(([, v]) => v.trim().length > 0) as [string, string][];

  return (
    <div className="space-y-4">
      <SectionCard
        icon={<Stethoscope className="size-[18px]" aria-hidden="true" />}
        title="Exame clínico (exame físico e odontológico)"
        subtitle="Biotipo, sinais vitais, exame extraoral e intraoral, oclusão, DTM e hipótese diagnóstica"
        tone="accent"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading && list !== null}>
              {!(loading && list !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage ? (
              <Button size="sm" onClick={openNew} disabled={!editable || formOpen}>
                <Plus className="size-3.5" aria-hidden="true" />
                Novo exame clínico
              </Button>
            ) : null}
          </>
        }
      >
        {!patient.active ? (
          <Callout tone="warning" title="Paciente arquivado">
            Novos registros de exame clínico estão bloqueados enquanto o paciente estiver arquivado.
          </Callout>
        ) : null}
        {!canManage ? (
          <p className="text-[12px] text-muted">Seu perfil possui acesso somente para visualização do exame clínico.</p>
        ) : null}

        {formOpen && editable ? (
          <div className="mt-4 rounded-2xl border border-primary/25 bg-primary-50/30 p-4">
            <div className="mb-4 flex items-center justify-between gap-2">
              <div>
                <h4 className="text-[14px] font-semibold text-ink">{form.id ? "Editar exame clínico" : "Novo exame clínico"}</h4>
                <p className="text-[12px] text-muted">Registre os achados do exame físico e odontológico da consulta.</p>
              </div>
              <Button variant="ghost" size="sm" onClick={() => setFormOpen(false)} disabled={saving}>
                <X className="size-3.5" aria-hidden="true" />
                Cancelar
              </Button>
            </div>

            <div className="space-y-4">
              <DraftBanner
                restored={examDraft.restored}
                onDiscard={examDraft.discardDraft}
                label="Rascunho do exame clínico recuperado"
                description="Os achados preenchidos foram preservados após bloqueio ou saída da tela. Revise antes de salvar."
              />
              <div className="grid gap-3 sm:grid-cols-3">
                <Field label="Data e hora do exame" htmlFor="exam-date">
                  <Input id="exam-date" type="datetime-local" value={form.examDate} onChange={(e) => set("examDate", e.target.value)} disabled={saving} />
                </Field>
                <Field label="Biotipo" htmlFor="exam-biotype">
                  <Input id="exam-biotype" value={form.biotype} onChange={(e) => set("biotype", e.target.value)} placeholder="Ex.: ectomorfo, mesomorfo, endomorfo" maxLength={80} disabled={saving} />
                </Field>
                <Field
                  label="Frequência cardíaca (bpm)"
                  htmlFor="exam-hr"
                  hint={
                    heartRateError(form.heartRate) ??
                    heartRateAlert(form.heartRate) ??
                    "Faixa de referência em repouso: 60-100 bpm."
                  }
                >
                  <Input
                    id="exam-hr"
                    type="number"
                    min={20}
                    max={260}
                    value={form.heartRate}
                    onChange={(e) => set("heartRate", e.target.value)}
                    placeholder="Ex.: 72"
                    invalid={heartRateError(form.heartRate) !== null || heartRateAlert(form.heartRate) !== null}
                    disabled={saving}
                  />
                </Field>
                <Field
                  label="Pressão arterial"
                  htmlFor="exam-bp"
                  hint={bloodPressureAlert(form.bloodPressure) ?? "Formato: sistólica/diastólica (ex.: 120/80 mmHg)."}
                >
                  <Input id="exam-bp" value={form.bloodPressure} onChange={(e) => set("bloodPressure", e.target.value)} placeholder="Ex.: 120/80 mmHg" maxLength={40} invalid={bloodPressureAlert(form.bloodPressure) !== null} disabled={saving} />
                </Field>
                <Field label="Deambulação" htmlFor="exam-amb">
                  <Input id="exam-amb" value={form.ambulation} onChange={(e) => set("ambulation", e.target.value)} placeholder="Ex.: deambula sem auxílio" maxLength={80} disabled={saving} />
                </Field>
                <Field label="Estado emocional / comportamento" htmlFor="exam-emo">
                  <Input id="exam-emo" value={form.emotionalState} onChange={(e) => set("emotionalState", e.target.value)} placeholder="Ex.: calmo, ansioso, colaborativo" maxLength={120} disabled={saving} />
                </Field>
                <Field label="Simetria facial" htmlFor="exam-face">
                  <Input id="exam-face" value={form.facialSymmetry} onChange={(e) => set("facialSymmetry", e.target.value)} placeholder="Ex.: simétrico, assimetria em terço inferior" maxLength={120} disabled={saving} />
                </Field>
                <Field label="Linfonodos" htmlFor="exam-lymph">
                  <Input id="exam-lymph" value={form.lymphNodes} onChange={(e) => set("lymphNodes", e.target.value)} placeholder="Ex.: não palpáveis, dolorosos à palpação" maxLength={200} disabled={saving} />
                </Field>
                <Field label="Lateralidade" htmlFor="exam-lat">
                  <Input id="exam-lat" value={form.laterality} onChange={(e) => set("laterality", e.target.value)} placeholder="Ex.: destro, canhoto" maxLength={80} disabled={saving} />
                </Field>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Exame extraoral" htmlFor="exam-extra">
                  <Textarea id="exam-extra" rows={2} value={form.extraoral} onChange={(e) => set("extraoral", e.target.value)} placeholder="Pele, face, ATM, lábios, musculatura..." maxLength={4000} disabled={saving} />
                </Field>
                <Field label="Exame intraoral" htmlFor="exam-intra">
                  <Textarea id="exam-intra" rows={2} value={form.intraoral} onChange={(e) => set("intraoral", e.target.value)} placeholder="Mucosa, gengiva, língua, assoalho bucal, dentes..." maxLength={4000} disabled={saving} />
                </Field>
                <Field label="Classificação de Angle" htmlFor="exam-angle">
                  <Input id="exam-angle" value={form.occlusionAngle} onChange={(e) => set("occlusionAngle", e.target.value)} placeholder="Ex.: Classe I de Angle" maxLength={80} disabled={saving} />
                </Field>
                <Field label="Guia anterior" htmlFor="exam-guide">
                  <Input id="exam-guide" value={form.anteriorGuidance} onChange={(e) => set("anteriorGuidance", e.target.value)} placeholder="Ex.: guia incisiva presente" maxLength={160} disabled={saving} />
                </Field>
                <Field label="Interferências oclusais" htmlFor="exam-interf">
                  <Textarea id="exam-interf" rows={2} value={form.occlusalInterferences} onChange={(e) => set("occlusalInterferences", e.target.value)} maxLength={4000} disabled={saving} />
                </Field>
                <Field label="DTM (disfunção temporomandibular)" htmlFor="exam-dtm">
                  <Textarea id="exam-dtm" rows={2} value={form.dtm} onChange={(e) => set("dtm", e.target.value)} placeholder="Ruídos, dor à palpação, limitação de abertura..." maxLength={4000} disabled={saving} />
                </Field>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Hipótese diagnóstica" htmlFor="exam-diag">
                  <Textarea id="exam-diag" rows={3} value={form.diagnosis} onChange={(e) => set("diagnosis", e.target.value)} maxLength={4000} disabled={saving} />
                </Field>
                <Field label="Observações" htmlFor="exam-notes">
                  <Textarea id="exam-notes" rows={3} value={form.notes} onChange={(e) => set("notes", e.target.value)} maxLength={4000} disabled={saving} />
                </Field>
              </div>

              {formError ? (
                <Callout tone="danger" title="Não foi possível salvar o exame clínico">
                  {formError}
                </Callout>
              ) : null}

              <div className="flex flex-wrap items-center justify-end gap-2">
                <Button variant="secondary" onClick={() => setFormOpen(false)} disabled={saving}>
                  Cancelar
                </Button>
                <Button onClick={() => void handleSave()} loading={saving}>
                  {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
                  Salvar exame clínico
                </Button>
              </div>
            </div>
          </div>
        ) : null}
      </SectionCard>

      {error ? (
        <Callout tone="danger" title="Falha ao carregar exames clínicos">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span>{error}</span>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
              Tentar novamente
            </Button>
          </div>
        </Callout>
      ) : list === null && loading ? (
        <LoadingBlock label="Carregando exames clínicos..." />
      ) : list && list.length === 0 ? (
        <EmptyState
          icon={<Stethoscope className="size-5" aria-hidden="true" />}
          title="Nenhum exame clínico registrado"
          description={
            canManage
              ? "Registre o primeiro exame clínico para documentar os achados do exame físico e odontológico."
              : "Ainda não há exame clínico registrado para este paciente."
          }
        />
      ) : (
        <div className="space-y-3">
          {(list ?? []).map((exam) => {
            const rows = summaryRows(exam);
            return (
              <div key={exam.id} className="card p-4">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div>
                    <h3 className="text-[13.5px] font-semibold text-ink">Exame clínico de {formatDateTimeBR(exam.exam_date)}</h3>
                    <p className="mt-0.5 text-[11.5px] text-muted">
                      {exam.dentist_name ? `Profissional: ${exam.dentist_name} · ` : ""}
                      Registrado em {formatDateTimeBR(exam.created_at)}
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    {exam.diagnosis ? <Badge tone="accent">Hipótese registrada</Badge> : null}
                    {canManage && patient.active ? (
                      <Button variant="secondary" size="sm" onClick={() => openEdit(exam)}>
                        Editar
                      </Button>
                    ) : null}
                  </div>
                </div>
                {rows.length === 0 ? (
                  <p className="mt-2 text-[12px] text-muted">Sem achados preenchidos.</p>
                ) : (
                  <dl className="mt-3 grid gap-x-5 gap-y-1.5 text-[12px] sm:grid-cols-2">
                    {rows.map(([label, value]) => (
                      <div key={label} className="min-w-0">
                        <dt className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-muted">{label}</dt>
                        <dd className="whitespace-pre-wrap text-ink-soft">{value}</dd>
                      </div>
                    ))}
                  </dl>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
