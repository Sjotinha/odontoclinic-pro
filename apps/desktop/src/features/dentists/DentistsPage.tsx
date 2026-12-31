import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { Mail, Pencil, Phone, Plus, RefreshCw, Save, Stethoscope } from "lucide-react";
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
  Select,
  Switch,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import {
  BRAZILIAN_UFS,
  commissionBasisLabel,
  digitsOnly,
  formatBpsPercent,
  formatBpsToInput,
  formatPhone,
  maskPhoneInput,
  parsePercentToBps,
} from "../../lib/format";
import { contrastRatio, normalizeHex } from "../../lib/appearance";
import type { Dentist, DentistInput, PageIntent } from "../../lib/types";

interface DentistForm {
  id: string | null;
  nome: string;
  cro_numero: string;
  cro_uf: string;
  especialidade: string;
  telefone: string;
  email: string;
  agenda_color: string;
  commission: string;
  commission_basis: string;
  deduct_lab_fee: boolean;
  deduct_card_fee: boolean;
  active: boolean;
}

const EMPTY_FORM: DentistForm = {
  id: null,
  nome: "",
  cro_numero: "",
  cro_uf: "",
  especialidade: "",
  telefone: "",
  email: "",
  agenda_color: "#2563EB",
  commission: "30",
  commission_basis: "CASH",
  deduct_lab_fee: false,
  deduct_card_fee: false,
  active: true,
};

function formFromDentist(d: Dentist): DentistForm {
  return {
    id: d.id,
    nome: d.nome,
    cro_numero: d.cro_numero,
    cro_uf: d.cro_uf,
    especialidade: d.especialidade,
    telefone: d.telefone ? maskPhoneInput(d.telefone) : "",
    email: d.email,
    agenda_color: d.agenda_color,
    commission: formatBpsToInput(d.default_commission_bps),
    commission_basis: d.commission_basis,
    deduct_lab_fee: d.deduct_lab_fee,
    deduct_card_fee: d.deduct_card_fee,
    active: d.active,
  };
}

const MIN_AGENDA_COLOR_CONTRAST = 3.0;

