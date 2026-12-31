import { describe, expect, it } from "vitest";
import {
  addDays,
  addMonthsClamped,
  appointmentSpan,
  appointmentsOnDate,
  blockSpanOnDate,
  blocksForColumn,
  buildWhatsappMessage,
  dateLongLabel,
  diffDays,
  formatDateDisplay,
  formatHHMM,
  gridRange,
  isoToSP,
  layoutLanes,
  monthGrid,
  monthLabel,
  parseHHMM,
  parseISODate,
  shiftDate,
  snapMinutes,
  spNow,
  startOfWeek,
  statusActions,
  statusBusy,
  statusFinal,
  statusLabel,
  statusTone,
  suggestedStartMinutes,
  viewRange,
  weekDates,
  weekRangeLabel,
  weekdayOf,
} from "./agenda";
import type { Appointment, ClinicAgenda, ScheduleBlock } from "./types";

const AGENDA: ClinicAgenda = {
  day_start: "08:00",
  day_end: "18:00",
  slot_minutes: 30,
  work_days: [1, 2, 3, 4, 5],
  break_start: "12:00",
  break_end: "13:00",
};

function appt(partial: Partial<Appointment> & { start_at: string }): Appointment {
  return {
    id: partial.id ?? "a1",
    patient_id: "p1",
    patient_name: "Ana Paula Souza",
    patient_whatsapp: "(11) 98765-4321",
    patient_phone: null,
    patient_alert_count: 0,
    patient_critical_alerts: 0,
    dentist_id: "d1",
    dentist_name: "Dra. Beatriz",
    dentist_color: "#2563EB",
    chair_id: "c1",
    chair_name: "Consultório 1",
    chair_color: "#2563EB",
    procedure_id: null,
    procedure_label: "Limpeza",
    duration_min: 30,
    status: "AGENDADO",
    fit_in: false,
    notes: null,
    cancel_reason: null,
    has_conflict: false,
    created_at: "2026-12-30T12:00:00Z",
    updated_at: "2026-12-30T12:00:00Z",
    ...partial,
    end_at: partial.end_at ?? "2026-12-30T13:30:00Z",
  };
}

function block(partial: Partial<ScheduleBlock> & { start_at: string; end_at: string }): ScheduleBlock {
  return {
    id: partial.id ?? "b1",
    dentist_id: null,
    dentist_name: null,
    chair_id: null,
    chair_name: null,
    title: "Bloqueio",
    start_date: "2026-12-30",
    start_time: "14:00",
    end_date: "2026-12-30",
    end_time: "15:00",
    recurrence: "NONE",
    notes: null,
    created_at: "2026-12-30T12:00:00Z",
    updated_at: "2026-12-30T12:00:00Z",
    ...partial,
  };
}

