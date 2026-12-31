import { useCallback, useEffect, useState } from "react";
import { CheckCircle2, FileCheck2, Plus, RefreshCw, Save, X } from "lucide-react";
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
  Select,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { DraftBanner } from "../../components/DraftBanner";
import { useDraftSnapshot } from "../../lib/draft";
import { api, errorMessage } from "../../lib/ipc";
import { formatDateTimeBR } from "../../lib/format";
import type { ClinicalDiagnosis, Patient, PhysicalExam, Session } from "../../lib/types";

/** Diagnóstico clínico (CID, suspeita de lesão, necessidade de encaminhamento). */
export function ClinicalDiagnosisTab({
  patient,
  session,
  canManage,
}: {
  patient: Patient;
  session: Session;
  canManage: boolean;
}) {
  const toast = useToast();
  const [list, setList] = useState<ClinicalDiagnosis[] | null>(null);
  const [exams, setExams] = useState<PhysicalExam[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [formOpen, setFormOpen] = useState(false);
  const [description, setDescription] = useState("");
  const [cid, setCid] = useState("");
  const [examId, setExamId] = useState("");
  const [suspected, setSuspected] = useState(false);
  const [referral, setReferral] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const diagDraft = useDraftSnapshot(
    formOpen ? `diagnostico:${patient.id}` : null,
    { description: "", cid: "", examId: "", suspected: false, referral: false },
    { description, cid, examId, suspected, referral },
    (d) => {
      setDescription(d.description ?? "");
      setCid(d.cid ?? "");
      setExamId(d.examId ?? "");
      setSuspected(Boolean(d.suspected));
      setReferral(Boolean(d.referral));
    },
    "diagnóstico clínico",
  );

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [diagnoses, examList] = await Promise.all([
        api.clinicalDiagnosisList(patient.id),
        api.physicalExamList(patient.id),
      ]);
      setList(diagnoses);
      setExams(examList);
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

  const reset = () => {
    setDescription("");
    setCid("");
    setExamId("");
    setSuspected(false);
    setReferral(false);
    setFormError(null);
  };

  const handleSave = async () => {
    if (!editable || saving) return;
    setFormError(null);
    if (!description.trim()) {
      setFormError("Informe a descrição do diagnóstico.");
      return;
    }
    setSaving(true);
    try {
      await api.clinicalDiagnosisAdd({
        patient_id: patient.id,
        physical_exam_id: examId || null,
        dentist_id: session.user?.dentist_id ?? null,
        description: description.trim(),
        cid: cid.trim(),
        suspected_lesion: suspected,
        referral_required: referral,
      });
      toast.success("Diagnóstico clínico registrado.");
      diagDraft.clearDraft();
      reset();
      setFormOpen(false);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-4">
      <SectionCard
        icon={<FileCheck2 className="size-[18px]" aria-hidden="true" />}
        title="Diagnóstico clínico"
        subtitle="Hipóteses diagnósticas, CID, suspeita de lesão e encaminhamento"
        tone="accent"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading && list !== null}>
              {!(loading && list !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage ? (
              <Button
                size="sm"
                onClick={() => {
                  reset();
                  setFormOpen(true);
                }}
                disabled={!editable || formOpen}
              >
                <Plus className="size-3.5" aria-hidden="true" />
                Novo diagnóstico
              </Button>
            ) : null}
          </>
        }
      >
        {!patient.active ? (
          <Callout tone="warning" title="Paciente arquivado">
            Novos diagnósticos estão bloqueados enquanto o paciente estiver arquivado.
          </Callout>
        ) : null}
        {!canManage ? (
          <p className="text-[12px] text-muted">Seu perfil possui acesso somente para visualização dos diagnósticos.</p>
        ) : null}

        {formOpen && editable ? (
          <div className="mt-4 rounded-2xl border border-primary/25 bg-primary-50/30 p-4">
            <div className="mb-4 flex items-center justify-between gap-2">
              <h4 className="text-[14px] font-semibold text-ink">Novo diagnóstico clínico</h4>
              <Button variant="ghost" size="sm" onClick={() => setFormOpen(false)} disabled={saving}>
                <X className="size-3.5" aria-hidden="true" />
                Cancelar
              </Button>
            </div>
            <div className="space-y-4">
              <DraftBanner
                restored={diagDraft.restored}
                onDiscard={diagDraft.discardDraft}
                label="Rascunho do diagnóstico recuperado"
                description="Os dados preenchidos foram preservados após bloqueio ou saída da tela. Revise antes de registrar."
              />
              <div className="grid gap-3 sm:grid-cols-3">
                <Field label="CID (opcional)" htmlFor="diag-cid" className="sm:col-span-1">
                  <Input id="diag-cid" value={cid} onChange={(e) => setCid(e.target.value)} placeholder="Ex.: K02.1, K05.3" maxLength={30} disabled={saving} />
                </Field>
                <Field label="Exame clínico relacionado (opcional)" htmlFor="diag-exam" className="sm:col-span-2">
                  <Select id="diag-exam" value={examId} onChange={(e) => setExamId(e.target.value)} disabled={saving}>
                    <option value="">Não vincular a um exame</option>
                    {exams.map((e) => (
                      <option key={e.id} value={e.id}>
                        Exame de {formatDateTimeBR(e.exam_date)}
                        {e.diagnosis ? ` — ${e.diagnosis.slice(0, 60)}` : ""}
                      </option>
                    ))}
                  </Select>
                </Field>
              </div>
              <Field label="Descrição do diagnóstico ou hipótese" htmlFor="diag-desc">
                <Textarea
                  id="diag-desc"
                  rows={3}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Descreva os achados e a(s) hipótese(s) diagnóstica(s)"
                  maxLength={4000}
                  disabled={saving}
                  invalid={formError !== null && description.trim() === ""}
                />
              </Field>
              <div className="grid gap-2 sm:grid-cols-2">
                <div className="rounded-xl border border-border bg-surface p-3">
                  <Checkbox
                    checked={suspected}
                    onChange={setSuspected}
                    disabled={saving}
                    label={<span className="font-medium text-ink">Suspeita de lesão (requer atenção / investigação)</span>}
                  />
                </div>
                <div className="rounded-xl border border-border bg-surface p-3">
                  <Checkbox
                    checked={referral}
                    onChange={setReferral}
                    disabled={saving}
                    label={<span className="font-medium text-ink">Necessário encaminhamento a outro profissional</span>}
                  />
                </div>
              </div>
              {formError ? (
                <Callout tone="danger" title="Não foi possível registrar o diagnóstico">
                  {formError}
                </Callout>
              ) : null}
              <div className="flex flex-wrap items-center justify-end gap-2">
                <Button variant="secondary" onClick={() => setFormOpen(false)} disabled={saving}>
                  Cancelar
                </Button>
                <Button onClick={() => void handleSave()} loading={saving}>
                  {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
                  Registrar diagnóstico
                </Button>
              </div>
            </div>
          </div>
        ) : null}
      </SectionCard>

      {error ? (
        <Callout tone="danger" title="Falha ao carregar diagnósticos">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span>{error}</span>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
              Tentar novamente
            </Button>
          </div>
        </Callout>
      ) : list === null && loading ? (
        <LoadingBlock label="Carregando diagnósticos..." />
      ) : list && list.length === 0 ? (
        <EmptyState
          icon={<FileCheck2 className="size-5" aria-hidden="true" />}
          title="Nenhum diagnóstico clínico registrado"
          description={
            canManage
              ? "Registre as hipóteses diagnósticas do paciente com CID quando aplicável."
              : "Ainda não há diagnóstico clínico registrado para este paciente."
          }
        />
      ) : (
        <div className="space-y-3">
          {(list ?? []).map((d) => (
            <div key={d.id} className="card p-4">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h3 className="text-[13.5px] font-semibold text-ink">{d.cid ? `CID ${d.cid}` : "Diagnóstico clínico"}</h3>
                    {d.cid ? <Badge tone="accent">CID</Badge> : null}
                    {d.suspected_lesion ? <Badge tone="warning">Suspeita de lesão</Badge> : null}
                    {d.referral_required ? <Badge tone="danger">Encaminhamento necessário</Badge> : null}
                  </div>
                  <p className="mt-1 text-[11.5px] text-muted">
                    {formatDateTimeBR(d.created_at)}
                    {d.created_by_name ? ` · ${d.created_by_name}` : ""}
                    {d.physical_exam_id ? " · vinculado a exame clínico" : ""}
                  </p>
                </div>
                {!d.suspected_lesion && !d.referral_required ? (
                  <span className="inline-flex items-center gap-1 text-[11.5px] text-success">
                    <CheckCircle2 className="size-3.5" aria-hidden="true" />
                    Registro ambulatorial
                  </span>
                ) : null}
              </div>
              <p className="mt-2 whitespace-pre-wrap text-[12.5px] text-ink-soft">{d.description}</p>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