export function DentistsPage({ intent }: { intent: PageIntent | null }) {
  const toast = useToast();
  const [items, setItems] = useState<Dentist[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [showInactive, setShowInactive] = useState(true);

  const [modalOpen, setModalOpen] = useState(false);
  const [form, setForm] = useState<DentistForm>(EMPTY_FORM);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      setItems(await api.dentistsList());
    } catch (err) {
      setLoadError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const openNew = useCallback(() => {
    setForm(EMPTY_FORM);
    setFormError(null);
    setModalOpen(true);
  }, []);

  const openEdit = useCallback((d: Dentist) => {
    setForm(formFromDentist(d));
    setFormError(null);
    setModalOpen(true);
  }, []);

  useEffect(() => {
    if (intent?.action === "new") openNew();
  }, [intent?.nonce, intent?.action, openNew]);

  const visible = useMemo(() => {
    const list = items ?? [];
    return showInactive ? list : list.filter((d) => d.active);
  }, [items, showInactive]);

  const activeCount = (items ?? []).filter((d) => d.active).length;

  const colorNorm = normalizeHex(form.agenda_color);
  const colorRatio = colorNorm ? contrastRatio(colorNorm, "#FFFFFF") : null;
  const colorOk = colorRatio !== null && colorRatio + 1e-9 >= MIN_AGENDA_COLOR_CONTRAST;
  const bps = parsePercentToBps(form.commission);
  const commissionValid = bps !== null && bps >= 0 && bps <= 10000;

  function patch(update: Partial<DentistForm>) {
    setFormError(null);
    setForm((prev) => ({ ...prev, ...update }));
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (saving) return;
    setFormError(null);
    if (form.nome.trim().length < 2) {
      setFormError("Informe o nome do dentista.");
      return;
    }
    if (!colorOk) {
      setFormError("A cor na agenda precisa ter contraste mínimo de 3:1 sobre branco. Escolha um tom mais escuro.");
      return;
    }
    if (!commissionValid) {
      setFormError("Comissão padrão inválida: informe um percentual entre 0% e 100% (ex.: 30 ou 33,5).");
      return;
    }
    const input: DentistInput = {
      id: form.id,
      nome: form.nome.trim(),
      cro_numero: form.cro_numero.trim(),
      cro_uf: form.cro_uf.trim(),
      especialidade: form.especialidade.trim(),
      telefone: digitsOnly(form.telefone),
      email: form.email.trim(),
      agenda_color: colorNorm ?? form.agenda_color,
      default_commission_bps: bps ?? 0,
      commission_basis: form.commission_basis,
      deduct_lab_fee: form.deduct_lab_fee,
      deduct_card_fee: form.deduct_card_fee,
      active: form.active,
    };
    setSaving(true);
    try {
      const saved = await api.dentistSave(input);
      setItems((prev) => {
        const list = prev ?? [];
        return list.some((d) => d.id === saved.id) ? list.map((d) => (d.id === saved.id ? saved : d)) : [...list, saved];
      });
      toast.success(form.id ? "Dentista atualizado." : "Dentista cadastrado.");
      setModalOpen(false);
      if (!form.active) void load();
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<Stethoscope className="size-[18px]" aria-hidden="true" />}
        title="Corpo clínico"
        subtitle="Profissionais habilitados, cor de identificação na agenda e parâmetros de comissão"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => void load()} loading={loading && items !== null}>
              {!(loading && items !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            <Button size="sm" onClick={openNew}>
              <Plus className="size-3.5" aria-hidden="true" />
              Novo dentista
            </Button>
          </>
        }
      >
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
            <Badge tone="primary">{activeCount} ativo(s)</Badge>
            <Badge tone="neutral">{(items ?? []).length} cadastrado(s)</Badge>
            <span>· Perfis com acesso ao sistema são vinculados na página Usuários.</span>
          </div>
          <Checkbox checked={showInactive} onChange={setShowInactive} label="Exibir inativos" />
        </div>

        <Callout tone="neutral" className="mb-4">
          Percentuais de comissão e regras de desconto são parâmetros administrativos que serão aplicados aos repasses. Confirme os valores
          com o responsável financeiro da clínica.
        </Callout>

        {loadError ? (
          <Callout tone="danger" title="Falha ao carregar dentistas">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{loadError}</span>
              <Button variant="secondary" size="sm" onClick={() => void load()}>
                Tentar novamente
              </Button>
            </div>
          </Callout>
        ) : items === null && loading ? (
          <LoadingBlock label="Carregando dentistas..." />
        ) : visible.length === 0 ? (
          <EmptyState
            icon={<Stethoscope className="size-5" aria-hidden="true" />}
            title={items && items.length > 0 ? "Nenhum dentista ativo" : "Nenhum dentista cadastrado"}
            description={
              items && items.length > 0
                ? "Marque “Exibir inativos” para ver todos os profissionais ou cadastre um novo."
                : "Cadastre o primeiro profissional para poder vincular usuários com perfil Dentista e identificar atendimentos na agenda."
            }
            action={
              <Button size="sm" onClick={openNew}>
                <Plus className="size-3.5" aria-hidden="true" />
                Novo dentista
              </Button>
            }
          />
        ) : (
          <ul className="grid gap-3 lg:grid-cols-2">
            {visible.map((d) => (
              <li key={d.id} className="flex flex-col gap-3 rounded-[var(--r-sm)] border border-border bg-surface p-4">
                <div className="flex items-start gap-3">
                  <span
                    className="mt-0.5 flex size-10 shrink-0 items-center justify-center rounded-xl text-[13px] font-bold text-white"
                    style={{ backgroundColor: d.agenda_color }}
                    title={`Cor na agenda: ${d.agenda_color}`}
                  >
                    {d.nome
                      .split(/\s+/)
                      .filter(Boolean)
                      .slice(0, 2)
                      .map((p) => p[0]?.toUpperCase())
                      .join("")}
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="truncate text-[14px] font-semibold text-ink">{d.nome}</span>
                      {d.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="neutral">Inativo</Badge>}
                    </div>
                    <div className="mt-0.5 truncate text-[12px] text-muted">
                      {d.especialidade || "Clínica geral"}
                      {d.cro_numero ? ` · CRO ${d.cro_numero}${d.cro_uf ? `/${d.cro_uf}` : ""}` : d.cro_uf ? ` · CRO ${d.cro_uf}` : ""}
                    </div>
                  </div>
                  <Button variant="secondary" size="sm" onClick={() => openEdit(d)}>
                    <Pencil className="size-3.5" aria-hidden="true" />
                    Editar
                  </Button>
                </div>

                <div className="grid gap-2 text-[12px] text-ink-soft sm:grid-cols-2">
                  <span className="inline-flex min-w-0 items-center gap-1.5">
                    <Phone className="size-3.5 shrink-0 text-muted" aria-hidden="true" />
                    <span className="truncate">{d.telefone ? formatPhone(d.telefone) : "Telefone não informado"}</span>
                  </span>
                  <span className="inline-flex min-w-0 items-center gap-1.5">
                    <Mail className="size-3.5 shrink-0 text-muted" aria-hidden="true" />
                    <span className="truncate">{d.email || "E-mail não informado"}</span>
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-2 border-t border-border pt-3 text-[11.5px] text-muted">
                  <Badge tone="primary">Comissão {formatBpsPercent(d.default_commission_bps)}</Badge>
                  <Badge tone="neutral">{commissionBasisLabel(d.commission_basis)}</Badge>
                  {d.deduct_lab_fee ? <Badge tone="warning">Desconta laboratório</Badge> : null}
                  {d.deduct_card_fee ? <Badge tone="warning">Desconta taxa de cartão</Badge> : null}
                  <span className="ml-auto inline-flex items-center gap-1.5">
                    <span className="size-2.5 rounded-full ring-1 ring-black/10" style={{ backgroundColor: d.agenda_color }} aria-hidden="true" />
                    <span className="font-mono">{d.agenda_color}</span>
                  </span>
                </div>
              </li>
            ))}
          </ul>
        )}
      </SectionCard>

      <Modal
        open={modalOpen}
        onClose={() => {
          if (!saving) setModalOpen(false);
        }}
        title={form.id ? "Editar dentista" : "Novo dentista"}
        description="Dados profissionais, cor de identificação na agenda e parâmetros de comissão."
        size="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setModalOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button type="submit" form="dentist-form" loading={saving}>
              {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
              {form.id ? "Salvar alterações" : "Cadastrar dentista"}
            </Button>
          </>
        }
      >
        <form id="dentist-form" onSubmit={handleSubmit} noValidate className="space-y-4">
          {formError ? <Callout tone="danger">{formError}</Callout> : null}

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Nome completo *" htmlFor="dentName" className="sm:col-span-2">
              <Input id="dentName" value={form.nome} onChange={(e) => patch({ nome: e.target.value })} maxLength={120} placeholder="Ex.: Dra. Ana Beatriz Souza" autoFocus />
            </Field>
            <Field label="Número do CRO" htmlFor="dentCro">
              <Input id="dentCro" value={form.cro_numero} onChange={(e) => patch({ cro_numero: e.target.value })} maxLength={20} placeholder="Ex.: 12345" />
            </Field>
            <Field label="UF do CRO" htmlFor="dentCroUf">
              <Select id="dentCroUf" value={form.cro_uf} onChange={(e) => patch({ cro_uf: e.target.value })}>
                <option value="">—</option>
                {BRAZILIAN_UFS.map((uf) => (
                  <option key={uf} value={uf}>
                    {uf}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Especialidade" htmlFor="dentSpec" className="sm:col-span-2">
              <Input id="dentSpec" value={form.especialidade} onChange={(e) => patch({ especialidade: e.target.value })} maxLength={120} placeholder="Ex.: Ortodontia, Implantodontia, Clínica geral" />
            </Field>
            <Field label="Telefone" htmlFor="dentPhone">
              <Input id="dentPhone" value={form.telefone} onChange={(e) => patch({ telefone: maskPhoneInput(e.target.value) })} inputMode="tel" placeholder="(11) 90000-0000" />
            </Field>
            <Field label="E-mail" htmlFor="dentEmail">
              <Input id="dentEmail" type="email" value={form.email} onChange={(e) => patch({ email: e.target.value })} maxLength={160} placeholder="profissional@clinica.com.br" />
            </Field>
          </div>

          <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-4">
            <div className="text-[13px] font-semibold text-ink">Comissão e descontos</div>
            <p className="mt-0.5 text-[12px] text-muted">
              Comissão padrão do profissional em pontos-base (ex.: 30% = 3000). Pode ser sobreposta por procedimento nas tabelas de preço.
            </p>
            <div className="mt-3 grid gap-4 sm:grid-cols-3">
              <Field label="Comissão padrão (%)" htmlFor="dentCommission" error={form.commission.trim() !== "" && !commissionValid ? "Percentual inválido (0 a 100)." : undefined}>
                <Input
                  id="dentCommission"
                  value={form.commission}
                  onChange={(e) => patch({ commission: e.target.value })}
                  inputMode="decimal"
                  invalid={form.commission.trim() !== "" && !commissionValid}
                  placeholder="30"
                />
              </Field>
              <Field label="Regime de comissão" htmlFor="dentBasis">
                <Select id="dentBasis" value={form.commission_basis} onChange={(e) => patch({ commission_basis: e.target.value })}>
                  <option value="CASH">Regime de caixa (pago)</option>
                  <option value="COMPETENCE">Por competência (faturado)</option>
                </Select>
              </Field>
              <Field label="Cor na agenda *" htmlFor="dentColor" error={!colorOk ? "Contraste mínimo 3:1 sobre branco." : undefined}>
                <div className="flex items-center gap-2.5">
                  <input
                    type="color"
                    aria-label="Seletor de cor na agenda"
                    value={colorNorm ?? "#2563EB"}
                    onChange={(e) => patch({ agenda_color: e.target.value.toUpperCase() })}
                    className="h-[var(--field-h)] w-12 shrink-0 cursor-pointer rounded-[var(--radius-control)] border border-border bg-surface p-1"
                  />
                  <Input
                    id="dentColor"
                    value={form.agenda_color}
                    maxLength={7}
                    spellCheck={false}
                    invalid={!colorOk}
                    className="font-mono uppercase"
                    onChange={(e) => patch({ agenda_color: e.target.value.toUpperCase() })}
                    onBlur={(e) => {
                      const norm = normalizeHex(e.target.value);
                      if (norm) patch({ agenda_color: norm });
                    }}
                  />
                </div>
              </Field>
            </div>
            <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px] text-muted">
              <span className="inline-flex items-center gap-1.5">
                <span className="size-2.5 rounded-full ring-1 ring-black/10" style={{ backgroundColor: colorNorm ?? "#2563EB" }} aria-hidden="true" />
                Prévia da cor
              </span>
              {colorRatio !== null ? (
                <span className={colorOk ? "text-success" : "text-danger"}>Contraste sobre branco: {colorRatio.toFixed(2)}:1 (mínimo 3,00:1)</span>
              ) : (
                <span className="text-danger">Informe uma cor no formato #RRGGBB.</span>
              )}
            </div>
            <div className="mt-3 grid gap-2.5 sm:grid-cols-2">
              <Checkbox
                checked={form.deduct_lab_fee}
                onChange={(v) => patch({ deduct_lab_fee: v })}
                label={
                  <span>
                    <span className="font-medium text-ink">Descontar custo de laboratório</span>
                    <span className="block text-[12px] text-muted">Abate o custo de laboratório informado no procedimento antes de calcular a comissão.</span>
                  </span>
                }
              />
              <Checkbox
                checked={form.deduct_card_fee}
                onChange={(v) => patch({ deduct_card_fee: v })}
                label={
                  <span>
                    <span className="font-medium text-ink">Descontar taxa de cartão</span>
                    <span className="block text-[12px] text-muted">Considera a taxa da operadora de cartão na base de cálculo da comissão.</span>
                  </span>
                }
              />
            </div>
          </div>

          <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-3">
            <Switch
              checked={form.active}
              onChange={(v) => patch({ active: v })}
              label="Dentista ativo"
              description="Profissionais inativos permanecem no histórico, mas não podem ser vinculados a novos usuários nem selecionados na agenda."
            />
          </div>
        </form>
      </Modal>
    </div>
  );
}