describe("datas civis", () => {
  it("valida datas ISO reais", () => {
    expect(parseISODate("2026-12-30")).toEqual({ y: 2026, m: 12, d: 30 });
    expect(parseISODate("2026-02-30")).toBeNull();
    expect(parseISODate("2026-13-01")).toBeNull();
    expect(parseISODate("30/12/2026")).toBeNull();
    expect(parseISODate("2024-02-29")).toEqual({ y: 2024, m: 2, d: 29 });
    expect(parseISODate("2026-02-29")).toBeNull();
  });

  it("calcula dia da semana, soma e diferença de dias", () => {
    // 30/12/2026 é uma quarta-feira.
    expect(weekdayOf("2026-12-30")).toBe(3);
    expect(weekdayOf("2026-12-27")).toBe(0);
    expect(weekdayOf("2027-01-02")).toBe(6);
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
    expect(addDays("2024-03-01", -1)).toBe("2024-02-29");
    expect(diffDays("2027-01-02", "2026-12-30")).toBe(3);
    expect(addMonthsClamped("2026-01-31", 1)).toBe("2026-02-28");
    expect(addMonthsClamped("2026-12-15", 1)).toBe("2027-01-15");
    expect(addMonthsClamped("2026-01-15", -1)).toBe("2025-12-15");
  });

  it("monta semana (segunda a domingo) e grade do mês", () => {
    const monday = startOfWeek("2026-12-30");
    expect(monday).toBe("2026-12-28");
    // Domingo pertence à semana que começou na segunda anterior.
    expect(startOfWeek("2026-12-27")).toBe("2026-12-21");
    expect(weekDates("2026-12-30")).toEqual([
      "2026-12-28",
      "2026-12-29",
      "2026-12-30",
      "2026-12-31",
      "2027-01-01",
      "2027-01-02",
      "2027-01-03",
    ]);
    const grid = monthGrid("2026-12-30");
    expect(grid).toHaveLength(42);
    expect(grid[0]).toBe("2026-11-30");
    expect(grid).toContain("2026-12-31");
    expect(grid[41]).toBe("2027-01-10");
    // Mês que começa na segunda não precisa de dias do mês anterior.
    expect(monthGrid("2026-06-10")[0]).toBe("2026-06-01");
  });

  it("formata rótulos em português", () => {
    expect(formatDateDisplay("2026-12-30")).toBe("30/12/2026");
    expect(formatDateDisplay("inválida")).toBe("—");
    expect(dateLongLabel("2026-12-30")).toBe("Quarta-feira, 30 de dezembro de 2026");
    expect(dateLongLabel("2026-12-27")).toBe("Domingo, 27 de dezembro de 2026");
    expect(dateLongLabel("2027-01-02")).toBe("Sábado, 2 de janeiro de 2027");
    expect(monthLabel("2026-12-30")).toBe("Dezembro de 2026");
    expect(weekRangeLabel("2026-12-28", "2027-01-03")).toBe("28 dez 2026 – 3 jan 2027");
    expect(weekRangeLabel("2026-12-28", "2026-12-31")).toBe("28–31 de dez de 2026");
    expect(weekRangeLabel("2026-11-30", "2026-12-06")).toBe("30 nov – 6 dez de 2026");
  });
});

describe("horários e snap", () => {
  it("interpreta e formata HH:MM", () => {
    expect(parseHHMM("08:00")).toBe(480);
    expect(parseHHMM("18:30")).toBe(1110);
    expect(parseHHMM("8:00")).toBe(480);
    expect(parseHHMM("24:00")).toBeNull();
    expect(parseHHMM("12:60")).toBeNull();
    expect(parseHHMM("")).toBeNull();
    expect(formatHHMM(480)).toBe("08:00");
    expect(formatHHMM(1110)).toBe("18:30");
    expect(formatHHMM(1440)).toBe("23:59");
    expect(formatHHMM(-10)).toBe("00:00");
  });

  it("arredonda para o passo de 5 minutos", () => {
    expect(snapMinutes(602)).toBe(600);
    expect(snapMinutes(603)).toBe(605);
    expect(snapMinutes(617, 15)).toBe(615);
    expect(snapMinutes(-3)).toBe(-5);
  });
});

describe("conversão America/Sao_Paulo", () => {
  it("converte UTC para data/hora local", () => {
    expect(isoToSP("2026-12-30T13:00:00Z")).toEqual({ date: "2026-12-30", minutes: 600, time: "10:00" });
    // 02:00 UTC do dia 31 ainda é 23:00 do dia 30 em São Paulo.
    expect(isoToSP("2026-12-31T02:00:00Z")).toEqual({ date: "2026-12-30", minutes: 1380, time: "23:00" });
    expect(isoToSP("2026-12-30T03:00:00Z")).toEqual({ date: "2026-12-30", minutes: 0, time: "00:00" });
    expect(isoToSP("data-invalida")).toBeNull();
    expect(spNow(new Date("2026-12-30T12:00:00Z"))).toEqual({ date: "2026-12-30", minutes: 540, time: "09:00" });
  });
});

