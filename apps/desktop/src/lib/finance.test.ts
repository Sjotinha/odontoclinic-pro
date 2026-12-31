import { describe, expect, it } from "vitest";
import {
  buildReceivableFilter,
  commissionStatusLabel,
  commissionStatusTone,
  expenseCategoryLabel,
  expenseStatusTone,
  feeLabel,
  movementQtyLabel,
  movementTypeLabel,
  receivableStatusLabel,
  receivableStatusTone,
  recurrenceLabel,
  seriesBarPercent,
  sumCents,
} from "./finance";

describe("auxiliares do financeiro (Fase 6)", () => {
  it("rótulos e tons de status de recebíveis, despesas e comissões", () => {
    expect(receivableStatusLabel("OVERDUE")).toBe("Vencido");
    expect(receivableStatusLabel("XYZ")).toBe("XYZ");
    expect(receivableStatusTone("PAID")).toBe("success");
    expect(receivableStatusTone("OVERDUE")).toBe("danger");
    expect(receivableStatusTone("PARTIAL")).toBe("primary");
    expect(receivableStatusTone("CANCELLED")).toBe("neutral");

    expect(expenseStatusTone("PAID")).toBe("success");
    expect(expenseStatusTone("PENDING", false)).toBe("warning");
    expect(expenseStatusTone("PENDING", true)).toBe("danger");
    expect(expenseCategoryLabel("LABORATORIO")).toBe("Laboratório");
    expect(recurrenceLabel("MONTHLY")).toBe("Mensal");
    expect(recurrenceLabel(null)).toBe("Não recorrente");

    expect(commissionStatusLabel("READY")).toBe("Disponível");
    expect(commissionStatusLabel("PAID")).toBe("Pago");
    expect(commissionStatusTone("READY")).toBe("primary");
    expect(commissionStatusTone("PAID")).toBe("success");
  });

  it("movimentações de estoque e quantidade assinada para exibição", () => {
    expect(movementTypeLabel("IN")).toBe("Entrada");
    expect(movementTypeLabel("EXPIRED")).toBe("Vencido/Perda");
    expect(movementQtyLabel("IN", 10)).toBe("+10");
    expect(movementQtyLabel("OUT", -18)).toBe("-18");
    expect(movementQtyLabel("ADJUST", 5)).toBe("+5");
    expect(movementQtyLabel("ADJUST", -1)).toBe("-1");
  });

  it("soma de exibição e filtro de recebíveis", () => {
    expect(sumCents([1000, 2500, 500])).toBe(4000);
    expect(sumCents([100, Number.NaN])).toBe(100);
    expect(sumCents([])).toBe(0);

    const filter = buildReceivableFilter({ patientId: "  abc ", status: "", fromDue: null });
    expect(filter).toEqual({ patient_id: "abc", budget_id: null, status: null, from_due: null, to_due: null });
    expect(buildReceivableFilter({ status: "OVERDUE" }).status).toBe("OVERDUE");
  });

  it("formatação de taxa e escala de barras do gráfico", () => {
    expect(feeLabel(0)).toBe("Sem taxa");
    expect(feeLabel(500)).toContain("5%");
    expect(seriesBarPercent(500, 1000)).toBe(50);
    expect(seriesBarPercent(0, 1000)).toBe(0);
    expect(seriesBarPercent(100, 0)).toBe(0);
    expect(seriesBarPercent(10, 1000)).toBe(4);
    expect(seriesBarPercent(-50, 1000)).toBe(0);
  });
});
