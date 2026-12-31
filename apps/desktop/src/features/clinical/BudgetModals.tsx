import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, CheckCircle2, Save } from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  Field,
  Input,
  Modal,
  SegmentedControl,
  Select,
  Textarea,
} from "../../components/ui";
import { api, errorMessage } from "../../lib/ipc";
import {
  BUDGET_DECISION_OPTIONS,
  defaultLayerForCondition,
  formatDiscountSummary,
  LOWER_DECIDUOUS,
  LOWER_PERMANENT,
  ODONTOGRAM_CONDITIONS,
  parseDiscountInput,
  type DiscountType,
  UPPER_DECIDUOUS,
  UPPER_PERMANENT,
} from "../../lib/clinical";
import {
  formatBpsPercent,
  formatBpsToInput,
  formatBRL,
  formatCentsForInput,
  formatDateBR,
  parseBRLToCents,
} from "../../lib/format";
import type {
  Budget,
  BudgetItem,
  BudgetPlan,
  Dentist,
  Patient,
  PriceTableDetail,
  Procedure,
} from "../../lib/types";
import { ToothMini } from "./ToothMini";

// ---------------------------------------------------------------------------
// Helpers de formulário (apenas conversão de texto → inteiro; cálculo é do backend)
// ---------------------------------------------------------------------------

const DISCOUNT_TYPE_OPTIONS: { id: DiscountType; label: string }[] = [
  { id: "NONE", label: "Sem desconto" },
  { id: "FIXED", label: "Valor fixo (R$)" },
  { id: "PERCENT", label: "Percentual (%)" },
];

// ---------------------------------------------------------------------------
// Cabeçalho do orçamento (novo / editar)
// ---------------------------------------------------------------------------

