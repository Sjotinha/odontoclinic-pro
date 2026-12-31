import { useCallback, useEffect, useMemo, useState } from "react";
import { Banknote, FileText, Plus, ReceiptText, RefreshCw, Search, Undo2, UserRound, Wallet, X } from "lucide-react";
import { Badge, Button, Callout, EmptyState, Field, Input, LoadingBlock, Modal, Select, SegmentedControl, Textarea } from "../../components/ui";
import { PdfArtifactModal } from "../../components/PdfArtifactModal";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import {
  formatBpsPercent,
  formatBRL,
  formatCentsForInput,
  formatDateBR,
  formatDateTimeBR,
  parseBRLToCents,
  parsePercentToBps,
} from "../../lib/format";
import {
  buildReceivableFilter,
  expenseCategoryLabel,
  expenseStatusLabel,
  expenseStatusTone,
  EXPENSE_CATEGORY_OPTIONS,
  EXPENSE_RECURRENCE_OPTIONS,
  EXPENSE_STATUS_OPTIONS,
  feeLabel,
  RECEIVABLE_STATUS_OPTIONS,
  receivableStatusLabel,
  receivableStatusTone,
  recurrenceLabel,
  sumCents,
} from "../../lib/finance";
import type {
  BudgetSummary,
  Expense,
  PageIntent,
  PatientSummary,
  Payment,
  PaymentMethod,
  PdfArtifact,
  Receivable,
  Session,
} from "../../lib/types";

type FinanceTab = "receivables" | "payments" | "expenses";

function patientDisplayName(p: Pick<PatientSummary, "nome_completo" | "nome_social">): string {
  const social = (p.nome_social ?? "").trim();
  return social || p.nome_completo;
}

function todayIsoLocal(): string {
  const now = new Date();
  const parts = new Intl.DateTimeFormat("en-CA", { timeZone: "America/Sao_Paulo", year: "numeric", month: "2-digit", day: "2-digit" }).formatToParts(now);
  const get = (t: string) => parts.find((p) => p.type === t)?.value ?? "";
  return `${get("year")}-${get("month")}-${get("day")}`;
}

