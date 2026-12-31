import { useCallback, useEffect, useState } from "react";
import { Building2, RefreshCw, Save, ShieldCheck } from "lucide-react";
import { Badge, Button, Callout, Field, Input, LoadingBlock, SectionCard, Select } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { BRAZILIAN_UFS } from "../../lib/format";
import type { ClinicCfo } from "../../lib/types";

const EMPTY: ClinicCfo = {
  entity_type: "PJ",
  professional_name: "",
  professional_cro_numero: "",
  professional_cro_uf: "",
  epao_cro_registration: "",
  cnes: "",
  rt_name: "",
  rt_cro_numero: "",
  rt_cro_uf: "",
  extra: {},
};

/**
 * Dados da clínica exigidos pelo Manual do Prontuário do Paciente (CFO):
 * razão social/natureza, responsável técnico, registro no CRO, EPAO e CNES.
 * Fica em seção própria com salvamento independente do formulário principal.
 */
export function ClinicCfoSection({ canManage }: { canManage: boolean }) {
  const toast = useToast();
  const [original, setOriginal] = useState<ClinicCfo | null>(null);
  const [form, setForm] = useState<ClinicCfo>(EMPTY);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.clinicCfoGet();
      setOriginal(res);
      setForm(res);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  const set = (key: keyof ClinicCfo, value: string) => {
    setSaveError(null);
    setForm((f) => ({ ...f, [key]: value }));
  };

  const dirty = original !== null && JSON.stringify(original) !== JSON.stringify(form);
  const editable = canManage;

  const handleSave = async () => {
    if (!editable || !dirty || saving) return;
    setSaveError(null);
    if (form.professional_cro_uf.trim() && !BRAZILIAN_UFS.includes(form.professional_cro_uf.trim().toUpperCase() as (typeof BRAZILIAN_UFS)[number])) {
      setSaveError("UF do CRO do profissional inválida.");
      return;
    }
    if (form.rt_cro_uf.trim() && !BRAZILIAN_UFS.includes(form.rt_cro_uf.trim().toUpperCase() as (typeof BRAZILIAN_UFS)[number])) {
      setSaveError("UF do CRO do responsável técnico inválida.");
      return;
    }
    setSaving(true);
    try {
      const res = await api.clinicCfoSave({
        ...form,
        professional_cro_uf: form.professional_cro_uf.trim().toUpperCase(),
        rt_cro_uf: form.rt_cro_uf.trim().toUpperCase(),
      });
      setOriginal(res);
      setForm(res);
      toast.success("Dados CFO da clínica salvos.");
    } catch (err) {
      setSaveError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <SectionCard
      icon={<Building2 className="size-[18px]" aria-hidden="true" />}
      title="Dados CFO da clínica"
      subtitle="Natureza jurídica, profissional responsável, CRO, EPAO e CNES usados nos documentos oficiais do prontuário"
      tone="accent"
      actions={
        <>
          <Button type="button" variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading}>
            {!loading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
            Atualizar
          </Button>
          {canManage ? (
            <Button
              type="button"
              size="sm"
              onClick={() => void handleSave()}
              loading={saving}
              disabled={!dirty || saving}
            >
              {!saving ? <Save className="size-3.5" aria-hidden="true" /> : null}
              Salvar dados CFO
            </Button>
          ) : null}
        </>
      }
    >
      {error ? (
        <Callout tone="danger" title="Falha ao carregar os dados CFO da clínica">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span>{error}</span>
            <Button type="button" variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
              Tentar novamente
            </Button>
          </div>
        </Callout>
      ) : original === null && loading ? (
        <LoadingBlock label="Carregando dados CFO da clínica..." />
      ) : (
        <>
          <Callout tone="primary" icon={<ShieldCheck className="size-4" aria-hidden="true" />} title="Exigência do Manual CFO">
            Identificação do estabelecimento e do profissional responsável técnico consta do cabeçalho/rodapé dos documentos
            emitidos. As alterações ficam registradas na trilha de auditoria.
          </Callout>

          {!canManage ? (
            <p className="mt-3 text-[12px] text-muted">
              Seu perfil possui acesso somente para visualização dos dados CFO da clínica (altera exige configurações da clínica).
            </p>
          ) : null}

          <div className="mt-4 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
            <Field label="Natureza jurídica" htmlFor="cfo-entity-type">
              <Select
                id="cfo-entity-type"
                value={form.entity_type || "PJ"}
                onChange={(e) => set("entity_type", e.target.value)}
                disabled={!editable}
              >
                <option value="PJ">Pessoa jurídica (PJ)</option>
                <option value="PF">Pessoa física (PF)</option>
              </Select>
            </Field>
            <Field label="Nome do profissional" htmlFor="cfo-prof-name" className="sm:col-span-2">
              <Input
                id="cfo-prof-name"
                value={form.professional_name}
                onChange={(e) => set("professional_name", e.target.value)}
                placeholder="Nome completo do cirurgião-dentista responsável"
                maxLength={160}
                disabled={!editable}
              />
            </Field>
            <div className="grid grid-cols-[1fr_5.5rem] gap-2">
              <Field label="CRO do profissional" htmlFor="cfo-prof-cro">
                <Input
                  id="cfo-prof-cro"
                  value={form.professional_cro_numero}
                  onChange={(e) => set("professional_cro_numero", e.target.value)}
                  placeholder="Nº"
                  maxLength={30}
                  disabled={!editable}
                />
              </Field>
              <Field label="UF" htmlFor="cfo-prof-uf">
                <Select
                  id="cfo-prof-uf"
                  value={form.professional_cro_uf}
                  onChange={(e) => set("professional_cro_uf", e.target.value)}
                  disabled={!editable}
                >
                  <option value="">—</option>
                  {BRAZILIAN_UFS.map((uf) => (
                    <option key={uf} value={uf}>
                      {uf}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
            <Field label="Registro EPAO no CRO" htmlFor="cfo-epao" hint="Empresa prestadora de assistência odontológica.">
              <Input
                id="cfo-epao"
                value={form.epao_cro_registration}
                onChange={(e) => set("epao_cro_registration", e.target.value)}
                maxLength={60}
                disabled={!editable}
              />
            </Field>
            <Field label="CNES" htmlFor="cfo-cnes" hint="Cadastro Nacional de Estabelecimentos de Saúde.">
              <Input
                id="cfo-cnes"
                value={form.cnes}
                onChange={(e) => set("cnes", e.target.value)}
                maxLength={30}
                disabled={!editable}
              />
            </Field>
            <Field label="Responsável técnico" htmlFor="cfo-rt-name" className="sm:col-span-2">
              <Input
                id="cfo-rt-name"
                value={form.rt_name}
                onChange={(e) => set("rt_name", e.target.value)}
                placeholder="Nome completo do responsável técnico"
                maxLength={160}
                disabled={!editable}
              />
            </Field>
            <div className="grid grid-cols-[1fr_5.5rem] gap-2">
              <Field label="CRO do RT" htmlFor="cfo-rt-cro">
                <Input
                  id="cfo-rt-cro"
                  value={form.rt_cro_numero}
                  onChange={(e) => set("rt_cro_numero", e.target.value)}
                  placeholder="Nº"
                  maxLength={30}
                  disabled={!editable}
                />
              </Field>
              <Field label="UF" htmlFor="cfo-rt-uf">
                <Select
                  id="cfo-rt-uf"
                  value={form.rt_cro_uf}
                  onChange={(e) => set("rt_cro_uf", e.target.value)}
                  disabled={!editable}
                >
                  <option value="">—</option>
                  {BRAZILIAN_UFS.map((uf) => (
                    <option key={uf} value={uf}>
                      {uf}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
          </div>

          {saveError ? (
            <Callout tone="danger" className="mt-3" title="Não foi possível salvar os dados CFO">
              {saveError}
            </Callout>
          ) : null}

          <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3 text-[11.5px] text-muted">
            <span>Os dados CFO complementam a identificação institucional e alimentam os anexos e a cópia integral do prontuário.</span>
            <Badge tone={dirty ? "warning" : "neutral"}>{dirty ? "Alterações não salvas" : "Sem alterações pendentes"}</Badge>
          </div>
        </>
      )}
    </SectionCard>
  );
}