describe("faixa da grade e lanes", () => {
  it("parte do expediente e estende para incluir itens fora do horário", () => {
    expect(gridRange(AGENDA, [])).toEqual({ startMin: 480, endMin: 1080, totalMin: 600 });
    // Encaixe às 07:15–07:45 estende o início para 07:00; fim às 18:20 estende para 18:30.
    const range = gridRange(AGENDA, [
      { startMin: 435, endMin: 465 },
      { startMin: 1050, endMin: 1100 },
    ]);
    expect(range.startMin).toBe(420);
    expect(range.endMin).toBe(1110);
    expect(range.totalMin).toBe(690);
  });

  it("distribui sobreposições em faixas e isola grupos sem sobreposição", () => {
    const items = [
      { id: "A", startMin: 600, endMin: 630 },
      { id: "B", startMin: 600, endMin: 660 },
      { id: "C", startMin: 610, endMin: 620 },
      { id: "D", startMin: 700, endMin: 730 },
      { id: "E", startMin: 720, endMin: 750 },
    ];
    const laid = layoutLanes(items);
    const byId = Object.fromEntries(laid.map((l) => [l.item.id, l]));
    expect(byId.A).toMatchObject({ lane: 0, lanes: 3 });
    expect(byId.B).toMatchObject({ lane: 1, lanes: 3 });
    expect(byId.C).toMatchObject({ lane: 2, lanes: 3 });
    // D e E se sobrepõem entre si, mas não ao grupo anterior.
    expect(byId.D).toMatchObject({ lane: 0, lanes: 2 });
    expect(byId.E).toMatchObject({ lane: 1, lanes: 2 });
    // Horário adjacente não é sobreposição.
    const adjacent = layoutLanes([
      { id: "X", startMin: 600, endMin: 630 },
      { id: "Y", startMin: 630, endMin: 660 },
    ]);
    expect(adjacent.every((l) => l.lanes === 1 && l.lane === 0)).toBe(true);
    expect(layoutLanes([])).toEqual([]);
  });
});

describe("filtros de exibição", () => {
  it("seleciona agendamentos pela data local de início", () => {
    const list = [
      appt({ id: "late", start_at: "2026-12-31T02:00:00Z" }), // 30/12 23:00 em SP
      appt({ id: "noon", start_at: "2026-12-30T15:00:00Z" }),
      appt({ id: "next", start_at: "2026-12-31T13:00:00Z" }),
    ];
    const day = appointmentsOnDate(list, "2026-12-30");
    expect(day.map((a) => a.id)).toEqual(["noon", "late"]);
    expect(appointmentSpan(day[1])).toEqual({ startMin: 1380, endMin: 1410 });
  });

  it("filtra bloqueios por dentista/cadeira e recorta bloqueios multi-dia", () => {
    const blocks = [
      block({ id: "dentist", dentist_id: "d1", start_at: "2026-12-30T17:00:00Z", end_at: "2026-12-30T18:00:00Z" }),
      block({ id: "chair", chair_id: "c2", start_at: "2026-12-30T19:00:00Z", end_at: "2026-12-30T19:30:00Z" }),
      block({ id: "all", start_at: "2026-12-30T20:00:00Z", end_at: "2026-12-30T20:30:00Z" }),
      block({ id: "other-day", start_at: "2026-12-31T17:00:00Z", end_at: "2026-12-31T18:00:00Z" }),
    ];
    // Coluna do dia (sem dentista fixo): filtro por dentista d1 mostra bloqueios de d1 + globais.
    expect(blocksForColumn(blocks, "2026-12-30", { dentistId: "d1" }).map((b) => b.id)).toEqual(["dentist", "chair", "all"]);
    // Filtro por cadeira c2 exclui o bloqueio de dentista sem cadeira? Não: bloqueio de dentista pode atingir c2.
    expect(blocksForColumn(blocks, "2026-12-30", { chairId: "c2" }).map((b) => b.id)).toEqual(["dentist", "chair", "all"]);
    // Coluna fixa de outro dentista não mostra bloqueio exclusivo de d1.
    expect(
      blocksForColumn(blocks, "2026-12-30", { fixedDentist: true, dentistId: "d2" }).map((b) => b.id),
    ).toEqual(["chair", "all"]);
    expect(blocksForColumn(blocks, "2026-12-30", { fixedDentist: true, dentistId: "d1" }).map((b) => b.id)).toEqual([
      "dentist",
      "chair",
      "all",
    ]);

    // Bloqueio de um dia inteiro até o meio-dia do dia seguinte.
    const multi = block({ id: "multi", start_at: "2026-12-30T12:00:00Z", end_at: "2026-12-31T15:00:00Z" });
    expect(blockSpanOnDate(multi, "2026-12-30")).toEqual({ startMin: 540, endMin: 1440 });
    expect(blockSpanOnDate(multi, "2026-12-31")).toEqual({ startMin: 0, endMin: 720 });
    expect(blockSpanOnDate(multi, "2026-12-29")).toBeNull();
    expect(blockSpanOnDate(multi, "2027-01-01")).toBeNull();
    expect(blocksForColumn([multi], "2026-12-31", {})).toHaveLength(1);
  });
});