export function BudgetFormModal({
  open,
  budget,
  patient,
  dentists,
  defaultDentistId,
  onClose,
  onSaved,
}: {
  open: boolean;
  budget: Budget | null;
  patient: Patient;
  dentists: Dentist[];
  defaultDentistId: string;
  onClose: () => void;
  onSaved: (updated: Budget) => void;
}) {
  const [title, setTitle] = useState("");
  const [dentistId, setDentistId] = useState("");
  const [validUntil, setValidUntil] = useState("");
  const [discountType, setDiscountType] = useState<DiscountType>("NONE");
  const [discountValue, setDiscountValue] = useState("");
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    if (budget) {
      setTitle(budget.title);
      setDentistId(budget.dentist_id);
      setValidUntil(budget.valid_until ?? "");
      setNotes(budget.notes ?? "");
      const type = (budget.global_discount_type as DiscountType | null) ?? "NONE";
      setDiscountType(type);
      setDiscountValue(
        type === "PERCENT"
          ? formatBpsToInput(budget.global_discount_value)
          : type === "FIXED"
            ? formatCentsForInput(budget.global_discount_value)
            : "",
      );
    } else {
      setTitle("");
      setDentistId(defaultDentistId);
      setValidUntil("");
      setNotes("");
      setDiscountType("NONE");
      setDiscountValue("");
    }
  }, [open, budget, defaultDentistId]);

  const handleSave = async () => {
    if (!title.trim()) {
      setError("Informe o título do orçamento.");
      return;
    }
    if (!dentistId) {
      setError("Selecione o dentista responsável.");
      return;
    }
    const discount = parseDiscountInput(discountType, discountValue);
    if (!discount.ok) {
      setError(discount.error);
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const updated = await api.budgetSave({
        id: budget?.id ?? null,
        patient_id: patient.id,
        dentist_id: dentistId,
        title,
        notes,
        valid_until: validUntil,
        global_discount_type: discount.type,
        global_discount_value: discount.value,
      });
      onSaved(updated);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!saving) onClose();
      }}
      title={budget ? `Editar orçamento ${budget.code}` : "Novo orçamento"}
      description={
        budget
          ? "Alterações de cabeçalho são permitidas somente em rascunho."
          : `Orçamento para ${patient.nome_completo}. Os preços vêm da tabela do paciente (${patient.price_table_name ?? "tabela padrão"}).`
      }
      size="lg"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button onClick={() => void handleSave()} loading={saving}>
            {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
            {budget ? "Salvar alterações" : "Criar orçamento"}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <Field label="Título" htmlFor="budget-title">
          <Input
            id="budget-title"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Ex.: Reabilitação oral superior"
            maxLength={120}
            disabled={saving}
          />
        </Field>
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Dentista responsável" htmlFor="budget-dentist">
            <Select id="budget-dentist" value={dentistId} onChange={(e) => setDentistId(e.target.value)} disabled={saving}>
              <option value="">Selecione...</option>
              {dentists.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.nome}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Validade da proposta (opcional)" htmlFor="budget-valid">
            <Input
              id="budget-valid"
              type="date"
              value={validUntil}
              onChange={(e) => setValidUntil(e.target.value)}
              disabled={saving}
            />
          </Field>
        </div>
        <div className="rounded-xl border border-border bg-surface-2/40 p-3.5">
          <div className="text-[12.5px] font-semibold text-ink">Desconto global do orçamento</div>
          <p className="mt-0.5 text-[11.5px] text-muted">
            Aplicado pelo backend sobre o total de cada plano, após o desconto do próprio plano.
          </p>
          <div className="mt-3 grid gap-3 sm:grid-cols-2">
            <Field label="Tipo de desconto" htmlFor="budget-discount-type">
              <Select
                id="budget-discount-type"
                value={discountType}
                onChange={(e) => {
                  setDiscountType(e.target.value as DiscountType);
                  setDiscountValue("");
                }}
                disabled={saving}
              >
                {DISCOUNT_TYPE_OPTIONS.map((o) => (
                  <option key={o.id} value={o.id}>
                    {o.label}
                  </option>
                ))}
              </Select>
            </Field>
            {discountType !== "NONE" ? (
              <Field
                label={discountType === "FIXED" ? "Valor do desconto (R$)" : "Percentual do desconto (%)"}
                htmlFor="budget-discount-value"
              >
                <Input
                  id="budget-discount-value"
                  value={discountValue}
                  onChange={(e) => setDiscountValue(e.target.value)}
                  placeholder={discountType === "FIXED" ? "0,00" : "10"}
                  inputMode="decimal"
                  disabled={saving}
                />
              </Field>
            ) : null}
          </div>
        </div>
        <Field label="Observações (opcional)" htmlFor="budget-notes">
          <Textarea
            id="budget-notes"
            rows={3}
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            maxLength={1000}
            disabled={saving}
          />
        </Field>
        {error ? (
          <Callout tone="danger" title="Não foi possível salvar">
            {error}
          </Callout>
        ) : null}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Plano alternativo (novo / editar)
// ---------------------------------------------------------------------------

export function PlanFormModal({
  open,
  budgetId,
  plan,
  onClose,
  onSaved,
}: {
  open: boolean;
  budgetId: string;
  plan: BudgetPlan | null;
  onClose: () => void;
  onSaved: (updated: Budget) => void;
}) {
  const [name, setName] = useState("");
  const [discountType, setDiscountType] = useState<DiscountType>("NONE");
  const [discountValue, setDiscountValue] = useState("");
  const [installments, setInstallments] = useState("1");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    if (plan) {
      setName(plan.name);
      const type = (plan.discount_type as DiscountType | null) ?? "NONE";
      setDiscountType(type);
      setDiscountValue(
        type === "PERCENT"
          ? formatBpsToInput(plan.discount_value)
          : type === "FIXED"
            ? formatCentsForInput(plan.discount_value)
            : "",
      );
      setInstallments(String(plan.installment_count));
    } else {
      setName("");
      setDiscountType("NONE");
      setDiscountValue("");
      setInstallments("1");
    }
  }, [open, plan]);

  const handleSave = async () => {
    if (!name.trim()) {
      setError("Informe o nome do plano.");
      return;
    }
    const n = Number.parseInt(installments, 10);
    if (!Number.isFinite(n) || n < 1 || n > 60) {
      setError("Número de parcelas deve estar entre 1 e 60.");
      return;
    }
    const discount = parseDiscountInput(discountType, discountValue);
    if (!discount.ok) {
      setError(discount.error);
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const updated = await api.budgetPlanSave({
        id: plan?.id ?? null,
        budget_id: budgetId,
        name,
        discount_type: discount.type,
        discount_value: discount.value,
        installment_count: n,
      });
      onSaved(updated);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!saving) onClose();
      }}
      title={plan ? `Editar plano '${plan.name}'` : "Adicionar plano ao orçamento"}
      description="Um orçamento pode ter planos alternativos (ex.: à vista, parcelado ou com outro procedimento)."
      size="md"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button onClick={() => void handleSave()} loading={saving}>
            {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
            {plan ? "Salvar plano" : "Adicionar plano"}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <Field label="Nome do plano" htmlFor="plan-name">
          <Input
            id="plan-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Ex.: Plano A — resina; Plano B — à vista"
            maxLength={80}
            disabled={saving}
          />
        </Field>
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Tipo de desconto do plano" htmlFor="plan-discount-type">
            <Select
              id="plan-discount-type"
              value={discountType}
              onChange={(e) => {
                setDiscountType(e.target.value as DiscountType);
                setDiscountValue("");
              }}
              disabled={saving}
            >
              {DISCOUNT_TYPE_OPTIONS.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          {discountType !== "NONE" ? (
            <Field
              label={discountType === "FIXED" ? "Desconto do plano (R$)" : "Desconto do plano (%)"}
              htmlFor="plan-discount-value"
            >
              <Input
                id="plan-discount-value"
                value={discountValue}
                onChange={(e) => setDiscountValue(e.target.value)}
                placeholder={discountType === "FIXED" ? "0,00" : "10"}
                inputMode="decimal"
                disabled={saving}
              />
            </Field>
          ) : null}
        </div>
        <Field label="Número de parcelas" htmlFor="plan-installments" hint="De 1 (à vista) até 60 parcelas. O backend calcula os valores.">
          <Input
            id="plan-installments"
            type="number"
            min={1}
            max={60}
            step={1}
            value={installments}
            onChange={(e) => setInstallments(e.target.value)}
            disabled={saving}
          />
        </Field>
        {error ? (
          <Callout tone="danger" title="Não foi possível salvar">
            {error}
          </Callout>
        ) : null}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Item do plano (novo / editar)
// ---------------------------------------------------------------------------

const TOOTH_GROUPS: { label: string; teeth: string[] }[] = [
  { label: "Permanentes — arco superior", teeth: UPPER_PERMANENT },
  { label: "Permanentes — arco inferior", teeth: LOWER_PERMANENT },
  { label: "Decíduos — arco superior", teeth: UPPER_DECIDUOUS },
  { label: "Decíduos — arco inferior", teeth: LOWER_DECIDUOUS },
];

const ITEM_SURFACES: { code: string; label: string }[] = [
  { code: "V", label: "Vestibular" },
  { code: "P", label: "Palatina" },
  { code: "L", label: "Lingual" },
  { code: "M", label: "Mesial" },
  { code: "D", label: "Distal" },
  { code: "O", label: "Oclusal" },
  { code: "I", label: "Incisal" },
];

export function ItemFormModal({
  open,
  budget,
  plan,
  item,
  procedures,
  dentists,
  priceTable,
  onClose,
  onSaved,
}: {
  open: boolean;
  budget: Budget;
  plan: BudgetPlan | null;
  item: BudgetItem | null;
  procedures: Procedure[];
  dentists: Dentist[];
  priceTable: PriceTableDetail | null;
  onClose: () => void;
  onSaved: (updated: Budget) => void;
}) {
  const [procedureId, setProcedureId] = useState("");
  const [dentistId, setDentistId] = useState("");
  const [toothCode, setToothCode] = useState("");
  const [surfaces, setSurfaces] = useState<string[]>([]);
  const [unitPrice, setUnitPrice] = useState("");
  const [discount, setDiscount] = useState("0,00");
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    if (item) {
      setProcedureId(item.procedure_id ?? "");
      setDentistId(item.dentist_id);
      setToothCode(item.tooth_code ?? "");
      setSurfaces(item.surfaces);
      setUnitPrice(formatCentsForInput(item.unit_price_cents));
      setDiscount(formatCentsForInput(item.discount_cents));
      setNotes(item.notes ?? "");
    } else {
      setProcedureId("");
      setDentistId(budget.dentist_id);
      setToothCode("");
      setSurfaces([]);
      setUnitPrice("");
      setDiscount("0,00");
      setNotes("");
    }
  }, [open, item, budget.dentist_id]);

  const activeProcedures = useMemo(() => {
    const base = procedures.filter((p) => p.active);
    if (item?.procedure_id && !base.some((p) => p.id === item.procedure_id)) {
      const proc = procedures.find((p) => p.id === item.procedure_id);
      if (proc) return [proc, ...base];
    }
    return base;
  }, [procedures, item?.procedure_id]);

  const tableEntry = useMemo(
    () => priceTable?.items.find((t) => t.procedure_id === procedureId && t.active) ?? null,
    [priceTable, procedureId],
  );

  const toggleSurface = (code: string) => {
    setSurfaces((prev) => (prev.includes(code) ? prev.filter((s) => s !== code) : [...prev, code]));
  };

  const handleSave = async () => {
    if (!plan) {
      setError("Selecione um plano do orçamento.");
      return;
    }
    if (!procedureId) {
      setError("Selecione o procedimento.");
      return;
    }
    if (surfaces.length > 0 && !toothCode) {
      setError("Selecione o dente ao qual as faces pertencem.");
      return;
    }
    let unitPriceCents: number | null = null;
    if (unitPrice.trim() !== "") {
      const parsed = parseBRLToCents(unitPrice);
      if (parsed === null || parsed < 0) {
        setError("Informe o valor unitário em reais (ex.: 250,00) ou deixe em branco para usar a tabela.");
        return;
      }
      unitPriceCents = parsed;
    }
    const discountCents = discount.trim() === "" ? 0 : parseBRLToCents(discount);
    if (discountCents === null || discountCents < 0) {
      setError("Informe o desconto do item em reais (ex.: 20,00).");
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const updated = await api.budgetItemSave({
        id: item?.id ?? null,
        plan_id: plan.id,
        procedure_id: procedureId,
        dentist_id: dentistId || null,
        unit_price_cents: unitPriceCents,
        discount_cents: discountCents,
        tooth_code: toothCode,
        surfaces: toothCode ? surfaces : [],
        notes,
      });
      onSaved(updated);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!saving) onClose();
      }}
      title={item ? "Editar item do orçamento" : plan ? `Adicionar item — ${plan.name}` : "Adicionar item"}
      description="Nome do procedimento, preço e custo laboratorial são congelados (snapshot) no orçamento."
      size="lg"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button onClick={() => void handleSave()} loading={saving}>
            {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
            {item ? "Salvar item" : "Adicionar item"}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Procedimento" htmlFor="item-procedure">
            <Select id="item-procedure" value={procedureId} onChange={(e) => setProcedureId(e.target.value)} disabled={saving}>
              <option value="">Selecione...</option>
              {activeProcedures.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                  {p.code ? ` (${p.code})` : ""}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Dentista executante" htmlFor="item-dentist">
            <Select id="item-dentist" value={dentistId} onChange={(e) => setDentistId(e.target.value)} disabled={saving}>
              {dentists
                .filter((d) => d.active || d.id === dentistId)
                .map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.nome}
                  </option>
                ))}
            </Select>
          </Field>
        </div>

        {procedureId ? (
          tableEntry && priceTable ? (
            <Callout tone="primary" className="py-2.5">
              <span className="font-medium text-ink">Tabela {priceTable.table.name}:</span>{" "}
              {formatBRL(tableEntry.price_cents)}
              {tableEntry.lab_cost_cents !== null ? ` · custo laboratorial ${formatBRL(tableEntry.lab_cost_cents)}` : ""}. Deixe o
              valor unitário em branco para usar este preço.
            </Callout>
          ) : (
            <Callout tone="warning" className="py-2.5">
              Este procedimento não tem preço ativo na tabela {priceTable?.table.name ?? "do orçamento"}; informe o valor unitário
              manualmente.
            </Callout>
          )
        ) : null}

        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Dente (opcional)" htmlFor="item-tooth">
            <Select
              id="item-tooth"
              value={toothCode}
              onChange={(e) => {
                setToothCode(e.target.value);
                if (!e.target.value) setSurfaces([]);
              }}
              disabled={saving}
            >
              <option value="">Sem dente específico</option>
              {TOOTH_GROUPS.map((g) => (
                <optgroup key={g.label} label={g.label}>
                  {g.teeth.map((t) => (
                    <option key={t} value={t}>
                      Dente {t}
                    </option>
                  ))}
                </optgroup>
              ))}
            </Select>
          </Field>
          <Field label="Valor unitário (R$) — opcional" htmlFor="item-unit-price" hint="Em branco = preço da tabela do orçamento">
            <Input
              id="item-unit-price"
              value={unitPrice}
              onChange={(e) => setUnitPrice(e.target.value)}
              placeholder={tableEntry ? formatCentsForInput(tableEntry.price_cents) : "0,00"}
              inputMode="decimal"
              disabled={saving}
            />
          </Field>
        </div>

        <div>
          <div className="mb-1.5 text-[13px] font-medium text-ink-soft">Faces do dente (opcional)</div>
          {!toothCode ? (
            <p className="text-[12px] text-muted">Selecione um dente para indicar faces específicas. Sem faces, o item vale para o dente inteiro.</p>
          ) : (
            <div className="flex flex-wrap gap-1.5">
              {ITEM_SURFACES.map((s) => {
                const active = surfaces.includes(s.code);
                return (
                  <button
                    key={s.code}
                    type="button"
                    aria-pressed={active}
                    onClick={() => toggleSurface(s.code)}
                    disabled={saving}
                    className={
                      active
                        ? "inline-flex h-8 items-center gap-1.5 rounded-full border border-primary bg-primary px-3 text-[12px] font-semibold text-white transition-colors"
                        : "inline-flex h-8 items-center gap-1.5 rounded-full border border-border bg-surface px-3 text-[12px] font-medium text-ink-soft transition-colors hover:border-border-strong hover:text-ink"
                    }
                  >
                    <span className="font-mono text-[11px] font-bold">{s.code}</span>
                    {s.label}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {toothCode ? (
          <div className="flex items-center gap-3 rounded-xl border border-border bg-surface-2/40 px-3 py-2">
            <ToothMini toothCode={toothCode} surfaces={surfaces} className="h-10" />
            <div className="text-[11.5px] text-muted">
              <span className="font-semibold text-ink-soft">Prévia do item:</span>{" "}
              {surfaces.length > 0
                ? `faces ${surfaces.join(", ")} do dente ${toothCode}`
                : `dente ${toothCode} inteiro`}
            </div>
          </div>
        ) : null}

        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Desconto do item (R$)" htmlFor="item-discount" hint="Não pode exceder o valor unitário">
            <Input
              id="item-discount"
              value={discount}
              onChange={(e) => setDiscount(e.target.value)}
              placeholder="0,00"
              inputMode="decimal"
              disabled={saving}
            />
          </Field>
          <Field label="Observações do item (opcional)" htmlFor="item-notes">
            <Input
              id="item-notes"
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              maxLength={500}
              disabled={saving}
            />
          </Field>
        </div>

        {error ? (
          <Callout tone="danger" title="Não foi possível salvar">
            {error}
          </Callout>
        ) : null}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Aprovação (parcial ou total) do orçamento enviado
// ---------------------------------------------------------------------------

type Decision = "APPROVED" | "DEFERRED" | "REJECTED";

function initialDecisions(plan: BudgetPlan | null): Record<string, Decision> {
  const out: Record<string, Decision> = {};
  // Nenhum item é pré-aprovado: o profissional registra explicitamente a decisão do paciente.
  for (const item of plan?.items ?? []) out[item.id] = "DEFERRED";
  return out;
}

export function ApproveBudgetModal({
  open,
  budget,
  onClose,
  onSaved,
}: {
  open: boolean;
  budget: Budget;
  onClose: () => void;
  onSaved: (updated: Budget) => void;
}) {
  const eligiblePlans = useMemo(() => budget.plans.filter((p) => p.items_count > 0), [budget.plans]);
  const [planId, setPlanId] = useState("");
  const [decisions, setDecisions] = useState<Record<string, Decision>>({});
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    setNotes("");
    const preferred = eligiblePlans.find((p) => p.is_selected) ?? eligiblePlans[0] ?? null;
    setPlanId(preferred?.id ?? "");
    setDecisions(initialDecisions(preferred));
  }, [open, eligiblePlans]);

  const selectedPlan = eligiblePlans.find((p) => p.id === planId) ?? null;

  const changePlan = (nextId: string) => {
    setPlanId(nextId);
    const next = eligiblePlans.find((p) => p.id === nextId) ?? null;
    setDecisions(initialDecisions(next));
    setError(null);
  };

  const approvedCount = selectedPlan ? selectedPlan.items.filter((i) => decisions[i.id] === "APPROVED").length : 0;
  const totalCount = selectedPlan?.items.length ?? 0;

  const handleApprove = async () => {
    if (!selectedPlan) {
      setError("Selecione um plano com itens.");
      return;
    }
    if (approvedCount === 0) {
      setError("Ao menos um item deve ser aprovado. Para recusar tudo, use a ação “Marcar recusado”.");
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const updated = await api.budgetApprove({
        id: budget.id,
        plan_id: selectedPlan.id,
        decisions: selectedPlan.items.map((i) => ({ item_id: i.id, decision: decisions[i.id] ?? "DEFERRED" })),
        notes,
      });
      onSaved(updated);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!saving) onClose();
      }}
      title={`Aprovar orçamento ${budget.code}`}
      description="Decida item por item do plano escolhido. A aprovação é registrada de forma transacional e o total é calculado pelo backend."
      size="lg"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button onClick={() => void handleApprove()} loading={saving} disabled={!selectedPlan || approvedCount === 0}>
            {!saving ? <CheckCircle2 className="size-4" aria-hidden="true" /> : null}
            Confirmar aprovação
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {eligiblePlans.length === 0 ? (
          <Callout tone="warning" title="Nenhum plano com itens">
            Adicione itens ao orçamento antes de aprová-lo.
          </Callout>
        ) : (
          <>
            {eligiblePlans.length > 1 ? (
              <Field label="Plano escolhido pelo paciente" htmlFor="approve-plan">
                <Select id="approve-plan" value={planId} onChange={(e) => changePlan(e.target.value)} disabled={saving}>
                  {eligiblePlans.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name} — {formatBRL(p.final_total_cents)} ({p.items_count} item(ns))
                    </option>
                  ))}
                </Select>
              </Field>
            ) : null}

            {selectedPlan ? (
              <div className="rounded-xl border border-border bg-surface-2/50 px-4 py-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-[13px] font-semibold text-ink">{selectedPlan.name}</span>
                  <span className="text-[15px] font-semibold text-ink tnum">{formatBRL(selectedPlan.final_total_cents)}</span>
                </div>
                <div className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-[11.5px] text-muted">
                  <span>Subtotal {formatBRL(selectedPlan.subtotal_cents)}</span>
                  <span>
                    Desconto do plano{" "}
                    {formatDiscountSummary(selectedPlan.discount_type, selectedPlan.discount_value, formatBpsPercent, formatBRL)}
                  </span>
                  <span>Desconto global {formatBRL(selectedPlan.budget_discount_cents)}</span>
                  {selectedPlan.installment_count > 1 ? (
                    <span>
                      {selectedPlan.last_installment_cents !== selectedPlan.installment_value_cents
                        ? `${selectedPlan.installment_count}x: 1ª de ${formatBRL(
                            selectedPlan.installment_value_cents,
                          )} + ${selectedPlan.installment_count - 1}x de ${formatBRL(selectedPlan.last_installment_cents)}`
                        : `${selectedPlan.installment_count}x de ${formatBRL(selectedPlan.installment_value_cents)}`}
                    </span>
                  ) : (
                    <span>À vista</span>
                  )}
                </div>
              </div>
            ) : null}

            <div className="space-y-2">
              {(selectedPlan?.items ?? []).map((item) => (
                <div key={item.id} className="rounded-xl border border-border bg-surface px-3.5 py-3">
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="flex min-w-0 items-start gap-2.5">
                      {item.tooth_code ? (
                        <ToothMini toothCode={item.tooth_code} surfaces={item.surfaces} className="mt-0.5 h-7" />
                      ) : null}
                      <div className="min-w-0">
                        <div className="text-[13px] font-semibold text-ink">{item.procedure_name}</div>
                        <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11.5px] text-muted">
                          {item.tooth_scope ? <span>{item.tooth_scope}</span> : <span>Sem dente específico</span>}
                          <span>· líquido {formatBRL(item.net_cents)}</span>
                        </div>
                      </div>
                    </div>
                    <Badge tone={decisions[item.id] === "APPROVED" ? "success" : decisions[item.id] === "REJECTED" ? "danger" : "warning"}>
                      {decisions[item.id] === "APPROVED" ? "Aprovado" : decisions[item.id] === "REJECTED" ? "Recusado" : "Adiado"}
                    </Badge>
                  </div>
                  <div className="mt-2">
                    <SegmentedControl
                      options={BUDGET_DECISION_OPTIONS}
                      value={decisions[item.id] ?? "DEFERRED"}
                      onChange={(v) => setDecisions((prev) => ({ ...prev, [item.id]: v }))}
                      ariaLabel={`Decisão para ${item.procedure_name}`}
                      size="sm"
                    />
                  </div>
                </div>
              ))}
            </div>

            <div className="text-[12px] text-muted">
              {approvedCount} de {totalCount} item(ns) aprovado(s). O valor final aprovado é calculado proporcionalmente pelo
              backend.
            </div>

            <Field label="Observações da aprovação (opcional)" htmlFor="approve-notes">
              <Textarea
                id="approve-notes"
                rows={2}
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                placeholder="Ex.: paciente aprovou apenas a restauração do dente 16"
                maxLength={1000}
                disabled={saving}
              />
            </Field>

            {error ? (
              <Callout tone="danger" title="Não foi possível aprovar">
                {error}
              </Callout>
            ) : null}
          </>
        )}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Aplicar item aprovado no odontograma
