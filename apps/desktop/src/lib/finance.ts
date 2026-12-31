// Auxiliares de apresentação do financeiro, caixa, comissões e estoque (Fase 6).
// Nenhum cálculo financeiro é decidido aqui: o backend Rust é a fonte de verdade.

import { formatBpsPercent, formatBRL, formatDateBR } from "./format";
import type { Receivable, ReceivableFilter } from "./types";

export type FinanceTone = "neutral" | "primary" | "success" | "warning" | "danger" | "accent";

export const RECEIVABLE_STATUS_OPTIONS: { id: string; label: string }[] = [
  { id: "PENDING", label: "Pendente" },
  { id: "PARTIAL", label: "Parcial" },
  { id: "OVERDUE", label: "Vencido" },
  { id: "PAID", label: "Pago" },
  { id: "CANCELLED", label: "Cancelado" },
];

export function receivableStatusLabel(status: string): string {
  return RECEIVABLE_STATUS_OPTIONS.find((o) => o.id === status)?.label ?? status;
}

export function receivableStatusTone(status: string): FinanceTone {
  switch (status) {
    case "PAID":
      return "success";
    case "PARTIAL":
      return "primary";
    case "OVERDUE":
      return "danger";
    case "PENDING":
      return "warning";
    case "CANCELLED":
      return "neutral";
    default:
      return "neutral";
  }
}

export const EXPENSE_STATUS_OPTIONS: { id: string; label: string }[] = [
  { id: "PENDING", label: "Pendente" },
  { id: "PAID", label: "Paga" },
  { id: "CANCELLED", label: "Cancelada" },
];

export function expenseStatusLabel(status: string): string {
  return EXPENSE_STATUS_OPTIONS.find((o) => o.id === status)?.label ?? status;
}

export function expenseStatusTone(status: string, isOverdue = false): FinanceTone {
  if (status === "PAID") return "success";
  if (status === "CANCELLED") return "neutral";
  if (isOverdue) return "danger";
  return "warning";
}

export const EXPENSE_CATEGORY_OPTIONS: { id: string; label: string }[] = [
  { id: "ALUGUEL", label: "Aluguel" },
  { id: "SALARIOS", label: "Salários" },
  { id: "MATERIAIS", label: "Materiais" },
  { id: "LABORATORIO", label: "Laboratório" },
  { id: "MARKETING", label: "Marketing" },
  { id: "IMPOSTOS", label: "Impostos" },
  { id: "MANUTENCAO", label: "Manutenção" },
  { id: "EQUIPAMENTOS", label: "Equipamentos" },
  { id: "OUTROS", label: "Outros" },
];

export function expenseCategoryLabel(category: string): string {
  return EXPENSE_CATEGORY_OPTIONS.find((o) => o.id === category)?.label ?? category;
}

export const EXPENSE_RECURRENCE_OPTIONS: { id: string; label: string }[] = [
  { id: "NONE", label: "Não recorrente" },
  { id: "MONTHLY", label: "Mensal" },
  { id: "WEEKLY", label: "Semanal" },
  { id: "YEARLY", label: "Anual" },
];

export function recurrenceLabel(recurrence: string | null | undefined): string {
  return EXPENSE_RECURRENCE_OPTIONS.find((o) => o.id === recurrence)?.label ?? "Não recorrente";
}

export const COMMISSION_STATUS_OPTIONS: { id: string; label: string }[] = [
  { id: "READY", label: "Disponível" },
  { id: "PENDING", label: "Pendente" },
  { id: "PAID", label: "Pago" },
  { id: "CANCELLED", label: "Cancelado" },
];

export function commissionStatusLabel(status: string): string {
  switch (status) {
    case "READY":
      return "Disponível";
    case "PENDING":
      return "Pendente";
    case "PAID":
      return "Pago";
    case "CANCELLED":
      return "Cancelado";
    default:
      return status;
  }
}

export function commissionStatusTone(status: string): FinanceTone {
  switch (status) {
    case "READY":
      return "primary";
    case "PENDING":
      return "warning";
    case "PAID":
      return "success";
    case "CANCELLED":
      return "neutral";
    default:
      return "neutral";
  }
}

export const INVENTORY_MOVEMENT_OPTIONS: { id: string; label: string }[] = [
  { id: "IN", label: "Entrada" },
  { id: "OUT", label: "Saída" },
  { id: "ADJUST", label: "Ajuste" },
  { id: "EXPIRED", label: "Vencido/Perda" },
];

export function movementTypeLabel(type: string): string {
  return INVENTORY_MOVEMENT_OPTIONS.find((o) => o.id === type)?.label ?? type;
}

export function movementQtyLabel(type: string, qty: number): string {
  if (type === "IN" && qty > 0) return `+${qty}`;
  if (type === "ADJUST" && qty > 0) return `+${qty}`;
  return String(qty);
}

/** Soma de exibição (pré-visualização) de valores em centavos informados na tela. */
export function sumCents(values: number[]): number {
  return values.reduce((acc, value) => acc + (Number.isFinite(value) ? Math.round(value) : 0), 0);
}

/** Monta o filtro de recebíveis apenas com campos preenchidos. */
export function buildReceivableFilter(params: {
  patientId?: string | null;
  budgetId?: string | null;
  status?: string | null;
  fromDue?: string | null;
  toDue?: string | null;
}): ReceivableFilter {
  return {
    patient_id: params.patientId?.trim() || null,
    budget_id: params.budgetId?.trim() || null,
    status: params.status?.trim() || null,
    from_due: params.fromDue?.trim() || null,
    to_due: params.toDue?.trim() || null,
  };
}

/** Texto acessível para linha de recebível (parcela, vencimento, saldo). */
export function receivableLine(r: Receivable): string {
  const parcela = r.total_installments > 1 ? `Parcela ${r.installment_number}/${r.total_installments} · ` : "";
  const venc = `Vence ${formatDateBR(r.due_date)}`;
  const valor = `${formatBRL(r.amount_cents)} · em aberto ${formatBRL(r.outstanding_cents)}`;
  return `${parcela}${venc} · ${valor}`;
}

/** Resumo textual da taxa percentual da forma de pagamento. */
export function feeLabel(bps: number): string {
  if (!bps) return "Sem taxa";
  return `Taxa ${formatBpsPercent(bps)}`;
}

/** Classe Tailwind de barra para o gráfico mensal (recebido x despesas). */
export function seriesBarPercent(value: number, max: number): number {
  if (!Number.isFinite(value) || !Number.isFinite(max) || max <= 0 || value <= 0) return 0;
  return Math.max(4, Math.min(100, Math.round((value / max) * 100)));
}
