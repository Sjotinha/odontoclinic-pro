import { useCallback, useEffect, useState } from "react";
import { RefreshCw, Save, ShieldCheck, UserRound } from "lucide-react";
import { Badge, Button, Callout, Field, Input, LoadingBlock, SectionCard, Textarea } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import type { Patient, PatientCfoExtra } from "../../lib/types";

const EMPTY: PatientCfoExtra = {
  nome_social: "",
  contato_emergencia_nome: "",
  contato_emergencia_parentesco: "",
  contato_emergencia_telefone: "",
  responsavel_parentesco: "",
  origem_indicacao: "",
  observacoes_clinicas: "",
  extra: {},
};

/** Ficha CFO do paciente: dados complementares de identificação e contato (Manual CFO). */
export function PatientCfoTab({
  patient,
  canManage,
  onPatientUpdated,
}: {
  patient: Patient;
  canManage: boolean;
  onPatientUpdated?: () => void;
}) {
  const toast = useToast();
  const [original, setOriginal] = useState<PatientCfoExtra | null>(null);
  const [form, setForm] = useState<PatientCfoExtra>(EMPTY);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.patientCfoGet(patient.id);
      setOriginal(res);
      setForm(res);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [patient.id]);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  const set = (key: keyof PatientCfoExtra, value: string) => setForm((f) => ({ ...f, [key]: value }));

  const editable = canManage && patient.active;
  const dirty = original !== null && JSON.stringify(original) !== JSON.stringify(form);

  const handleSave = async () => {
    if (!editable || saving) return;
    setSaving(true);
    try {
      const res = await api.patientCfoSave(patient.id, form);
      setOriginal(res);
      setForm(res);
      toast.success("Ficha CFO do paciente salva.");
      onPatientUpdated?.();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  if (loading && original === null && !error) {
    return <LoadingBlock label="Carregando ficha CFO do paciente..." />;
  }

  if (error && original === null) {
    return (
      <Callout tone="danger" title="Falha ao carregar a ficha CFO">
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
      <SectionCard
        icon={<UserRound className="size-[18px]" aria-hidden="true" />}
        title="Ficha CFO do paciente"
        subtitle="Dados complementares de identificação, contato de emergência e responsável legal"
        tone="accent"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading}>
              {!loading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage ? (
              <Button size="sm" onClick={() => void handleSave()} loading={saving} disabled={!editable || !dirty}>
                {!saving ? <Save className="size-3.5" aria-hidden="true" /> : null}
                Salvar ficha
              </Button>
            ) : null}
          </>
        }
      >
        <Callout tone="primary" icon={<ShieldCheck className="size-4" aria-hidden="true" />} title="Dados pessoais e LGPD">
          Estes dados integram o prontuário odontológico único e são tratados para a continuidade do cuidado e cumprimento de
          obrigação legal (Lei 13.709/2018). A visualização e a alteração ficam registradas na trilha de auditoria.
        </Callout>

        {!patient.active ? (
          <Callout tone="warning" className="mt-3" title="Paciente arquivado">
            Os dados complementares não podem ser alterados enquanto o paciente estiver arquivado.
          </Callout>
        ) : null}
        {!canManage ? (
          <p className="mt-3 text-[12px] text-muted">Seu perfil possui acesso somente para visualização da ficha CFO.</p>
        ) : null}

        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          <Field label="Nome social" htmlFor="cfo-nome-social">
            <Input
              id="cfo-nome-social"
              value={form.nome_social}
              onChange={(e) => set("nome_social", e.target.value)}
              placeholder="Nome social, se houver"
              maxLength={160}
              disabled={!editable}
            />
          </Field>
          <Field label="Parentesco do responsável legal" htmlFor="cfo-resp-parentesco" hint="Para pacientes menores ou incapazes.">
            <Input
              id="cfo-resp-parentesco"
              value={form.responsavel_parentesco}
              onChange={(e) => set("responsavel_parentesco", e.target.value)}
              placeholder="Ex.: mãe, pai, tutor"
              maxLength={80}
              disabled={!editable}
            />
          </Field>
        </div>

        <div className="mt-4">
          <h4 className="mb-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Contato de emergência</h4>
          <div className="grid gap-3 sm:grid-cols-3">
            <Field label="Nome" htmlFor="cfo-emerg-nome">
              <Input
                id="cfo-emerg-nome"
                value={form.contato_emergencia_nome}
                onChange={(e) => set("contato_emergencia_nome", e.target.value)}
                maxLength={160}
                disabled={!editable}
              />
            </Field>
            <Field label="Parentesco" htmlFor="cfo-emerg-parentesco">
              <Input
                id="cfo-emerg-parentesco"
                value={form.contato_emergencia_parentesco}
                onChange={(e) => set("contato_emergencia_parentesco", e.target.value)}
                placeholder="Ex.: cônjuge, irmã"
                maxLength={80}
                disabled={!editable}
              />
            </Field>
            <Field label="Telefone" htmlFor="cfo-emerg-telefone">
              <Input
                id="cfo-emerg-telefone"
                value={form.contato_emergencia_telefone}
                onChange={(e) => set("contato_emergencia_telefone", e.target.value)}
                placeholder="(00) 00000-0000"
                maxLength={40}
                disabled={!editable}
              />
            </Field>
          </div>
        </div>

        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          <Field label="Origem / indicação" htmlFor="cfo-origem">
            <Input
              id="cfo-origem"
              value={form.origem_indicacao}
              onChange={(e) => set("origem_indicacao", e.target.value)}
              placeholder="Como chegou à clínica"
              maxLength={200}
              disabled={!editable}
            />
          </Field>
          <Field label="Observações clínicas complementares" htmlFor="cfo-obs">
            <Textarea
              id="cfo-obs"
              rows={3}
              value={form.observacoes_clinicas}
              onChange={(e) => set("observacoes_clinicas", e.target.value)}
              placeholder="Informações relevantes para o atendimento"
              maxLength={4000}
              disabled={!editable}
            />
          </Field>
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3 text-[11.5px] text-muted">
          <span>
            Paciente: <strong className="text-ink-soft">{patient.nome_completo}</strong>
            {patient.data_nascimento ? ` · nascimento ${patient.data_nascimento.split("-").reverse().join("/")}` : ""}
          </span>
          <Badge tone={dirty ? "warning" : "neutral"}>{dirty ? "Alterações não salvas" : "Sem alterações pendentes"}</Badge>
        </div>
      </SectionCard>
    </div>
  );
}