// ---------------------------------------------------------------------------

export function ApplyOdontogramModal({
  open,
  item,
  onClose,
  onApplied,
}: {
  open: boolean;
  item: BudgetItem | null;
  onClose: () => void;
  onApplied: () => void;
}) {
  const [condition, setCondition] = useState("RESTAURACAO");
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open || !item) return;
    setCondition(item.odontogram_condition ?? "RESTAURACAO");
    setNotes("");
    setError(null);
  }, [open, item]);

  const handleApply = async () => {
    if (!item) return;
    setError(null);
    setSaving(true);
    try {
      await api.odontogramApplyBudgetItem({ item_id: item.id, condition, notes });
      onApplied();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const hasTooth = Boolean(item?.tooth_code);
  const applyLayer = defaultLayerForCondition(condition);
  const applyWholeTooth = applyLayer === "PRESENCE" || applyLayer === "ROOT_ENDO" || applyLayer === "IMPLANT";
  const applyTargetLabel = applyWholeTooth
    ? applyLayer === "PRESENCE"
      ? "o dente inteiro"
      : "a(s) raiz(es) do dente"
    : item?.surfaces.length
      ? `as faces ${item.surfaces.join(", ")}`
      : "o dente inteiro";

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!saving) onClose();
      }}
      title="Aplicar item aprovado no odontograma"
      description={item ? `${item.procedure_name} · ${item.tooth_scope ?? "sem dente vinculado"}` : undefined}
      size="md"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={saving}>
            Fechar
          </Button>
          <Button onClick={() => void handleApply()} loading={saving} disabled={!hasTooth}>
            {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
            Registrar no odontograma
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {!hasTooth ? (
          <Callout tone="warning" title="Item sem dente vinculado">
            Este item do orçamento não indica um dente. Edite o item em rascunho ou registre o procedimento manualmente no
            odontograma.
          </Callout>
        ) : (
          <>
            <Callout tone="primary">
              Serão criados registros para {applyTargetLabel} do dente {item?.tooth_code}. Cada registro substitui a condição
              atual do mesmo alvo mantendo o histórico e gera um vínculo bidirecional com o orçamento.
              {!applyWholeTooth && item?.surfaces.length
                ? " Faces informadas no item são aplicadas individualmente (ex.: MOD = M, O e D)."
                : applyWholeTooth && item?.surfaces.length
                  ? " A condição escolhida é de dente inteiro/raiz, portanto as faces do item não são usadas."
                  : ""}
            </Callout>
            <Field label="Condição registrada no odontograma" htmlFor="apply-condition">
              <Select id="apply-condition" value={condition} onChange={(e) => setCondition(e.target.value)} disabled={saving}>
                {ODONTOGRAM_CONDITIONS.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.label}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Observações (opcional)" htmlFor="apply-notes">
              <Input
                id="apply-notes"
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                placeholder="Ex.: executado conforme orçamento aprovado"
                maxLength={500}
                disabled={saving}
              />
            </Field>
            {error ? (
              <Callout tone="danger" title="Não foi possível aplicar">
                {error}
              </Callout>
            ) : null}
          </>
        )}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Modal de transição de status
// ---------------------------------------------------------------------------

export interface StatusAction {
  budgetId: string;
  status: "ENVIADO" | "RASCUNHO" | "RECUSADO" | "EXPIRADO";
  title: string;
  description: string;
  confirmLabel: string;
  requireNotes?: boolean;
  danger?: boolean;
}

export function BudgetStatusModal({
  action,
  onClose,
  onSaved,
}: {
  action: StatusAction | null;
  onClose: () => void;
  onSaved: (updated: Budget) => void;
}) {
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!action) return;
    setNotes("");
    setError(null);
  }, [action]);

  const handleConfirm = async () => {
    if (!action) return;
    if (action.requireNotes && !notes.trim()) {
      setError("Informe o motivo nas observações.");
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const updated = await api.budgetStatusSet({ id: action.budgetId, status: action.status, notes });
      onSaved(updated);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      open={action !== null}
      onClose={() => {
        if (!saving) onClose();
      }}
      title={action?.title ?? ""}
      description={action?.description}
      size="sm"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={saving}>
            Cancelar
          </Button>
          <Button variant={action?.danger ? "danger" : "primary"} onClick={() => void handleConfirm()} loading={saving}>
            {action?.confirmLabel ?? "Confirmar"}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <Field
          label={action?.requireNotes ? "Motivo / observações" : "Observações (opcional)"}
          htmlFor="status-notes"
        >
          <Textarea
            id="status-notes"
            rows={3}
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            maxLength={1000}
            disabled={saving}
          />
        </Field>
        {error ? (
          <Callout tone="danger" title="Não foi possível alterar o status">
            {error}
          </Callout>
        ) : null}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Confirmação de exclusão (plano / item)
// ---------------------------------------------------------------------------

export function ConfirmModal({
  open,
  title,
  description,
  confirmLabel = "Remover",
  loading = false,
  onClose,
  onConfirm,
}: {
  open: boolean;
  title: string;
  description: string;
  confirmLabel?: string;
  loading?: boolean;
  onClose: () => void;
  onConfirm: () => void;
}) {
  return (
    <Modal
      open={open}
      onClose={() => {
        if (!loading) onClose();
      }}
      title={title}
      size="sm"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={loading}>
            Cancelar
          </Button>
          <Button variant="danger" onClick={onConfirm} loading={loading}>
            {!loading ? <AlertTriangle className="size-4" aria-hidden="true" /> : null}
            {confirmLabel}
          </Button>
        </>
      }
    >
      <p className="text-sm leading-relaxed text-ink-soft">{description}</p>
    </Modal>
  );
}

/** Exibe data AAAA-MM-DD por extenso curto (DD/MM/AAAA). */
export function validUntilLabel(validUntil: string | null): string {
  return validUntil ? formatDateBR(validUntil) : "Sem validade";
}