export function FinancePage({ session, intent }: { session: Session; intent?: PageIntent | null }) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const can = useCallback((p: string) => perms.includes(p), [perms]);
  const canManagePayments = can("financial.manage_payments");
  const canManageExpenses = can("financial.manage_expenses");
  const canReversePayment = can("financial.reverse");
  const canCancelReceivable = can("financial.cancel_receivable");
  const canDiscountPayment = can("financial.discount");

  const [tab, setTab] = useState<FinanceTab>("receivables");
  const [methods, setMethods] = useState<PaymentMethod[]>([]);
  const [patients, setPatients] = useState<PatientSummary[]>([]);
  const [cashOpen, setCashOpen] = useState<boolean | null>(null);
  const [pdfArtifact, setPdfArtifact] = useState<PdfArtifact | null>(null);
  const [pdfTitle, setPdfTitle] = useState("Documento PDF");

  // ---- Recebíveis ----
  const [recStatus, setRecStatus] = useState("");
  const [recFrom, setRecFrom] = useState("");
  const [recTo, setRecTo] = useState("");
  const [receivables, setReceivables] = useState<Receivable[]>([]);
  const [loadingRec, setLoadingRec] = useState(true);
  const [recError, setRecError] = useState<string | null>(null);

  // ---- Pagamentos ----
  const [payFrom, setPayFrom] = useState("");
  const [payTo, setPayTo] = useState("");
  const [payments, setPayments] = useState<Payment[]>([]);
  const [loadingPay, setLoadingPay] = useState(true);
  const [payError, setPayError] = useState<string | null>(null);

  // ---- Despesas ----
  const [expStatus, setExpStatus] = useState("");
  const [expenses, setExpenses] = useState<Expense[]>([]);
  const [loadingExp, setLoadingExp] = useState(true);
  const [expError, setExpError] = useState<string | null>(null);

  // ---- Modal recebível ----
  const [recModalOpen, setRecModalOpen] = useState(false);
  const [recEditId, setRecEditId] = useState<string | null>(null);
  const [recPatient, setRecPatient] = useState("");
  const [recDesc, setRecDesc] = useState("");
  const [recAmount, setRecAmount] = useState("");
  const [recDue, setRecDue] = useState(todayIsoLocal());
  const [recInstallments, setRecInstallments] = useState("1");
  const [recSaving, setRecSaving] = useState(false);

  // ---- Modal gerar do orçamento ----
  const [genOpen, setGenOpen] = useState(false);
  const [genBudgets, setGenBudgets] = useState<BudgetSummary[]>([]);
  const [genBudgetId, setGenBudgetId] = useState("");
  const [genDue, setGenDue] = useState(todayIsoLocal());
  const [genSaving, setGenSaving] = useState(false);
  const [genLoading, setGenLoading] = useState(false);

  // ---- Modal cancelar recebível ----
  const [cancelRec, setCancelRec] = useState<Receivable | null>(null);
  const [cancelReason, setCancelReason] = useState("");
  const [cancelSaving, setCancelSaving] = useState(false);

  // ---- Modal pagamento ----
  const [payOpen, setPayOpen] = useState(false);
  const [payPatientId, setPayPatientId] = useState("");
  const [payPatientQuery, setPayPatientQuery] = useState("");
  const [payPatientResults, setPayPatientResults] = useState<PatientSummary[]>([]);
  const [payPatientSearching, setPayPatientSearching] = useState(false);
  const [payPatientError, setPayPatientError] = useState<string | null>(null);
  const [payRecs, setPayRecs] = useState<Receivable[]>([]);
  const [payAmounts, setPayAmounts] = useState<Record<string, string>>({});
  const [payDiscount, setPayDiscount] = useState("");
  const [payMethodId, setPayMethodId] = useState("");
  const [payFeeInput, setPayFeeInput] = useState("");
  const [payReference, setPayReference] = useState("");
  const [payNotes, setPayNotes] = useState("");
  const [payLoadingRecs, setPayLoadingRecs] = useState(false);
  const [paySaving, setPaySaving] = useState(false);

  // ---- Modal estorno ----
  const [refundPayment, setRefundPayment] = useState<Payment | null>(null);
  const [refundReason, setRefundReason] = useState("");
  const [refundSaving, setRefundSaving] = useState(false);

  // ---- Modal despesa ----
  const [expModalOpen, setExpModalOpen] = useState(false);
  const [expEditId, setExpEditId] = useState<string | null>(null);
  const [expDesc, setExpDesc] = useState("");
  const [expCategory, setExpCategory] = useState("MATERIAIS");
  const [expSupplier, setExpSupplier] = useState("");
  const [expAmount, setExpAmount] = useState("");
  const [expDue, setExpDue] = useState(todayIsoLocal());
  const [expRecurrence, setExpRecurrence] = useState("NONE");
  const [expNotes, setExpNotes] = useState("");
  const [expSaving, setExpSaving] = useState(false);

  // ---- Modal pagar despesa ----
  const [payExpense, setPayExpense] = useState<Expense | null>(null);
  const [payExpenseMethod, setPayExpenseMethod] = useState("");
  const [payExpenseSaving, setPayExpenseSaving] = useState(false);

  const loadBase = useCallback(async () => {
    try {
      const [m, p, cash] = await Promise.all([
        api.paymentMethodsList(),
        api.patientsList({ query: "", status: "active" }),
        api.cashCurrent(),
      ]);
      setMethods(m.filter((x) => x.active));
      setPatients(p.items);
      setCashOpen(cash !== null);
      setPayMethodId((prev) => prev || m.find((x) => x.active)?.id || "");
      setPayExpenseMethod((prev) => prev || m.find((x) => x.active)?.id || "");
    } catch (err) {
      toast.error(errorMessage(err));
    }
  }, [toast]);

  const loadReceivables = useCallback(async () => {
    setLoadingRec(true);
    setRecError(null);
    try {
      const rows = await api.receivablesList(buildReceivableFilter({ status: recStatus, fromDue: recFrom, toDue: recTo }));
      setReceivables(rows);
    } catch (err) {
      setRecError(errorMessage(err));
    } finally {
      setLoadingRec(false);
    }
  }, [recStatus, recFrom, recTo]);

  const loadPayments = useCallback(async () => {
    setLoadingPay(true);
    setPayError(null);
    try {
      const rows = await api.paymentsList({ from_date: payFrom || null, to_date: payTo || null });
      setPayments(rows);
    } catch (err) {
      setPayError(errorMessage(err));
    } finally {
      setLoadingPay(false);
    }
  }, [payFrom, payTo]);

  const loadExpenses = useCallback(async () => {
    if (!canManageExpenses) {
      setExpenses([]);
      setLoadingExp(false);
      return;
    }
    setLoadingExp(true);
    setExpError(null);
    try {
      const rows = await api.expensesList({ status: expStatus || null });
      setExpenses(rows);
    } catch (err) {
      setExpError(errorMessage(err));
    } finally {
      setLoadingExp(false);
    }
  }, [expStatus, canManageExpenses]);

  useEffect(() => {
    void loadBase();
  }, [loadBase]);
  useEffect(() => {
    void loadReceivables();
  }, [loadReceivables]);
  useEffect(() => {
    void loadPayments();
  }, [loadPayments]);
  useEffect(() => {
    void loadExpenses();
  }, [loadExpenses]);

  const refreshAll = useCallback(() => {
    void loadReceivables();
    void loadPayments();
    void loadExpenses();
    void loadBase();
  }, [loadReceivables, loadPayments, loadExpenses, loadBase]);

  // Intenção vinda da paleta de comandos / ações rápidas.
  // Não carrega nem exibe Despesas sem permissão dedicada.
  useEffect(() => {
    if (!canManageExpenses && tab === "expenses") setTab("receivables");
  }, [canManageExpenses, tab]);

  useEffect(() => {
    if (!intent) return;
    const action = intent.action;
    if (action === "new-receivable" && canManagePayments) openNewReceivable();
    else if (action.startsWith("new-receivable:") && canManagePayments) {
      const patientId = action.slice("new-receivable:".length).trim();
      if (patientId) openNewReceivable(patientId);
    } else if (action === "new-payment" && canManagePayments) openPayment();
    else if (action.startsWith("new-payment:") && canManagePayments) {
      const patientId = action.slice("new-payment:".length).trim();
      if (patientId) openPayment({ patientId });
    } else if (action === "new-expense" && canManageExpenses) openNewExpense();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [intent?.nonce]);

  // -------------------------------------------------------------------------
  // Aberturas de modais
  // -------------------------------------------------------------------------
  function openNewReceivable(prefillPatientId?: string) {
    setRecEditId(null);
    setRecPatient(prefillPatientId || patients[0]?.id || "");
    setRecDesc("");
    setRecAmount("");
    setRecDue(todayIsoLocal());
    setRecInstallments("1");
    setRecModalOpen(true);
  }

  function openEditReceivable(r: Receivable) {
    setRecEditId(r.id);
    setRecPatient(r.patient_id);
    setRecDesc(r.description);
    setRecAmount(formatCentsForInput(r.amount_cents));
    setRecDue(r.due_date);
    setRecInstallments("1");
    setRecModalOpen(true);
  }

  async function submitReceivable() {
    const amount = parseBRLToCents(recAmount);
    if (amount === null || amount <= 0) {
      toast.error("Informe um valor válido maior que zero.");
      return;
    }
    if (!recPatient) {
      toast.error("Selecione o paciente.");
      return;
    }
    const installments = recEditId ? 1 : Number.parseInt(recInstallments || "1", 10);
    if (!Number.isFinite(installments) || installments < 1 || installments > 60) {
      toast.error("Número de parcelas deve estar entre 1 e 60.");
      return;
    }
    setRecSaving(true);
    try {
      await api.receivableSave({
        id: recEditId,
        patient_id: recPatient,
        description: recDesc,
        amount_cents: amount,
        due_date: recDue,
        installments,
      });
      toast.success(recEditId ? "Recebível atualizado." : "Recebível criado.");
      setRecModalOpen(false);
      refreshAll();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setRecSaving(false);
    }
  }

  async function openGenerateModal() {
    setGenBudgetId("");
    setGenDue(todayIsoLocal());
    setGenOpen(true);
    setGenLoading(true);
    try {
      const all = await api.budgetsList({ patient_id: null, status: null });
      setGenBudgets(all.filter((b) => (b.status === "APROVADO_TOTAL" || b.status === "APROVADO_PARCIAL") && b.approved_total_cents > 0));
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setGenLoading(false);
    }
  }

  async function submitGenerate() {
    if (!genBudgetId) {
      toast.error("Selecione um orçamento aprovado.");
      return;
    }
    setGenSaving(true);
    try {
      const created = await api.receivablesGenerateFromBudget({ budget_id: genBudgetId, first_due_date: genDue });
      toast.success(`${created.length} parcela(s) gerada(s).`);
      setGenOpen(false);
      refreshAll();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setGenSaving(false);
    }
  }

  async function submitCancelReceivable() {
    if (!cancelRec) return;
    setCancelSaving(true);
    try {
      await api.receivableCancel({ id: cancelRec.id, reason: cancelReason });
      toast.success("Recebível cancelado.");
      setCancelRec(null);
      setCancelReason("");
      refreshAll();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setCancelSaving(false);
    }
  }

  async function loadPatientReceivables(patientId: string, prefill?: { receivableId: string; amountCents: number }) {
    setPayPatientId(patientId);
    setPayAmounts({});
    setPayRecs([]);
    if (!patientId) return;
    setPayLoadingRecs(true);
    try {
      const rows = await api.receivablesList({ patient_id: patientId });
      const open = rows.filter((r) => r.outstanding_cents > 0 && r.status !== "CANCELLED");
      setPayRecs(open);
      if (prefill) {
        const target = open.find((r) => r.id === prefill.receivableId);
        if (target) setPayAmounts({ [target.id]: formatCentsForInput(prefill.amountCents) });
      }
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPayLoadingRecs(false);
    }
  }

  function choosePayPatient(p: PatientSummary) {
    setPayPatientQuery(patientDisplayName(p));
    setPayPatientResults([]);
    setPayPatientError(null);
    void loadPatientReceivables(p.id);
  }

  function clearPayPatient() {
    setPayPatientId("");
    setPayPatientQuery("");
    setPayPatientResults([]);
    setPayPatientError(null);
    setPayRecs([]);
    setPayAmounts({});
  }

  function openPayment(prefill?: { patientId: string; receivableId?: string; amountCents?: number }) {
    if (!cashOpen) {
      toast.error("Abra o caixa antes de registrar pagamentos.");
    }
    setPayMethodId(methods.find((m) => m.active)?.id ?? "");
    setPayFeeInput("");
    setPayReference("");
    setPayNotes("");
    setPayDiscount("");
    setPayOpen(true);
    if (prefill) {
      const known = patients.find((p) => p.id === prefill.patientId);
      if (known) {
        setPayPatientQuery(patientDisplayName(known));
      } else {
        setPayPatientQuery("");
        void api
          .patientGet(prefill.patientId)
          .then((p) => setPayPatientQuery((p.nome_social ?? "").trim() || p.nome_completo))
          .catch(() => {
            // O nome é apenas exibição; os recebíveis e o backend validam o paciente.
          });
      }
      void loadPatientReceivables(
        prefill.patientId,
        prefill.receivableId && prefill.amountCents !== undefined
          ? { receivableId: prefill.receivableId, amountCents: prefill.amountCents }
          : undefined,
      );
    } else {
      clearPayPatient();
    }
  }

  // Busca de pacientes ativos no pagamento (mesmo padrão da agenda).
  useEffect(() => {
    if (!payOpen) return;
    if (payPatientId) {
      setPayPatientResults([]);
      setPayPatientSearching(false);
      setPayPatientError(null);
      return;
    }
    const q = payPatientQuery.trim();
    if (q.length < 2) {
      setPayPatientResults([]);
      setPayPatientSearching(false);
      setPayPatientError(null);
      return;
    }
    let cancelled = false;
    setPayPatientSearching(true);
    const timer = window.setTimeout(() => {
      api
        .patientsList({ query: q, status: "active" })
        .then((res) => {
          if (cancelled) return;
          setPayPatientResults(res.items.slice(0, 8));
          setPayPatientError(null);
        })
        .catch((err) => {
          if (cancelled) return;
          setPayPatientResults([]);
          setPayPatientError(errorMessage(err));
        })
        .finally(() => {
          if (!cancelled) setPayPatientSearching(false);
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [payOpen, payPatientId, payPatientQuery]);

  const payPreview = useMemo(() => {
    const vals: number[] = [];
    for (const r of payRecs) {
      const raw = payAmounts[r.id];
      if (raw === undefined || raw.trim() === "") continue;
      const cents = parseBRLToCents(raw);
      if (cents !== null && cents > 0) vals.push(cents);
    }
    const cashCents = sumCents(vals);
    let discountCents = 0;
    if (payDiscount.trim() !== "") {
      const parsed = parseBRLToCents(payDiscount);
      if (parsed !== null && parsed > 0) discountCents = parsed;
    }
    return { cashCents, discountCents, settledCents: cashCents + discountCents };
  }, [payRecs, payAmounts, payDiscount]);

  function togglePayReceivable(r: Receivable, checked: boolean) {
    setPayAmounts((prev) => {
      const next = { ...prev };
      if (checked) next[r.id] = formatCentsForInput(r.outstanding_cents);
      else delete next[r.id];
      return next;
    });
  }

  async function submitPayment() {
    if (!payPatientId) {
      toast.error("Selecione o paciente.");
      return;
    }
    if (!payMethodId) {
      toast.error("Selecione a forma de pagamento.");
      return;
    }
    const allocations: { receivable_id: string; amount_cents: number }[] = [];
    for (const r of payRecs) {
      const raw = payAmounts[r.id];
      if (raw === undefined || raw.trim() === "") continue;
      const cents = parseBRLToCents(raw);
      if (cents === null || cents <= 0) {
        toast.error(`Valor inválido para ${r.description}.`);
        return;
      }
      allocations.push({ receivable_id: r.id, amount_cents: cents });
    }
    if (allocations.length === 0) {
      toast.error("Selecione ao menos um recebível e informe o valor.");
      return;
    }
    let feeBps: number | null = null;
    if (payFeeInput.trim()) {
      const parsed = parsePercentToBps(payFeeInput);
      if (parsed === null) {
        toast.error("Taxa do cartão inválida (use um percentual entre 0 e 100).");
        return;
      }
      feeBps = parsed;
    }
    let discountCents = 0;
    if (payDiscount.trim() !== "") {
      const parsedDiscount = parseBRLToCents(payDiscount);
      if (parsedDiscount === null || parsedDiscount < 0) {
        toast.error("Desconto inválido. Informe um valor em reais maior ou igual a zero.");
        return;
      }
      discountCents = parsedDiscount;
    }
    if (discountCents > 0 && !canDiscountPayment) {
      toast.error("Seu perfil não tem permissão para conceder desconto em pagamentos.");
      return;
    }
    setPaySaving(true);
    try {
      const created = await api.paymentCreate({
        allocations,
        method_id: payMethodId,
        card_fee_bps: feeBps,
        discount_cents: discountCents,
        reference: payReference,
        notes: payNotes,
      });
      // A confirmação usa os totais calculados e conferidos pelo backend.
      toast.success(
        created.discount_cents > 0
          ? `Pagamento ${created.receipt_number} registrado: ${formatBRL(created.amount_cents)} recebido e ${formatBRL(created.discount_cents)} de desconto.`
          : `Pagamento ${created.receipt_number} registrado: ${formatBRL(created.amount_cents)}.`,
      );
      setPayOpen(false);
      refreshAll();
      try {
        const art = await api.paymentReceiptPdf(created.id);
        setPdfTitle(`Recibo ${created.receipt_number}`);
        setPdfArtifact(art);
      } catch {
        // O pagamento já foi registrado; o recibo pode ser aberto depois pela lista.
      }
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPaySaving(false);
    }
  }

  async function submitRefund() {
    if (!refundPayment) return;
    setRefundSaving(true);
    try {
      const rev = await api.paymentReverse({ payment_id: refundPayment.id, reason: refundReason });
      toast.success(`Estorno ${rev.receipt_number} registrado.`);
      setRefundPayment(null);
      setRefundReason("");
      refreshAll();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setRefundSaving(false);
    }
  }

  async function openReceipt(payment: Payment) {
    try {
      const art = await api.paymentReceiptPdf(payment.id);
      setPdfTitle(`Recibo ${payment.receipt_number}`);
      setPdfArtifact(art);
    } catch (err) {
      toast.error(errorMessage(err));
    }
  }

  function openNewExpense() {
    setExpEditId(null);
    setExpDesc("");
    setExpCategory("MATERIAIS");
    setExpSupplier("");
    setExpAmount("");
    setExpDue(todayIsoLocal());
    setExpRecurrence("NONE");
    setExpNotes("");
    setExpModalOpen(true);
  }

  function openEditExpense(e: Expense) {
    setExpEditId(e.id);
    setExpDesc(e.description);
    setExpCategory(e.category);
    setExpSupplier(e.supplier ?? "");
    setExpAmount(formatCentsForInput(e.amount_cents));
    setExpDue(e.due_date);
    setExpRecurrence(e.recurrence ?? "NONE");
    setExpNotes(e.notes ?? "");
    setExpModalOpen(true);
  }

  async function submitExpense() {
    const amount = parseBRLToCents(expAmount);
    if (amount === null || amount <= 0) {
      toast.error("Informe um valor válido maior que zero.");
      return;
    }
    setExpSaving(true);
    try {
      await api.expenseSave({
        id: expEditId,
        description: expDesc,
        category: expCategory,
        supplier: expSupplier,
        amount_cents: amount,
        due_date: expDue,
        recurrence: expRecurrence,
        dentist_id: null,
        notes: expNotes,
      });
      toast.success(expEditId ? "Despesa atualizada." : "Despesa criada.");
      setExpModalOpen(false);
      refreshAll();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setExpSaving(false);
    }
  }

  async function submitPayExpense() {
    if (!payExpense) return;
    if (!payExpenseMethod) {
      toast.error("Selecione a forma de pagamento.");
      return;
    }
    setPayExpenseSaving(true);
    try {
      await api.expensePay({ id: payExpense.id, method_id: payExpenseMethod });
      toast.success("Despesa paga e vinculada ao caixa aberto.");
      setPayExpense(null);
      refreshAll();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPayExpenseSaving(false);
    }
  }

  async function cancelExpense(e: Expense) {
    try {
      await api.expenseCancel({ id: e.id });
      toast.success("Despesa cancelada.");
      refreshAll();
    } catch (err) {
      toast.error(errorMessage(err));
    }
  }

  // -------------------------------------------------------------------------
  // Render
  // -------------------------------------------------------------------------
  const receivablesOpenTotal = useMemo(
    () => sumCents(receivables.filter((r) => r.status !== "CANCELLED" && r.status !== "PAID").map((r) => r.outstanding_cents)),
    [receivables],
  );
  const receivablesOverdueTotal = useMemo(
    () => sumCents(receivables.filter((r) => r.status === "OVERDUE").map((r) => r.outstanding_cents)),
    [receivables],
  );
  const expensesPendingTotal = useMemo(
    () => sumCents(expenses.filter((e) => e.status === "PENDING").map((e) => e.amount_cents)),
    [expenses],
  );
  const genSelected = genBudgets.find((b) => b.id === genBudgetId);

  return (
    <div className="space-y-4">
      <div className="card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex flex-wrap items-center gap-3">
          <SegmentedControl<FinanceTab>
            ariaLabel="Seções do financeiro"
            value={tab}
            onChange={setTab}
            options={[
              { id: "receivables", label: "A receber", icon: <Wallet className="size-3.5" aria-hidden="true" /> },
              { id: "payments", label: "Pagamentos", icon: <Banknote className="size-3.5" aria-hidden="true" /> },
              ...(canManageExpenses
                ? [{ id: "expenses" as const, label: "Despesas", icon: <ReceiptText className="size-3.5" aria-hidden="true" /> }]
                : []),
            ]}
          />
          <Badge tone={cashOpen ? "success" : "warning"}>{cashOpen ? "Caixa aberto" : "Caixa fechado"}</Badge>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {tab === "receivables" && canManagePayments ? (
            <>
              <Button variant="secondary" size="sm" onClick={() => void openGenerateModal()}>
                <FileText className="size-3.5" aria-hidden="true" />
                Gerar do orçamento
              </Button>
              <Button size="sm" onClick={() => openNewReceivable()}>
                <Plus className="size-3.5" aria-hidden="true" />
                Novo recebível
              </Button>
            </>
          ) : null}
          {tab === "payments" && canManagePayments ? (
            <Button size="sm" onClick={() => openPayment()}>
              <Plus className="size-3.5" aria-hidden="true" />
              Novo pagamento
            </Button>
          ) : null}
          {tab === "expenses" && canManageExpenses ? (
            <Button size="sm" onClick={openNewExpense}>
              <Plus className="size-3.5" aria-hidden="true" />
              Nova despesa
            </Button>
          ) : null}
          <Button variant="secondary" size="sm" onClick={refreshAll} loading={loadingRec || loadingPay || loadingExp}>
            {!(loadingRec || loadingPay || loadingExp) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
            Atualizar
          </Button>
        </div>
      </div>

      {!cashOpen ? (
        <Callout tone="warning" title="Caixa fechado">
          Pagamentos e despesas pagas exigem um caixa aberto. Abra o caixa na seção <strong>Caixa</strong> para registrar movimentações.
        </Callout>
      ) : null}

      {/* ----------------------------- A RECEBER ----------------------------- */}
      {tab === "receivables" ? (
        <div className="space-y-3">
          <div className="card flex flex-wrap items-end gap-3 p-4">
            <div className="w-[180px]">
              <Field label="Status" htmlFor="rec-status">
                <Select id="rec-status" value={recStatus} onChange={(e) => setRecStatus(e.target.value)} className="h-10">
                  <option value="">Todos</option>
                  {RECEIVABLE_STATUS_OPTIONS.map((o) => (
                    <option key={o.id} value={o.id}>
                      {o.label}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
            <div className="w-[165px]">
              <Field label="Vence a partir de" htmlFor="rec-from">
                <Input id="rec-from" type="date" value={recFrom} onChange={(e) => setRecFrom(e.target.value)} className="h-10" />
              </Field>
            </div>
            <div className="w-[165px]">
              <Field label="Vence até" htmlFor="rec-to">
                <Input id="rec-to" type="date" value={recTo} onChange={(e) => setRecTo(e.target.value)} className="h-10" />
              </Field>
            </div>
            <div className="ml-auto flex flex-wrap gap-2 text-[12.5px]">
              <span className="rounded-lg border border-border bg-surface-2 px-3 py-1.5">
                Em aberto: <strong className="text-ink">{formatBRL(receivablesOpenTotal)}</strong>
              </span>
              <span className="rounded-lg border border-danger-border bg-danger-50 px-3 py-1.5 text-danger">
                Vencido: <strong>{formatBRL(receivablesOverdueTotal)}</strong>
              </span>
            </div>
          </div>

          {recError ? (
            <Callout tone="danger" title="Não foi possível carregar os recebíveis">
              {recError}
            </Callout>
          ) : (
            <div className="card overflow-hidden">
              {loadingRec && receivables.length === 0 ? (
                <LoadingBlock label="Carregando recebíveis..." />
              ) : receivables.length === 0 ? (
                <EmptyState
                  icon={<Wallet className="size-5" aria-hidden="true" />}
                  title="Nenhum recebível encontrado"
                  description="Gere as parcelas de um orçamento aprovado ou cadastre uma cobrança manual."
                />
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[980px] border-collapse text-left">
                    <thead>
                      <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                        <th className="px-5 py-3">Paciente</th>
                        <th className="px-4 py-3">Descrição</th>
                        <th className="px-4 py-3">Parcela</th>
                        <th className="px-4 py-3">Vencimento</th>
                        <th className="px-4 py-3 text-right">Valor</th>
                        <th className="px-4 py-3 text-right">Em aberto</th>
                        <th className="px-4 py-3">Status</th>
                        <th className="px-5 py-3 text-right">Ações</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {receivables.map((r) => {
                        const canEdit = !r.budget_id && r.paid_cents === 0 && r.status === "PENDING" && canManagePayments;
                        const canCancel = r.status !== "CANCELLED" && r.paid_cents === 0 && canCancelReceivable;
                        const canReceive = r.outstanding_cents > 0 && r.status !== "CANCELLED" && canManagePayments;
                        return (
                          <tr key={r.id} className="align-top transition-colors hover:bg-surface-2/50">
                            <td className="px-5 py-3 text-[13px] font-medium text-ink">{r.patient_name}</td>
                            <td className="max-w-[240px] px-4 py-3 text-[12.5px] text-ink-soft">
                              <div className="truncate" title={r.description}>
                                {r.description}
                              </div>
                              {r.budget_code ? <div className="text-[11px] text-muted">Orçamento {r.budget_code}</div> : null}
                            </td>
                            <td className="px-4 py-3 text-[12.5px] tnum text-ink-soft">
                              {r.installment_number}/{r.total_installments}
                            </td>
                            <td className="whitespace-nowrap px-4 py-3 text-[12.5px] tnum text-ink-soft">{formatDateBR(r.due_date)}</td>
                            <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink">{formatBRL(r.amount_cents)}</td>
                            <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum font-medium text-ink">
                              {formatBRL(r.outstanding_cents)}
                            </td>
                            <td className="whitespace-nowrap px-4 py-3">
                              <Badge tone={receivableStatusTone(r.status)}>{receivableStatusLabel(r.status)}</Badge>
                            </td>
                            <td className="whitespace-nowrap px-5 py-3 text-right">
                              <div className="inline-flex flex-wrap justify-end gap-1.5">
                                {canReceive ? (
                                  <Button
                                    size="sm"
                                    variant="secondary"
                                    onClick={() =>
                                      openPayment({ patientId: r.patient_id, receivableId: r.id, amountCents: r.outstanding_cents })
                                    }
                                  >
                                    Receber
                                  </Button>
                                ) : null}
                                {canEdit ? (
                                  <Button size="sm" variant="ghost" onClick={() => openEditReceivable(r)}>
                                    Editar
                                  </Button>
                                ) : null}
                                {canCancel ? (
                                  <Button
                                    size="sm"
                                    variant="ghost"
                                    onClick={() => {
                                      setCancelRec(r);
                                      setCancelReason("");
                                    }}
                                  >
                                    Cancelar
                                  </Button>
                                ) : null}
                              </div>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}
        </div>
      ) : null}

      {/* ----------------------------- PAGAMENTOS ----------------------------- */}
      {tab === "payments" ? (
        <div className="space-y-3">
          <div className="card flex flex-wrap items-end gap-3 p-4">
            <div className="w-[170px]">
              <Field label="Recebidos a partir de" htmlFor="pay-from">
                <Input id="pay-from" type="date" value={payFrom} onChange={(e) => setPayFrom(e.target.value)} className="h-10" />
              </Field>
            </div>
            <div className="w-[170px]">
              <Field label="Recebidos até" htmlFor="pay-to">
                <Input id="pay-to" type="date" value={payTo} onChange={(e) => setPayTo(e.target.value)} className="h-10" />
              </Field>
            </div>
            <span className="ml-auto text-[12px] text-muted">Estornos aparecem como pagamentos negativos vinculados ao recibo original.</span>
          </div>
          {payError ? (
            <Callout tone="danger" title="Não foi possível carregar os pagamentos">
              {payError}
            </Callout>
          ) : (
            <div className="card overflow-hidden">
              {loadingPay && payments.length === 0 ? (
                <LoadingBlock label="Carregando pagamentos..." />
              ) : payments.length === 0 ? (
                <EmptyState
                  icon={<Banknote className="size-5" aria-hidden="true" />}
                  title="Nenhum pagamento registrado"
                  description="Com o caixa aberto, registre pagamentos parciais ou agrupados em A receber."
                />
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[1020px] border-collapse text-left">
                    <thead>
                      <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                        <th className="px-5 py-3">Recibo</th>
                        <th className="px-4 py-3">Data</th>
                        <th className="px-4 py-3">Paciente</th>
                        <th className="px-4 py-3">Forma</th>
                        <th className="px-4 py-3 text-right">Valor</th>
                        <th className="px-4 py-3 text-right">Líquido</th>
                        <th className="px-4 py-3">Situação</th>
                        <th className="px-5 py-3 text-right">Ações</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {payments.map((p) => {
                        const isReversal = p.reversal_of_payment_id !== null || p.amount_cents < 0;
                        const isReversed = p.reversed_by_payment_id !== null;
                        const canReverse = p.amount_cents > 0 && !isReversed && canReversePayment;
                        return (
                          <tr key={p.id} className="align-top transition-colors hover:bg-surface-2/50">
                            <td className="whitespace-nowrap px-5 py-3 font-mono text-[12px] font-semibold text-ink">{p.receipt_number}</td>
                            <td className="whitespace-nowrap px-4 py-3 text-[12.5px] tnum text-ink-soft">{formatDateTimeBR(p.received_at)}</td>
                            <td className="px-4 py-3 text-[12.5px] text-ink">
                              <div className="font-medium">{p.patient_name}</div>
                              {p.allocations.length > 0 ? (
                                <div className="mt-0.5 text-[11px] text-muted">
                                  {p.allocations.length} alocação(ões):{" "}
                                  {p.allocations
                                    .map((a) => `${a.installment_number}/${a.total_installments} ${formatBRL(a.allocated_cents)}`)
                                    .join(" · ")}
                                </div>
                              ) : null}
                            </td>
                            <td className="whitespace-nowrap px-4 py-3 text-[12.5px] text-ink-soft">
                              <div>{p.method}</div>
                              {p.card_fee_bps > 0 ? <div className="text-[11px] text-muted">Taxa {formatBpsPercent(p.card_fee_bps)}</div> : null}
                            </td>
                            <td className={cnTnum(p.amount_cents < 0 ? "text-danger" : "text-ink")}>{formatBRL(p.amount_cents)}</td>
                            <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink-soft">{formatBRL(p.net_amount_cents)}</td>
                            <td className="whitespace-nowrap px-4 py-3">
                              {isReversal ? (
                                <Badge tone="danger">Estorno</Badge>
                              ) : isReversed ? (
                                <Badge tone="neutral">Estornado</Badge>
                              ) : (
                                <Badge tone="success">Confirmado</Badge>
                              )}
                            </td>
                            <td className="whitespace-nowrap px-5 py-3 text-right">
                              <div className="inline-flex flex-wrap justify-end gap-1.5">
                                <Button size="sm" variant="secondary" onClick={() => void openReceipt(p)}>
                                  <FileText className="size-3.5" aria-hidden="true" />
                                  Recibo PDF
                                </Button>
                                {canReverse ? (
                                  <Button
                                    size="sm"
                                    variant="ghost"
                                    onClick={() => {
                                      setRefundPayment(p);
                                      setRefundReason("");
                                    }}
                                  >
                                    <Undo2 className="size-3.5" aria-hidden="true" />
                                    Estornar
                                  </Button>
                                ) : null}
                              </div>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}
        </div>
      ) : null}

      {/* ----------------------------- DESPESAS ----------------------------- */}
      {tab === "expenses" ? (
        <div className="space-y-3">
          <div className="card flex flex-wrap items-end gap-3 p-4">
            <div className="w-[180px]">
              <Field label="Status" htmlFor="exp-status-filter">
                <Select id="exp-status-filter" value={expStatus} onChange={(e) => setExpStatus(e.target.value)} className="h-10">
                  <option value="">Todas</option>
                  {EXPENSE_STATUS_OPTIONS.map((o) => (
                    <option key={o.id} value={o.id}>
                      {o.label}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
            <span className="ml-auto rounded-lg border border-border bg-surface-2 px-3 py-1.5 text-[12.5px]">
              Pendentes: <strong className="text-ink">{formatBRL(expensesPendingTotal)}</strong>
            </span>
          </div>
          {expError ? (
            <Callout tone="danger" title="Não foi possível carregar as despesas">
              {expError}
            </Callout>
          ) : (
            <div className="card overflow-hidden">
              {loadingExp && expenses.length === 0 ? (
                <LoadingBlock label="Carregando despesas..." />
              ) : expenses.length === 0 ? (
                <EmptyState
                  icon={<ReceiptText className="size-5" aria-hidden="true" />}
                  title="Nenhuma despesa encontrada"
                  description="Cadastre despesas da clínica e pague-as com o caixa aberto."
                />
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[960px] border-collapse text-left">
                    <thead>
                      <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                        <th className="px-5 py-3">Descrição</th>
                        <th className="px-4 py-3">Categoria</th>
                        <th className="px-4 py-3">Vencimento</th>
                        <th className="px-4 py-3 text-right">Valor</th>
                        <th className="px-4 py-3">Status</th>
                        <th className="px-4 py-3">Pagamento</th>
                        <th className="px-5 py-3 text-right">Ações</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {expenses.map((e) => (
                        <tr key={e.id} className="align-top transition-colors hover:bg-surface-2/50">
                          <td className="px-5 py-3 text-[13px] font-medium text-ink">
                            <div>{e.description}</div>
                            {e.supplier ? <div className="text-[11px] font-normal text-muted">{e.supplier}</div> : null}
                          </td>
                          <td className="whitespace-nowrap px-4 py-3 text-[12.5px] text-ink-soft">
                            <div>{expenseCategoryLabel(e.category)}</div>
                            <div className="text-[11px] text-muted">{recurrenceLabel(e.recurrence)}</div>
                          </td>
                          <td className="whitespace-nowrap px-4 py-3 text-[12.5px] tnum text-ink-soft">{formatDateBR(e.due_date)}</td>
                          <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum font-medium text-ink">{formatBRL(e.amount_cents)}</td>
                          <td className="whitespace-nowrap px-4 py-3">
                            <Badge tone={expenseStatusTone(e.status, e.is_overdue)}>
                              {e.is_overdue && e.status === "PENDING" ? "Vencida" : expenseStatusLabel(e.status)}
                            </Badge>
                          </td>
                          <td className="whitespace-nowrap px-4 py-3 text-[12px] text-ink-soft">
                            {e.paid_at ? (
                              <>
                                <div>{formatDateTimeBR(e.paid_at)}</div>
                                <div className="text-[11px] text-muted">{e.method ?? "—"}</div>
                              </>
                            ) : (
                              <span className="text-muted">—</span>
                            )}
                          </td>
                          <td className="whitespace-nowrap px-5 py-3 text-right">
                            {canManageExpenses && e.status === "PENDING" ? (
                              <div className="inline-flex flex-wrap justify-end gap-1.5">
                                <Button
                                  size="sm"
                                  variant="secondary"
                                  onClick={() => {
                                    setPayExpense(e);
                                    setPayExpenseMethod(methods.find((m) => m.active)?.id ?? "");
                                  }}
                                >
                                  Pagar
                                </Button>
                                <Button size="sm" variant="ghost" onClick={() => openEditExpense(e)}>
                                  Editar
                                </Button>
                                <Button size="sm" variant="ghost" onClick={() => void cancelExpense(e)}>
                                  Cancelar
                                </Button>
                              </div>
                            ) : (
                              <span className="text-[12px] text-muted">—</span>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}
        </div>
      ) : null}

      {/* ----------------------------- MODAIS ----------------------------- */}

      <Modal
        open={recModalOpen}
        onClose={() => setRecModalOpen(false)}
        title={recEditId ? "Editar recebível" : "Novo recebível"}
        description="Cobrança manual. Parcelas geradas de orçamento são criadas em Gerar do orçamento."
        footer={
          <>
            <Button variant="secondary" onClick={() => setRecModalOpen(false)} disabled={recSaving}>
              Cancelar
            </Button>
            <Button loading={recSaving} onClick={() => void submitReceivable()}>
              Salvar
            </Button>
          </>
        }
      >
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Field label="Paciente" htmlFor="rec-patient">
              <Select id="rec-patient" value={recPatient} onChange={(e) => setRecPatient(e.target.value)} disabled={!!recEditId}>
                <option value="">Selecione o paciente</option>
                {patients.map((p) => (
                  <option key={p.id} value={p.id}>
                    {patientDisplayName(p)}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          <div className="sm:col-span-2">
            <Field label="Descrição" htmlFor="rec-desc">
              <Input id="rec-desc" value={recDesc} onChange={(e) => setRecDesc(e.target.value)} maxLength={180} placeholder="Ex.: Restauração em resina" />
            </Field>
          </div>
          <Field label="Valor total (R$)" htmlFor="rec-amount" hint={recEditId && !recInstallments ? undefined : "Para várias parcelas, o total é dividido entre elas"}>
            <Input id="rec-amount" value={recAmount} onChange={(e) => setRecAmount(e.target.value)} placeholder="0,00" inputMode="decimal" />
          </Field>
          <Field label="Primeiro vencimento" htmlFor="rec-due">
            <Input id="rec-due" type="date" value={recDue} onChange={(e) => setRecDue(e.target.value)} />
          </Field>
          {!recEditId ? (
            <Field label="Parcelas" htmlFor="rec-installments" hint="1 a 60 parcelas mensais">
              <Input
                id="rec-installments"
                type="number"
                min={1}
                max={60}
                value={recInstallments}
                onChange={(e) => setRecInstallments(e.target.value)}
              />
            </Field>
          ) : null}
        </div>
      </Modal>

      <Modal
        open={genOpen}
        onClose={() => setGenOpen(false)}
        title="Gerar contas a receber do orçamento"
        description="As parcelas seguem o número de parcelas do plano aprovado e o total aprovado do orçamento."
        footer={
          <>
            <Button variant="secondary" onClick={() => setGenOpen(false)} disabled={genSaving}>
              Cancelar
            </Button>
            <Button loading={genSaving} onClick={() => void submitGenerate()} disabled={!genBudgetId}>
              Gerar parcelas
            </Button>
          </>
        }
      >
        {genLoading ? (
          <LoadingBlock label="Carregando orçamentos aprovados..." />
        ) : genBudgets.length === 0 ? (
          <EmptyState
            icon={<FileText className="size-5" aria-hidden="true" />}
            title="Nenhum orçamento aprovado sem duplicidade"
            description="Aprove um orçamento no Prontuário. Orçamentos já gerados continuam bloqueados para nova geração."
          />
        ) : (
          <div className="space-y-3">
            <Field label="Orçamento aprovado" htmlFor="gen-budget">
              <Select id="gen-budget" value={genBudgetId} onChange={(e) => setGenBudgetId(e.target.value)}>
                <option value="">Selecione o orçamento</option>
                {genBudgets.map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.code} · {b.patient_name} · {formatBRL(b.approved_total_cents)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Primeiro vencimento" htmlFor="gen-due">
              <Input id="gen-due" type="date" value={genDue} onChange={(e) => setGenDue(e.target.value)} />
            </Field>
            {genSelected ? (
              <Callout tone="primary" title="Resumo">
                {genSelected.code} · {genSelected.patient_name} · {genSelected.approved_items_count} item(ns) aprovado(s) ·{" "}
                {formatBRL(genSelected.approved_total_cents)}.
              </Callout>
            ) : null}
          </div>
        )}
      </Modal>

      <Modal
        open={cancelRec !== null}
        onClose={() => setCancelRec(null)}
        title="Cancelar recebível"
        description={cancelRec ? `${cancelRec.patient_name} · ${cancelRec.description} · ${formatBRL(cancelRec.outstanding_cents)}` : undefined}
        size="sm"
        footer={
          <>
            <Button variant="secondary" onClick={() => setCancelRec(null)} disabled={cancelSaving}>
              Voltar
            </Button>
            <Button variant="danger" loading={cancelSaving} onClick={() => void submitCancelReceivable()}>
              Cancelar recebível
            </Button>
          </>
        }
      >
        <Field label="Motivo (opcional)" htmlFor="cancel-reason">
          <Textarea id="cancel-reason" value={cancelReason} onChange={(e) => setCancelReason(e.target.value)} rows={3} maxLength={300} />
        </Field>
      </Modal>

      <Modal
        open={payOpen}
        onClose={() => setPayOpen(false)}
        title="Registrar pagamento"
        description="Selecione um ou mais recebíveis em aberto do mesmo paciente. O pagamento pode ser parcial."
        size="lg"
        footer={
          <>
            <div className="mr-auto text-[13px] leading-5">
              <div>
                Recebido (caixa): <strong className="text-ink">{formatBRL(payPreview.cashCents)}</strong>
              </div>
              {payPreview.discountCents > 0 ? (
                <div className="text-muted">
                  Desconto: {formatBRL(payPreview.discountCents)} · Total quitado:{" "}
                  <strong className="text-ink">{formatBRL(payPreview.settledCents)}</strong>
                </div>
              ) : null}
            </div>
            <Button variant="secondary" onClick={() => setPayOpen(false)} disabled={paySaving}>
              Cancelar
            </Button>
            <Button
              loading={paySaving}
              onClick={() => void submitPayment()}
              disabled={!cashOpen || (payPreview.discountCents > 0 && !canDiscountPayment)}
            >
              Registrar pagamento
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <div className="space-y-2">
            <Field
              label="Paciente"
              htmlFor="pay-patient"
              hint="Digite ao menos 2 letras do nome, CPF ou telefone e selecione o paciente ativo."
            >
              <Input
                id="pay-patient"
                autoComplete="off"
                leading={<Search className="size-4" aria-hidden="true" />}
                trailing={
                  payPatientId ? (
                    <button
                      type="button"
                      aria-label="Limpar paciente selecionado"
                      title="Trocar de paciente"
                      className="flex size-8 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface-2 hover:text-ink"
                      onClick={clearPayPatient}
                    >
                      <X className="size-4" aria-hidden="true" />
                    </button>
                  ) : undefined
                }
                value={payPatientQuery}
                placeholder="Nome, CPF ou telefone do paciente"
                maxLength={120}
                onChange={(e) => {
                  const value = e.target.value;
                  setPayPatientQuery(value);
                  if (payPatientId) {
                    setPayPatientId("");
                    setPayRecs([]);
                    setPayAmounts({});
                  }
                }}
              />
            </Field>
            {payPatientId ? (
              <div className="flex items-center gap-2 rounded-xl border border-primary/25 bg-primary-50 px-3 py-2 text-[13px] text-primary-600">
                <UserRound className="size-4 shrink-0" aria-hidden="true" />
                <span className="min-w-0 flex-1 truncate font-medium">{payPatientQuery}</span>
                <span className="text-[11px] font-semibold uppercase tracking-wide">Selecionado</span>
              </div>
            ) : null}
            {!payPatientId && payPatientQuery.trim().length >= 2 ? (
              <div className="overflow-hidden rounded-xl border border-border bg-surface">
                {payPatientSearching ? (
                  <div className="px-3 py-2.5 text-[12.5px] text-muted">Buscando pacientes...</div>
                ) : payPatientError ? (
                  <div className="px-3 py-2.5 text-[12.5px] text-danger">{payPatientError}</div>
                ) : payPatientResults.length === 0 ? (
                  <div className="px-3 py-2.5 text-[12.5px] text-muted">
                    Nenhum paciente ativo encontrado. Cadastre o paciente em Pacientes ou verifique a busca.
                  </div>
                ) : (
                  <ul
                    className="max-h-52 divide-y divide-border overflow-y-auto"
                    role="listbox"
                    aria-label="Pacientes encontrados"
                  >
                    {payPatientResults.map((item) => (
                      <li key={item.id}>
                        <button
                          type="button"
                          role="option"
                          aria-selected={false}
                          onClick={() => choosePayPatient(item)}
                          className="flex w-full items-center gap-2 px-3 py-2 text-left transition-colors hover:bg-surface-2"
                        >
                          <span className="min-w-0 flex-1">
                            <span className="block truncate text-[13px] font-medium text-ink">
                              {patientDisplayName(item)}
                            </span>
                            <span className="block truncate text-[11.5px] text-muted">
                              {item.cpf ? `CPF ${item.cpf}` : "CPF não informado"}
                              {item.telefone || item.whatsapp ? ` · ${item.whatsapp || item.telefone}` : ""}
                            </span>
                          </span>
                          {item.critical_alert_count > 0 ? <Badge tone="danger">Alerta crítico</Badge> : null}
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            ) : null}
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Forma de pagamento" htmlFor="pay-method">
              <Select id="pay-method" value={payMethodId} onChange={(e) => setPayMethodId(e.target.value)}>
                <option value="">Selecione</option>
                {methods.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name}
                    {m.fee_bps > 0 ? ` (${feeLabel(m.fee_bps)})` : ""}
                  </option>
                ))}
              </Select>
            </Field>
            <Field
              label="Desconto (R$) — opcional"
              htmlFor="pay-discount"
              hint={
                canDiscountPayment
                  ? "Reduz o saldo devedor sem alterar o valor recebido no caixa. O backend confere os totais."
                  : "Seu perfil não tem permissão para conceder desconto."
              }
            >
              <Input
                id="pay-discount"
                value={payDiscount}
                onChange={(e) => setPayDiscount(e.target.value)}
                placeholder="0,00"
                inputMode="decimal"
                disabled={!canDiscountPayment}
              />
            </Field>
          </div>

          {payPatientId ? (
            payLoadingRecs ? (
              <LoadingBlock label="Carregando recebíveis do paciente..." />
            ) : payRecs.length === 0 ? (
              <Callout tone="primary" title="Nenhum recebível em aberto">
                Este paciente não possui parcelas pendentes. Gere os recebíveis do orçamento aprovado em A receber.
              </Callout>
            ) : (
              <div className="overflow-hidden rounded-xl border border-border">
                <table className="w-full border-collapse text-left">
                  <thead>
                    <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                      <th className="w-10 px-3 py-2" />
                      <th className="px-3 py-2">Recebível</th>
                      <th className="px-3 py-2 text-right">Em aberto</th>
                      <th className="px-3 py-2 text-right">Valor a alocar</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {payRecs.map((r) => {
                      const checked = payAmounts[r.id] !== undefined;
                      return (
                        <tr key={r.id}>
                          <td className="px-3 py-2 align-middle">
                            <input
                              type="checkbox"
                              aria-label={`Incluir ${r.description}`}
                              checked={checked}
                              onChange={(e) => togglePayReceivable(r, e.target.checked)}
                              className="size-4 accent-[var(--primary)]"
                            />
                          </td>
                          <td className="px-3 py-2 text-[12.5px]">
                            <div className="font-medium text-ink">{r.description}</div>
                            <div className="text-[11px] text-muted">
                              Parcela {r.installment_number}/{r.total_installments} · vence {formatDateBR(r.due_date)}
                            </div>
                          </td>
                          <td className="whitespace-nowrap px-3 py-2 text-right text-[12px] tnum text-ink-soft">{formatBRL(r.outstanding_cents)}</td>
                          <td className="px-3 py-2 text-right">
                            {checked ? (
                              <Input
                                aria-label={`Valor para ${r.description}`}
                                value={payAmounts[r.id] ?? ""}
                                onChange={(e) => setPayAmounts((prev) => ({ ...prev, [r.id]: e.target.value }))}
                                placeholder="0,00"
                                inputMode="decimal"
                                className="h-9 w-[120px] text-right"
                              />
                            ) : (
                              <span className="text-[12px] text-muted">—</span>
                            )}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )
          ) : null}

          <div className="grid gap-3 sm:grid-cols-3">
            <Field label="Taxa do cartão (%) — opcional" htmlFor="pay-fee" hint="Vazio usa a taxa padrão da forma">
              <Input id="pay-fee" value={payFeeInput} onChange={(e) => setPayFeeInput(e.target.value)} placeholder="Ex.: 3,5" inputMode="decimal" />
            </Field>
            <Field label="Referência" htmlFor="pay-ref">
              <Input id="pay-ref" value={payReference} onChange={(e) => setPayReference(e.target.value)} maxLength={120} placeholder="Nº da transação, autorização..." />
            </Field>
            <Field label="Observações" htmlFor="pay-notes">
              <Input id="pay-notes" value={payNotes} onChange={(e) => setPayNotes(e.target.value)} maxLength={500} />
            </Field>
          </div>
        </div>
      </Modal>

      <Modal
        open={refundPayment !== null}
        onClose={() => setRefundPayment(null)}
        title="Estornar pagamento"
        description={
          refundPayment
            ? `${refundPayment.receipt_number} · ${refundPayment.patient_name} · ${formatBRL(refundPayment.amount_cents)} via ${refundPayment.method}`
            : undefined
        }
        size="sm"
        footer={
          <>
            <Button variant="secondary" onClick={() => setRefundPayment(null)} disabled={refundSaving}>
              Voltar
            </Button>
            <Button variant="danger" loading={refundSaving} onClick={() => void submitRefund()}>
              Confirmar estorno
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <Callout tone="warning" title="O que acontece no estorno">
            Um pagamento negativo é registrado no caixa atual, as parcelas voltam a ficar em aberto e as comissões vinculadas são
            canceladas ou ajustadas negativamente.
          </Callout>
          <Field label="Motivo" htmlFor="refund-reason">
            <Textarea id="refund-reason" value={refundReason} onChange={(e) => setRefundReason(e.target.value)} rows={3} maxLength={300} />
          </Field>
        </div>
      </Modal>

      <Modal
        open={expModalOpen}
        onClose={() => setExpModalOpen(false)}
        title={expEditId ? "Editar despesa" : "Nova despesa"}
        description="Despesas pendentes podem ser pagas com o caixa aberto, vinculando o pagamento à sessão."
        footer={
          <>
            <Button variant="secondary" onClick={() => setExpModalOpen(false)} disabled={expSaving}>
              Cancelar
            </Button>
            <Button loading={expSaving} onClick={() => void submitExpense()}>
              Salvar
            </Button>
          </>
        }
      >
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Field label="Descrição" htmlFor="exp-desc">
              <Input id="exp-desc" value={expDesc} onChange={(e) => setExpDesc(e.target.value)} maxLength={180} />
            </Field>
          </div>
          <Field label="Categoria" htmlFor="exp-cat">
            <Select id="exp-cat" value={expCategory} onChange={(e) => setExpCategory(e.target.value)}>
              {EXPENSE_CATEGORY_OPTIONS.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Fornecedor" htmlFor="exp-supplier">
            <Input id="exp-supplier" value={expSupplier} onChange={(e) => setExpSupplier(e.target.value)} maxLength={120} />
          </Field>
          <Field label="Valor (R$)" htmlFor="exp-amount">
            <Input id="exp-amount" value={expAmount} onChange={(e) => setExpAmount(e.target.value)} placeholder="0,00" inputMode="decimal" />
          </Field>
          <Field label="Vencimento" htmlFor="exp-due">
            <Input id="exp-due" type="date" value={expDue} onChange={(e) => setExpDue(e.target.value)} />
          </Field>
          <Field label="Recorrência" htmlFor="exp-recurrence">
            <Select id="exp-recurrence" value={expRecurrence} onChange={(e) => setExpRecurrence(e.target.value)}>
              {EXPENSE_RECURRENCE_OPTIONS.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <div className="sm:col-span-2">
            <Field label="Observações" htmlFor="exp-notes">
              <Textarea id="exp-notes" value={expNotes} onChange={(e) => setExpNotes(e.target.value)} rows={2} maxLength={500} />
            </Field>
          </div>
        </div>
      </Modal>

      <Modal
        open={payExpense !== null}
        onClose={() => setPayExpense(null)}
        title="Pagar despesa"
        description={payExpense ? `${payExpense.description} · ${formatBRL(payExpense.amount_cents)}` : undefined}
        size="sm"
        footer={
          <>
            <Button variant="secondary" onClick={() => setPayExpense(null)} disabled={payExpenseSaving}>
              Cancelar
            </Button>
            <Button loading={payExpenseSaving} onClick={() => void submitPayExpense()} disabled={!cashOpen}>
              Confirmar pagamento
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          {!cashOpen ? (
            <Callout tone="warning" title="Caixa fechado">
              Abra o caixa antes de pagar despesas.
            </Callout>
          ) : null}
          <Field label="Forma de pagamento" htmlFor="pay-expense-method">
            <Select id="pay-expense-method" value={payExpenseMethod} onChange={(e) => setPayExpenseMethod(e.target.value)}>
              <option value="">Selecione</option>
              {methods.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name}
                </option>
              ))}
            </Select>
          </Field>
          <p className="text-[12px] leading-relaxed text-muted">
            A despesa será marcada como paga e vinculada à sessão de caixa aberta. Pagamentos em dinheiro reduzem o valor esperado na
            gaveta.
          </p>
        </div>
      </Modal>

      <PdfArtifactModal artifact={pdfArtifact} title={pdfTitle} onClose={() => setPdfArtifact(null)} />
    </div>
  );
}

function cnTnum(extra: string): string {
  return `whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum font-medium ${extra}`;
}
