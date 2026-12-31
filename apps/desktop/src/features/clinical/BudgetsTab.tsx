import { useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  BadgeCheck,
  CheckCircle2,
  FileDown,
  History,
  Link2,
  Palette,
  Pencil,
  Plus,
  ReceiptText,
  RefreshCw,
  Send,
  Trash2,
  Undo2,
  XCircle,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  LoadingBlock,
  SectionCard,
  Select,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { PdfArtifactModal } from "../../components/PdfArtifactModal";
import { api, errorMessage } from "../../lib/ipc";
import {
  budgetDecisionLabel,
  budgetDecisionTone,
  budgetEventActionLabel,
  budgetStatusLabel,
  budgetStatusTone,
  EXECUTION_STATUS_OPTIONS,
  executionStatusLabel,
  executionStatusTone,
  formatDiscountSummary,
  odontogramConditionLabel,
} from "../../lib/clinical";
import {
  formatBpsPercent,
  formatBRL,
  formatDateBR,
  formatDateTimeBR,
} from "../../lib/format";
import { cn } from "../../lib/cn";
import type {
  Budget,
  BudgetItem,
  BudgetPlan,
  BudgetSummary,
  Dentist,
  Patient,
  PdfArtifact,
  PriceTableDetail,
  Procedure,
  Session,
} from "../../lib/types";
import {
  ApplyOdontogramModal,
  ApproveBudgetModal,
  BudgetFormModal,
  BudgetStatusModal,
  ConfirmModal,
  ItemFormModal,
  PlanFormModal,
  type StatusAction,
} from "./BudgetModals";
import { ToothMini } from "./ToothMini";

interface ConfirmState {
  kind: "plan" | "item";
  id: string;
  name: string;
}

function SummaryButton({
  summary,
  active,
  onClick,
}: {
  summary: BudgetSummary;
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={active ? "true" : undefined}
      className={cn(
        "w-full rounded-xl border px-3.5 py-3 text-left transition-colors",
        active
          ? "border-primary/45 bg-primary-50/60 shadow-[inset_3px_0_0_var(--primary)]"
          : "border-border bg-surface hover:bg-surface-2/70",
      )}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">{summary.code}</span>
        <Badge tone={budgetStatusTone(summary.status)}>{budgetStatusLabel(summary.status)}</Badge>
      </div>
      <div className="mt-1 truncate text-[13px] font-semibold text-ink">{summary.title}</div>
      <div className="mt-1 flex items-center justify-between gap-2 text-[11.5px] text-muted">
        <span>{summary.dentist_name}</span>
        <span className="font-semibold text-ink-soft tnum">{formatBRL(summary.total_cents)}</span>
      </div>
      <div className="mt-0.5 flex items-center justify-between gap-2 text-[11px] text-muted">
        <span>{summary.items_count} item(ns)</span>
        <span>
          {summary.valid_until ? `Validade ${formatDateBR(summary.valid_until)}` : "Sem validade"}
        </span>
      </div>
    </button>
  );
}

function PlanTotals({ plan }: { plan: BudgetPlan }) {
  return (
    <div className="grid gap-x-6 gap-y-1.5 rounded-xl border border-border bg-surface-2/40 px-3.5 py-3 text-[12px] sm:grid-cols-2 lg:grid-cols-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-muted">Subtotal dos itens</span>
        <span className="font-medium text-ink tnum">{formatBRL(plan.subtotal_cents)}</span>
      </div>
      <div className="flex items-center justify-between gap-2">
        <span className="text-muted">
          Desconto do plano{" "}
          <span className="text-[10.5px]">
            ({formatDiscountSummary(plan.discount_type, plan.discount_value, formatBpsPercent, formatBRL)})
          </span>
        </span>
        <span className="font-medium text-ink tnum">− {formatBRL(plan.discount_cents)}</span>
      </div>
      <div className="flex items-center justify-between gap-2">
        <span className="text-muted">Total do plano</span>
        <span className="font-medium text-ink tnum">{formatBRL(plan.total_cents)}</span>
      </div>
      <div className="flex items-center justify-between gap-2">
        <span className="text-muted">Desconto global do orçamento</span>
        <span className="font-medium text-ink tnum">− {formatBRL(plan.budget_discount_cents)}</span>
      </div>
      <div className="flex items-center justify-between gap-2">
        <span className="font-semibold text-ink">Total final</span>
        <span className="text-[14px] font-semibold text-primary-600 tnum">{formatBRL(plan.final_total_cents)}</span>
      </div>
      <div className="flex items-center justify-between gap-2">
        <span className="text-muted">Parcelamento</span>
        <span className="font-medium text-ink tnum">
          {plan.installment_count > 1
            ? plan.last_installment_cents !== plan.installment_value_cents
              ? `${plan.installment_count}x: 1ª de ${formatBRL(plan.installment_value_cents)} + ${
                  plan.installment_count - 1
                }x de ${formatBRL(plan.last_installment_cents)}`
              : `${plan.installment_count}x de ${formatBRL(plan.installment_value_cents)}`
            : `À vista ${formatBRL(plan.final_total_cents)}`}
        </span>
      </div>
    </div>
  );
}

export function BudgetsTab({
  patient,
  session,
  onOdontogramChanged,
  requestedAction,
  onCustomizeArt,
}: {
  patient: Patient;
  session: Session;
  /** Chamado após aplicar um item aprovado no odontograma, para outras abas recarregarem. */
  onOdontogramChanged?: () => void;
  /** Atalho do cabeçalho clínico: abre o formulário de novo orçamento. */
  requestedAction?: { nonce: number } | null;
  /** Atalho para Configurações → Artes & Modelos de PDF. */
  onCustomizeArt?: () => void;
}) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canManagePerm = perms.includes("budgets.manage");
  const canApprovePerm = perms.includes("budgets.approve");
  const canOdontogramPerm = perms.includes("odontogram.manage");
  const defaultDentistId = session.user?.dentist_id ?? "";

  const [summaries, setSummaries] = useState<BudgetSummary[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const listReqRef = useRef(0);

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<Budget | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const detailReqRef = useRef(0);

  const [dentists, setDentists] = useState<Dentist[]>([]);
  const [procedures, setProcedures] = useState<Procedure[]>([]);
  const [priceTable, setPriceTable] = useState<PriceTableDetail | null>(null);

  const [budgetForm, setBudgetForm] = useState<{ budget: Budget | null } | null>(null);
  const [planModal, setPlanModal] = useState<{ plan: BudgetPlan | null } | null>(null);
  const [itemModal, setItemModal] = useState<{ plan: BudgetPlan; item: BudgetItem | null } | null>(null);
  const [approveOpen, setApproveOpen] = useState(false);
  const [applyItem, setApplyItem] = useState<BudgetItem | null>(null);
  const [statusAction, setStatusAction] = useState<StatusAction | null>(null);
  const [confirm, setConfirm] = useState<ConfirmState | null>(null);
  const [pdfArtifact, setPdfArtifact] = useState<PdfArtifact | null>(null);
  const [pdfBusy, setPdfBusy] = useState(false);

  const handleBudgetPdf = useCallback(
    async (budgetId: string) => {
      setPdfBusy(true);
      try {
        const artifact = await api.budgetPdf(budgetId);
        setPdfArtifact(artifact);
      } catch (err) {
        toast.error(errorMessage(err));
      } finally {
        setPdfBusy(false);
      }
    },
    [toast],
  );
  const [confirmLoading, setConfirmLoading] = useState(false);
  const [executionUpdating, setExecutionUpdating] = useState<string | null>(null);

  useEffect(() => {
    if (!requestedAction || !canManagePerm || !patient.active) return;
    setBudgetForm({ budget: null });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestedAction?.nonce]);

  // ---- Carregamentos ----

  const fetchSummaries = useCallback(async (): Promise<BudgetSummary[] | null> => {
    const reqId = ++listReqRef.current;
    try {
      const res = await api.budgetsList({ patient_id: patient.id, status: null });
      if (reqId === listReqRef.current) {
        setSummaries(res);
        setError(null);
        return res;
      }
      return null;
    } catch (err) {
      if (reqId === listReqRef.current) setError(errorMessage(err));
      return null;
    }
  }, [patient.id]);

  const refreshSummaries = useCallback(async () => {
    await fetchSummaries();
  }, [fetchSummaries]);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      setLoading(true);
      setError(null);
      const res = await fetchSummaries();
      if (cancelled) return;
      setSelectedId((prev) => {
        if (prev && res && res.some((b) => b.id === prev)) return prev;
        return res && res.length > 0 ? res[0].id : null;
      });
      setLoading(false);
    })();
    return () => {
      cancelled = true;
    };
  }, [fetchSummaries, reloadKey]);

  // Troca de paciente: limpa seleção e formulários.
  useEffect(() => {
    setSelectedId(null);
    setDetail(null);
    setDetailError(null);
    setSummaries(null);
    setBudgetForm(null);
    setPlanModal(null);
    setItemModal(null);
    setApproveOpen(false);
    setApplyItem(null);
    setStatusAction(null);
    setConfirm(null);
    setPriceTable(null);
  }, [patient.id]);

  const loadDetail = useCallback(async (id: string) => {
    const reqId = ++detailReqRef.current;
    setDetailLoading(true);
    setDetailError(null);
    try {
      const res = await api.budgetGet(id);
      if (reqId === detailReqRef.current) setDetail(res);
    } catch (err) {
      if (reqId === detailReqRef.current) {
        setDetail(null);
        setDetailError(errorMessage(err));
      }
    } finally {
      if (reqId === detailReqRef.current) setDetailLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!selectedId) {
      setDetail(null);
      return;
    }
    setBudgetForm(null);
    setPlanModal(null);
    setItemModal(null);
    setApproveOpen(false);
    setApplyItem(null);
    setStatusAction(null);
    setConfirm(null);
    void loadDetail(selectedId);
  }, [selectedId, loadDetail]);

  // Tabela de preços do orçamento selecionado (referência para cadastro de itens).
  useEffect(() => {
    const tableId = detail?.price_table_id;
    if (!tableId) {
      setPriceTable(null);
      return;
    }
    let cancelled = false;
    api
      .priceTableGet(tableId)
      .then((res) => {
        if (!cancelled) setPriceTable(res);
      })
      .catch(() => {
        if (!cancelled) setPriceTable(null);
      });
    return () => {
      cancelled = true;
    };
  }, [detail?.price_table_id]);

  useEffect(() => {
    if (!canManagePerm) return;
    let cancelled = false;
    Promise.allSettled([api.dentistsList(), api.proceduresList(false)]).then(([dRes, pRes]) => {
      if (cancelled) return;
      // Uma falha não bloqueia a outra lista (os erros reais aparecem ao salvar).
      if (dRes.status === "fulfilled") setDentists(dRes.value);
      if (pRes.status === "fulfilled") setProcedures(pRes.value);
    });
    return () => {
      cancelled = true;
    };
  }, [canManagePerm]);

  // ---- Atualizações ----

  const handleBudgetSaved = useCallback(
    (updated: Budget, message: string) => {
      setDetail(updated);
      setSelectedId(updated.id);
      setBudgetForm(null);
      setPlanModal(null);
      setItemModal(null);
      setApproveOpen(false);
      setApplyItem(null);
      setStatusAction(null);
      setConfirm(null);
      toast.success(message);
      void refreshSummaries();
    },
    [refreshSummaries, toast],
  );

  const handleExecutionChange = async (item: BudgetItem, status: string) => {
    if (!detail) return;
    const targetId = detail.id;
    const reqId = detailReqRef.current;
    setExecutionUpdating(item.id);
    try {
      const updated = await api.budgetItemSetExecution({ item_id: item.id, status });
      // Só aplica o retorno se o mesmo orçamento continuar selecionado.
      if (detailReqRef.current === reqId && updated.id === targetId) {
        setDetail((prev) => (prev && prev.id === targetId ? updated : prev));
      }
      toast.success(`Execução de “${item.procedure_name}” atualizada para ${executionStatusLabel(status)}.`);
      void refreshSummaries();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setExecutionUpdating(null);
    }
  };

  const handleConfirmRemove = async () => {
    if (!confirm || !detail) return;
    setConfirmLoading(true);
    try {
      const updated =
        confirm.kind === "plan"
          ? await api.budgetPlanRemove(detail.id, confirm.id)
          : await api.budgetItemRemove(detail.id, confirm.id);
      handleBudgetSaved(
        updated,
        confirm.kind === "plan" ? `Plano “${confirm.name}” removido.` : `Item “${confirm.name}” removido.`,
      );
    } catch (err) {
      toast.error(errorMessage(err));
      setConfirm(null);
    } finally {
      setConfirmLoading(false);
    }
  };

  const handleOdontogramApplied = async () => {
    const itemName = applyItem?.procedure_name ?? "Item";
    setApplyItem(null);
    toast.success(`“${itemName}” aplicado no odontograma.`);
    onOdontogramChanged?.();
    if (detail) {
      // Recarrega pelo mesmo caminho protegido de corrida (ignora resposta obsoleta se o
      // orçamento/paciente selecionado mudou enquanto a chamada estava em andamento).
      await loadDetail(detail.id);
      void refreshSummaries();
    }
  };

  // ---- Render ----

  const summariesList = summaries ?? [];
  const displayed = detail && detail.id === selectedId ? detail : null;
  const validUntil = displayed?.valid_until ? formatDateBR(displayed.valid_until) : "Sem validade";

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<ReceiptText className="size-[18px]" aria-hidden="true" />}
        title="Orçamentos"
        subtitle="Planos alternativos, descontos, parcelamento, aprovação item a item e vínculo com o odontograma"
        tone="accent"
        actions={
          <>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setReloadKey((k) => k + 1)}
              loading={loading && summaries !== null}
            >
              {!(loading && summaries !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManagePerm ? (
              <Button size="sm" onClick={() => setBudgetForm({ budget: null })} disabled={!patient.active}>
                <Plus className="size-3.5" aria-hidden="true" />
                Novo orçamento
              </Button>
            ) : null}
          </>
        }
      >
        {canManagePerm && !patient.active ? (
          <Callout tone="warning" className="mb-4" title="Paciente arquivado">
            Novos orçamentos estão bloqueados enquanto o paciente estiver arquivado. Orçamentos existentes permanecem
            consultáveis.
          </Callout>
        ) : null}
        {!canManagePerm ? (
          <p className="mb-4 text-[12px] text-muted">
            Seu perfil possui acesso somente para visualização dos orçamentos.
          </p>
        ) : null}

        {error ? (
          <Callout tone="danger" title="Falha ao carregar os orçamentos">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{error}</span>
              <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
                Tentar novamente
              </Button>
            </div>
          </Callout>
        ) : loading && summaries === null ? (
          <LoadingBlock label="Carregando orçamentos..." />
        ) : summariesList.length === 0 ? (
          <EmptyState
            icon={<ReceiptText className="size-5" aria-hidden="true" />}
            title="Nenhum orçamento para este paciente"
            description={
              canManagePerm
                ? "Crie um orçamento com planos alternativos, adicione procedimentos com preços da tabela do paciente e envie para aprovação."
                : "Ainda não há orçamentos registrados para este paciente."
            }
            action={
              canManagePerm && patient.active ? (
                <Button size="sm" onClick={() => setBudgetForm({ budget: null })}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Novo orçamento
                </Button>
              ) : undefined
            }
          />
        ) : (
          <div className="grid gap-5 lg:grid-cols-[270px_1fr]">
            {/* Lista de orçamentos do paciente */}
            <div className="space-y-2 lg:max-h-[760px] lg:overflow-y-auto lg:pr-1">
              {summariesList.map((s) => (
                <SummaryButton key={s.id} summary={s} active={s.id === selectedId} onClick={() => setSelectedId(s.id)} />
              ))}
            </div>

            {/* Detalhe do orçamento selecionado */}
            <div className="min-w-0">
              {detailError ? (
                <Callout tone="danger" title="Falha ao carregar o orçamento">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <span>{detailError}</span>
                    {selectedId ? (
                      <Button variant="secondary" size="sm" onClick={() => void loadDetail(selectedId)}>
                        Tentar novamente
                      </Button>
                    ) : null}
                  </div>
                </Callout>
              ) : (detailLoading || (selectedId !== null && !detailError)) && !displayed ? (
                <LoadingBlock label="Carregando orçamento..." />
              ) : !displayed ? (
                <EmptyState
                  icon={<ReceiptText className="size-5" aria-hidden="true" />}
                  title="Selecione um orçamento"
                  description="Escolha um orçamento na lista ao lado para visualizar planos, itens e histórico."
                />
              ) : (
                <div className="space-y-4">
                  {/* Cabeçalho e ações */}
                  <div className="rounded-2xl border border-border bg-surface p-4">
                    <div className="flex flex-wrap items-start justify-between gap-3">
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="rounded-md bg-surface-2 px-2 py-0.5 font-mono text-[11px] font-semibold text-ink-soft">
                            {displayed.code}
                          </span>
                          <Badge tone={budgetStatusTone(displayed.status)}>{budgetStatusLabel(displayed.status)}</Badge>
                          {displayed.approved_plan_id ? (
                            <Badge tone="success">
                              <BadgeCheck className="size-3" aria-hidden="true" />
                              Plano aprovado:{" "}
                              {displayed.plans.find((p) => p.id === displayed.approved_plan_id)?.name ?? "—"}
                            </Badge>
                          ) : null}
                        </div>
                        <h3 className="mt-1.5 text-[16px] font-semibold text-ink">{displayed.title}</h3>
                        <p className="mt-0.5 flex flex-wrap gap-x-4 gap-y-0.5 text-[11.5px] text-muted">
                          <span>Paciente: {displayed.patient_name}</span>
                          <span>Dentista: {displayed.dentist_name}</span>
                          <span>Tabela: {displayed.price_table_name}</span>
                          <span>Validade: {validUntil}</span>
                        </p>
                      </div>
                    </div>

                    <div className="mt-3 flex flex-wrap items-center gap-2">
                      {displayed.can_edit ? (
                        <>
                          <Button variant="secondary" size="sm" onClick={() => setBudgetForm({ budget: displayed })}>
                            <Pencil className="size-3.5" aria-hidden="true" />
                            Editar dados
                          </Button>
                          <Button variant="secondary" size="sm" onClick={() => setPlanModal({ plan: null })}>
                            <Plus className="size-3.5" aria-hidden="true" />
                            Adicionar plano
                          </Button>
                        </>
                      ) : null}
                      {canManagePerm && displayed.status === "RASCUNHO" ? (
                        <Button
                          size="sm"
                          onClick={() =>
                            setStatusAction({
                              budgetId: displayed.id,
                              status: "ENVIADO",
                              title: `Enviar orçamento ${displayed.code}`,
                              description:
                                "Após o envio, o orçamento fica em modo somente leitura até ser aprovado ou reaberto como rascunho.",
                              confirmLabel: "Enviar para aprovação",
                            })
                          }
                        >
                          <Send className="size-3.5" aria-hidden="true" />
                          Enviar para aprovação
                        </Button>
                      ) : null}
                      {canManagePerm && displayed.status === "ENVIADO" ? (
                        <>
                          {displayed.can_approve && canApprovePerm ? (
                            <Button size="sm" onClick={() => setApproveOpen(true)}>
                              <CheckCircle2 className="size-3.5" aria-hidden="true" />
                              Aprovar orçamento
                            </Button>
                          ) : null}
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() =>
                              setStatusAction({
                                budgetId: displayed.id,
                                status: "RASCUNHO",
                                title: `Reabrir orçamento ${displayed.code}`,
                                description:
                                  "O orçamento volta para rascunho e pode ser editado novamente. A data de envio é limpa.",
                                confirmLabel: "Reabrir rascunho",
                              })
                            }
                          >
                            <Undo2 className="size-3.5" aria-hidden="true" />
                            Reabrir rascunho
                          </Button>
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() =>
                              setStatusAction({
                                budgetId: displayed.id,
                                status: "RECUSADO",
                                title: `Recusar orçamento ${displayed.code}`,
                                description: "O orçamento será marcado como recusado pelo paciente. Esta ação é final.",
                                confirmLabel: "Marcar recusado",
                                requireNotes: true,
                                danger: true,
                              })
                            }
                          >
                            <XCircle className="size-3.5" aria-hidden="true" />
                            Marcar recusado
                          </Button>
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() =>
                              setStatusAction({
                                budgetId: displayed.id,
                                status: "EXPIRADO",
                                title: `Marcar orçamento ${displayed.code} como expirado`,
                                description: "Use quando a validade da proposta passar sem manifestação do paciente. Esta ação é final.",
                                confirmLabel: "Marcar expirado",
                              })
                            }
                          >
                            Marcar expirado
                          </Button>
                        </>
                      ) : null}
                      <Button
                        variant="secondary"
                        size="sm"
                        loading={pdfBusy}
                        disabled={pdfBusy}
                        onClick={() => void handleBudgetPdf(displayed.id)}
                        title="Gerar PDF do orçamento com a arte ativa da clínica"
                      >
                        {!pdfBusy ? <FileDown className="size-3.5" aria-hidden="true" /> : null}
                        Gerar PDF
                      </Button>
                      {onCustomizeArt ? (
                        <Button variant="ghost" size="sm" onClick={onCustomizeArt} title="Abrir Configurações → Artes & Modelos de PDF">
                          <Palette className="size-3.5" aria-hidden="true" />
                          Personalizar arte
                        </Button>
                      ) : null}
                    </div>

                    {!displayed.can_edit ? (
                      <Callout tone="neutral" className="mt-3 py-2.5">
                        {displayed.status === "RASCUNHO"
                          ? "Somente leitura: seu perfil não permite editar orçamentos."
                          : displayed.status === "ENVIADO"
                            ? "Orçamento enviado ao paciente: somente leitura até a aprovação ou reabertura."
                            : displayed.status === "APROVADO_TOTAL" || displayed.status === "APROVADO_PARCIAL"
                              ? "Orçamento aprovado: os itens aprovados podem ter execução registrada e ser aplicados no odontograma."
                              : "Orçamento finalizado: somente leitura."}
                      </Callout>
                    ) : null}

                    <div className="mt-3 grid gap-2 border-t border-border pt-3 text-[12px] sm:grid-cols-3">
                      <div>
                        <span className="text-muted">Desconto global: </span>
                        <span className="font-medium text-ink">
                          {formatDiscountSummary(
                            displayed.global_discount_type,
                            displayed.global_discount_value,
                            formatBpsPercent,
                            formatBRL,
                          )}
                        </span>
                      </div>
                      <div className="sm:col-span-2">
                        <span className="text-muted">Observações: </span>
                        <span className="text-ink-soft">{displayed.notes || "—"}</span>
                      </div>
                    </div>

                    {displayed.status === "APROVADO_TOTAL" || displayed.status === "APROVADO_PARCIAL" ? (
                      <Callout
                        tone="success"
                        className="mt-3"
                        icon={<CheckCircle2 className="size-4" aria-hidden="true" />}
                        title={
                          displayed.status === "APROVADO_TOTAL" ? "Aprovado integralmente" : "Aprovado parcialmente"
                        }
                      >
                        <div className="flex flex-wrap gap-x-4 gap-y-1">
                          <span>
                            Itens aprovados: <strong>{displayed.approved_items_count}</strong>
                          </span>
                          <span>
                            Total aprovado: <strong>{formatBRL(displayed.approved_total_cents)}</strong>
                          </span>
                          <span>
                            Aprovado em {formatDateTimeBR(displayed.approved_at)}
                            {displayed.approved_by_name ? ` por ${displayed.approved_by_name}` : ""}
                          </span>
                        </div>
                        {displayed.decision_notes ? (
                          <p className="mt-1">Observações: {displayed.decision_notes}</p>
                        ) : null}
                      </Callout>
                    ) : null}
                  </div>

                  {/* Planos */}
                  {displayed.plans.length === 0 ? (
                    <EmptyState
                      icon={<ReceiptText className="size-5" aria-hidden="true" />}
                      title="Nenhum plano cadastrado"
                      description={
                        displayed.can_manage
                          ? "Adicione um plano (ex.: Plano A) e em seguida inclua os procedimentos com dente e faces."
                          : "Este orçamento ainda não possui planos."
                      }
                      action={
                        displayed.can_manage ? (
                          <Button size="sm" onClick={() => setPlanModal({ plan: null })}>
                            <Plus className="size-3.5" aria-hidden="true" />
                            Adicionar plano
                          </Button>
                        ) : undefined
                      }
                    />
                  ) : (
                    <div className="space-y-4">
                      {displayed.plans.map((plan) => {
                        const editable = displayed.can_manage;
                        const isApprovedBudget =
                          displayed.status === "APROVADO_TOTAL" || displayed.status === "APROVADO_PARCIAL";
                        return (
                          <div
                            key={plan.id}
                            className={cn(
                              "rounded-2xl border bg-surface p-4",
                              plan.is_selected ? "border-primary/35" : "border-border",
                            )}
                          >
                            <div className="flex flex-wrap items-start justify-between gap-3">
                              <div className="min-w-0">
                                <div className="flex flex-wrap items-center gap-2">
                                  <h4 className="text-[14px] font-semibold text-ink">{plan.name}</h4>
                                  {plan.is_selected ? <Badge tone="primary">Plano selecionado</Badge> : null}
                                  <Badge tone="neutral">{plan.items_count} item(ns)</Badge>
                                  {plan.is_selected && displayed.approved_plan_id === plan.id ? (
                                    <Badge tone="success">Aprovado</Badge>
                                  ) : null}
                                </div>
                              </div>
                              <div className="flex flex-wrap items-center gap-1.5">
                                {editable && !plan.is_selected ? (
                                  <Button
                                    variant="ghost"
                                    size="sm"
                                    onClick={async () => {
                                      try {
                                        const updated = await api.budgetPlanSelect(displayed.id, plan.id);
                                        handleBudgetSaved(updated, `Plano “${plan.name}” selecionado.`);
                                      } catch (err) {
                                        toast.error(errorMessage(err));
                                      }
                                    }}
                                  >
                                    Selecionar
                                  </Button>
                                ) : null}
                                {editable ? (
                                  <>
                                    <Button variant="ghost" size="sm" onClick={() => setPlanModal({ plan })}>
                                      <Pencil className="size-3.5" aria-hidden="true" />
                                      Editar plano
                                    </Button>
                                    <Button
                                      variant="ghost"
                                      size="sm"
                                      className="text-danger hover:bg-danger-50"
                                      onClick={() => setConfirm({ kind: "plan", id: plan.id, name: plan.name })}
                                    >
                                      <Trash2 className="size-3.5" aria-hidden="true" />
                                      Remover
                                    </Button>
                                    <Button variant="secondary" size="sm" onClick={() => setItemModal({ plan, item: null })}>
                                      <Plus className="size-3.5" aria-hidden="true" />
                                      Adicionar item
                                    </Button>
                                  </>
                                ) : null}
                              </div>
                            </div>

                            <div className="mt-3">
                              <PlanTotals plan={plan} />
                            </div>

                            {plan.items.length === 0 ? (
                              <p className="mt-3 rounded-xl border border-dashed border-border-strong px-3.5 py-3 text-[12.5px] text-muted">
                                Nenhum item neste plano ainda.
                              </p>
                            ) : (
                              <div className="mt-3 overflow-x-auto rounded-xl border border-border">
                                <table className="w-full min-w-[860px] border-collapse text-left">
                                  <thead>
                                    <tr className="border-b border-border bg-surface-2/80 text-[10.5px] font-semibold uppercase tracking-[0.08em] text-muted">
                                      <th className="px-3 py-2">Procedimento</th>
                                      <th className="px-3 py-2">Dente / faces</th>
                                      <th className="px-3 py-2">Dentista</th>
                                      <th className="px-3 py-2 text-right">Unitário</th>
                                      <th className="px-3 py-2 text-right">Desconto</th>
                                      <th className="px-3 py-2 text-right">Líquido</th>
                                      <th className="px-3 py-2">Aprovação</th>
                                      <th className="px-3 py-2">Execução</th>
                                      <th className="px-3 py-2 text-right">Ações</th>
                                    </tr>
                                  </thead>
                                  <tbody className="divide-y divide-border">
                                    {plan.items.map((item) => {
                                      const executionFinal =
                                        item.execution_status === "COMPLETED" || item.execution_status === "CANCELLED";
                                      const canApply =
                                        displayed.can_odontogram &&
                                        canOdontogramPerm &&
                                        item.approval_status === "APPROVED";
                                      return (
                                        <tr key={item.id} className="align-top text-[12.5px]">
                                          <td className="px-3 py-2.5">
                                            <div className="font-semibold text-ink">{item.procedure_name}</div>
                                            <div className="mt-0.5 text-[11px] text-muted">
                                              {item.procedure_code ? `${item.procedure_code} · ` : ""}
                                              Lab: {formatBRL(item.lab_cost_cents)}
                                            </div>
                                            {item.notes ? (
                                              <div className="mt-1 max-w-[220px] whitespace-pre-wrap text-[11px] text-muted">
                                                {item.notes}
                                              </div>
                                            ) : null}
                                            {item.odontogram_entry_id ? (
                                              <span className="mt-1 inline-flex items-center gap-1 rounded-full border border-primary/20 bg-primary-50 px-2 py-0.5 text-[10.5px] font-medium text-primary-600">
                                                <Link2 className="size-3" aria-hidden="true" />
                                                Odontograma:{" "}
                                                {item.odontogram_condition
                                                  ? odontogramConditionLabel(item.odontogram_condition)
                                                  : "vinculado"}
                                              </span>
                                            ) : null}
                                          </td>
                                          <td className="px-3 py-2.5 text-ink-soft">
                                            {item.tooth_code ? (
                                              <span className="flex items-center gap-2">
                                                <ToothMini
                                                  toothCode={item.tooth_code}
                                                  surfaces={item.surfaces}
                                                  className="h-7"
                                                />
                                                <span>{item.tooth_scope ?? `Dente ${item.tooth_code}`}</span>
                                              </span>
                                            ) : (
                                              <span className="text-muted">—</span>
                                            )}
                                          </td>
                                          <td className="px-3 py-2.5 text-ink-soft">{item.dentist_name ?? "—"}</td>
                                          <td className="px-3 py-2.5 text-right text-ink-soft tnum">
                                            {formatBRL(item.unit_price_cents)}
                                          </td>
                                          <td className="px-3 py-2.5 text-right text-ink-soft tnum">
                                            {item.discount_cents > 0 ? `− ${formatBRL(item.discount_cents)}` : "—"}
                                          </td>
                                          <td className="px-3 py-2.5 text-right font-semibold text-ink tnum">
                                            {formatBRL(item.net_cents)}
                                          </td>
                                          <td className="px-3 py-2.5">
                                            <Badge tone={budgetDecisionTone(item.approval_status)}>
                                              {budgetDecisionLabel(item.approval_status)}
                                            </Badge>
                                          </td>
                                          <td className="px-3 py-2.5">
                                            {isApprovedBudget &&
                                            item.approval_status === "APPROVED" &&
                                            canManagePerm &&
                                            !executionFinal ? (
                                              <Select
                                                value={item.execution_status}
                                                onChange={(e) => void handleExecutionChange(item, e.target.value)}
                                                disabled={executionUpdating === item.id}
                                                aria-label={`Status de execução de ${item.procedure_name}`}
                                                className="h-8 min-w-[130px] px-2.5 text-[12px]"
                                              >
                                                {EXECUTION_STATUS_OPTIONS.map((o) => (
                                                  <option key={o.id} value={o.id}>
                                                    {o.label}
                                                  </option>
                                                ))}
                                              </Select>
                                            ) : (
                                              <Badge tone={executionStatusTone(item.execution_status)}>
                                                {executionStatusLabel(item.execution_status)}
                                              </Badge>
                                            )}
                                          </td>
                                          <td className="px-3 py-2.5">
                                            <div className="flex flex-wrap items-center justify-end gap-1.5">
                                              {canApply ? (
                                                <Button
                                                  variant="secondary"
                                                  size="sm"
                                                  onClick={() => setApplyItem(item)}
                                                  title={
                                                    item.tooth_code
                                                      ? "Criar registros no odontograma para este item aprovado"
                                                      : "Este item não indica um dente"
                                                  }
                                                >
                                                  <Activity className="size-3.5" aria-hidden="true" />
                                                  {item.odontogram_entry_id ? "Reaplicar" : "Aplicar"}
                                                </Button>
                                              ) : null}
                                              {displayed.can_manage ? (
                                                <>
                                                  <Button
                                                    variant="ghost"
                                                    size="sm"
                                                    onClick={() => setItemModal({ plan, item })}
                                                    aria-label={`Editar ${item.procedure_name}`}
                                                    title="Editar item"
                                                  >
                                                    <Pencil className="size-3.5" aria-hidden="true" />
                                                  </Button>
                                                  <Button
                                                    variant="ghost"
                                                    size="sm"
                                                    onClick={() =>
                                                      setConfirm({ kind: "item", id: item.id, name: item.procedure_name })
                                                    }
                                                    aria-label={`Remover ${item.procedure_name}`}
                                                    title="Remover item"
                                                    className="text-danger hover:bg-danger-50"
                                                  >
                                                    <Trash2 className="size-3.5" aria-hidden="true" />
                                                  </Button>
                                                </>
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
                        );
                      })}
                    </div>
                  )}

                  {/* Histórico */}
                  {displayed.history.length > 0 ? (
                    <details className="rounded-2xl border border-border bg-surface px-4 py-3">
                      <summary className="flex cursor-pointer items-center gap-2 text-[13px] font-semibold text-ink">
                        <History className="size-4 text-muted" aria-hidden="true" />
                        Histórico do orçamento ({displayed.history.length})
                      </summary>
                      <ul className="mt-3 space-y-2">
                        {displayed.history.map((h) => (
                          <li key={h.id} className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5 border-l-2 border-border pl-3 text-[12px]">
                            <span className="w-[120px] shrink-0 text-[11px] text-muted tnum">
                              {formatDateTimeBR(h.created_at)}
                            </span>
                            <span className="font-semibold text-ink">{budgetEventActionLabel(h.action)}</span>
                            <span className="text-ink-soft">{h.summary}</span>
                            {h.user_name ? <span className="text-[11px] text-muted">por {h.user_name}</span> : null}
                          </li>
                        ))}
                      </ul>
                    </details>
                  ) : null}
                </div>
              )}
            </div>
          </div>
        )}
      </SectionCard>

      <PdfArtifactModal
        artifact={pdfArtifact}
        title="PDF do orçamento"
        description="Orçamento e plano de tratamento gerados com a arte ativa, totais em centavos e miniaturas odontológicas."
        onClose={() => setPdfArtifact(null)}
      />

      {/* Modais */}
      <BudgetFormModal
        open={budgetForm !== null}
        budget={budgetForm?.budget ?? null}
        patient={patient}
        dentists={dentists}
        defaultDentistId={defaultDentistId}
        onClose={() => setBudgetForm(null)}
        onSaved={(updated) =>
          handleBudgetSaved(updated, budgetForm?.budget ? "Orçamento atualizado." : "Orçamento criado como rascunho.")
        }
      />

      {displayed ? (
        <>
          <PlanFormModal
            open={planModal !== null}
            budgetId={displayed.id}
            plan={planModal?.plan ?? null}
            onClose={() => setPlanModal(null)}
            onSaved={(updated) =>
              handleBudgetSaved(updated, planModal?.plan ? "Plano atualizado." : "Plano adicionado ao orçamento.")
            }
          />

          <ItemFormModal
            open={itemModal !== null}
            budget={displayed}
            plan={itemModal?.plan ?? displayed.plans[0] ?? null}
            item={itemModal?.item ?? null}
            procedures={procedures}
            dentists={dentists}
            priceTable={priceTable}
            onClose={() => setItemModal(null)}
            onSaved={(updated) =>
              handleBudgetSaved(updated, itemModal?.item ? "Item atualizado." : "Item adicionado ao plano.")
            }
          />

          <ApproveBudgetModal
            open={approveOpen}
            budget={displayed}
            onClose={() => setApproveOpen(false)}
            onSaved={(updated) =>
              handleBudgetSaved(
                updated,
                updated.status === "APROVADO_TOTAL"
                  ? "Orçamento aprovado integralmente."
                  : "Orçamento aprovado parcialmente.",
              )
            }
          />
        </>
      ) : null}

      <ApplyOdontogramModal
        open={applyItem !== null}
        item={applyItem}
        onClose={() => setApplyItem(null)}
        onApplied={() => void handleOdontogramApplied()}
      />

      <BudgetStatusModal
        action={statusAction}
        onClose={() => setStatusAction(null)}
        onSaved={(updated) => {
          const messages: Record<string, string> = {
            ENVIADO: "Orçamento enviado para aprovação.",
            RASCUNHO: "Orçamento reaberto como rascunho.",
            RECUSADO: "Orçamento marcado como recusado.",
            EXPIRADO: "Orçamento marcado como expirado.",
          };
          handleBudgetSaved(updated, messages[updated.status] ?? "Status do orçamento atualizado.");
        }}
      />

      <ConfirmModal
        open={confirm !== null}
        title={confirm?.kind === "plan" ? "Remover plano" : "Remover item"}
        description={
          confirm?.kind === "plan"
            ? `Remover o plano “${confirm?.name}” também exclui todos os itens dele. Deseja continuar?`
            : `Remover o item “${confirm?.name}” deste plano? Os totais serão recalculados pelo backend.`
        }
        confirmLabel="Remover"
        loading={confirmLoading}
        onClose={() => setConfirm(null)}
        onConfirm={() => void handleConfirmRemove()}
      />
    </div>
  );
}