describe("status e navegação", () => {
  it("rótulos, tons, ocupação e fluxo de status", () => {
    expect(statusLabel("EM_ATENDIMENTO")).toBe("Em atendimento");
    expect(statusLabel("DESCONHECIDO")).toBe("DESCONHECIDO");
    expect(statusTone("CONFIRMADO")).toBe("success");
    expect(statusTone("AGUARDANDO")).toBe("warning");
    expect(statusTone("CANCELADO")).toBe("neutral");
    expect(statusBusy("CANCELADO")).toBe(false);
    expect(statusBusy("FALTOU")).toBe(false);
    expect(statusBusy("CONCLUIDO")).toBe(true);
    expect(statusFinal("CONCLUIDO")).toBe(true);
    expect(statusFinal("CANCELADO")).toBe(true);
    expect(statusFinal("AGENDADO")).toBe(false);
    expect(statusActions("AGENDADO").map((a) => a.to)).toContain("CANCELADO");
    expect(statusActions("CONCLUIDO")).toEqual([]);
    expect(statusActions("EM_ATENDIMENTO").map((a) => a.to)).toEqual(["CONCLUIDO", "CANCELADO"]);
    expect(statusActions("FALTOU").map((a) => a.to)).toEqual(["AGENDADO"]);
  });

  it("calcula período das visões e passo de navegação", () => {
    expect(viewRange("day", "2026-12-30")).toEqual({ from: "2026-12-30", to: "2026-12-30" });
    expect(viewRange("team", "2026-12-30")).toEqual({ from: "2026-12-30", to: "2026-12-30" });
    expect(viewRange("week", "2026-12-30")).toEqual({ from: "2026-12-28", to: "2027-01-03" });
    expect(viewRange("month", "2026-12-30")).toEqual({ from: "2026-11-30", to: "2027-01-10" });
    expect(shiftDate("day", "2026-12-31", 1)).toBe("2027-01-01");
    expect(shiftDate("week", "2026-12-30", -1)).toBe("2026-12-23");
    expect(shiftDate("month", "2026-01-31", 1)).toBe("2026-02-28");
  });

  it("sugere horário de início para novo agendamento", () => {
    expect(suggestedStartMinutes(AGENDA, "2026-12-31", "2026-12-30", 600)).toBe(480);
    expect(suggestedStartMinutes(AGENDA, "2026-12-30", "2026-12-30", 541)).toBe(570);
    expect(suggestedStartMinutes(AGENDA, "2026-12-30", "2026-12-30", 400)).toBe(480);
    // Perto do fim do expediente não passa do término.
    expect(suggestedStartMinutes(AGENDA, "2026-12-30", "2026-12-30", 1080)).toBe(1050);
  });

  it("monta mensagem de WhatsApp com primeiro nome e dados da consulta", () => {
    const msg = buildWhatsappMessage({
      patientName: "Ana Paula Souza",
      clinicName: "Clínica Sorriso",
      date: "2026-12-30",
      time: "10:00",
      dentistName: "Dra. Beatriz",
      procedureLabel: "Limpeza",
    });
    expect(msg).toBe(
      "Olá, Ana! Confirmamos sua consulta na Clínica Sorriso em 30/12/2026 às 10:00 com Dra. Beatriz para Limpeza. Por favor, responda para confirmar. Obrigado!",
    );
    const reminder = buildWhatsappMessage({
      patientName: "Bruno",
      clinicName: "",
      date: "2026-12-30",
      time: "10:00",
      dentistName: "Dr. Carlos",
      kind: "reminder",
    });
    expect(reminder).toContain("Olá, Bruno!");
    expect(reminder).toContain("lembrar da sua consulta em 30/12/2026 às 10:00 com Dr. Carlos");
    expect(reminder).toContain("nossa clínica");
    const reschedule = buildWhatsappMessage({
      patientName: "Carla",
      clinicName: "Clínica Sorriso",
      date: "2026-12-30",
      time: "14:00",
      dentistName: "Dra. Beatriz",
      kind: "reschedule",
    });
    expect(reschedule).toContain("reagendada para 30/12/2026 às 14:00");
  });
});
