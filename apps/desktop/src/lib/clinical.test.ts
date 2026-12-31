import { describe, expect, it } from "vitest";
import {
  ANAMNESIS_BOOL_QUESTIONS,
  ANAMNESIS_DESCRIPTION_PAIRS,
  anamnesisFormError,
  bloodPressureAlert,
  bloodPressureError,
  budgetDecisionLabel,
  budgetDecisionTone,
  budgetEventActionLabel,
  budgetStatusLabel,
  budgetStatusTone,
  emptyAnamnesisAnswers,
  executionStatusLabel,
  executionStatusTone,
  formatDiscountSummary,
  heartRateAlert,
  heartRateError,
  isDeciduousTooth,
  isValidToothCode,
  LOWER_PERMANENT,
  normalizeAnamnesisAnswers,
  ODONTOGRAM_CONDITIONS,
  odontogramConditionLabel,
  odontogramConditionTone,
  parseDiscountInput,
  signedModeLabel,
  signedModeTone,
  surfaceLabel,
  toothArch,
  toothSide,
  UPPER_PERMANENT,
} from "./clinical";
import { formatBpsPercent, formatBRL } from "./format";

describe("anamnese (Fase 4)", () => {
  it("inicia com todas as 15 booleanas e 5 textuais do contrato do backend", () => {
    expect(ANAMNESIS_BOOL_QUESTIONS).toHaveLength(15);
    const answers = emptyAnamnesisAnswers();
    for (const q of ANAMNESIS_BOOL_QUESTIONS) {
      expect(answers[q.key]).toBe(false);
    }
    expect(answers.alergias_descricao).toBe("");
    expect(answers.medicamentos_descricao).toBe("");
    expect(answers.doencas_descricao).toBe("");
    expect(answers.cirurgias_descricao).toBe("");
    expect(answers.outras_informacoes).toBe("");
  });

  it("normaliza respostas parciais ou nulas vindas do backend", () => {
    const partial = normalizeAnamnesisAnswers({ alergias: true, alergias_descricao: "Dipirona", cardiopatia: "sim" });
    expect(partial.alergias).toBe(true);
    expect(partial.alergias_descricao).toBe("Dipirona");
    expect(partial.cardiopatia).toBe(false);
    expect(partial.diabetes).toBe(false);
    expect(partial.outras_informacoes).toBe("");
    expect(normalizeAnamnesisAnswers(null).alergias).toBe(false);
  });

  it("valida coerência local: queixa obrigatória, descrição de pares e assinatura PNG", () => {
    const ok = emptyAnamnesisAnswers();
    expect(anamnesisFormError(ok, "  ", "NONE", "")).toContain("queixa");
    expect(anamnesisFormError(ok, "Dor", "NONE", "")).toBeNull();
    expect(anamnesisFormError(ok, "Dor", "PAPER", "")).toBeNull();
    expect(anamnesisFormError(ok, "Dor", "SCREEN", "")).toContain("assinatura");

    const png = "data:image/png;base64,iVBORw0KGgo=";
    expect(anamnesisFormError(ok, "Dor", "SCREEN", png)).toBeNull();
    expect(anamnesisFormError(ok, "Dor", "SCREEN", "data:image/jpeg;base64,AAAA")).toContain("assinatura");

    for (const pair of ANAMNESIS_DESCRIPTION_PAIRS) {
      const withoutDescription = { ...ok, [pair.bool]: true };
      expect(anamnesisFormError(withoutDescription, "Dor", "NONE", "")).not.toBeNull();
      const withDescription = { ...withoutDescription, [pair.text]: "Descrito" };
      expect(anamnesisFormError(withDescription, "Dor", "NONE", "")).toBeNull();
    }
  });

  it("rotula e colore os modos de assinatura", () => {
    expect(signedModeLabel("NONE")).toBe("Rascunho (sem assinatura)");
    expect(signedModeLabel("PAPER")).toBe("Assinado em papel");
    expect(signedModeLabel("SCREEN")).toBe("Assinado na tela");
    expect(signedModeTone("SCREEN")).toBe("success");
    expect(signedModeTone("PAPER")).toBe("accent");
    expect(signedModeTone("NONE")).toBe("neutral");
  });

  it("valida pressão arterial e frequência cardíaca com alertas clínicos (L4-09)", () => {
    expect(bloodPressureError("")).toBeNull();
    expect(bloodPressureError("120/80 mmHg")).toBeNull();
    expect(bloodPressureError("120/120")).toContain("faixa plausível");
    expect(bloodPressureError("abc")).toContain("formato");
    expect(bloodPressureAlert("")).toBeNull();
    expect(bloodPressureAlert("120/80")).toBeNull();
    expect(bloodPressureAlert("150/95")).toContain("elevada");
    expect(bloodPressureAlert("85/55")).toContain("baixa");
    expect(bloodPressureAlert("120/90")).toContain("elevada");
    expect(bloodPressureAlert("120/120")).toContain("faixa");

    expect(heartRateError("")).toBeNull();
    expect(heartRateError("72")).toBeNull();
    expect(heartRateError("72,5")).not.toBeNull();
    expect(heartRateError("19")).not.toBeNull();
    expect(heartRateError("261")).not.toBeNull();
    expect(heartRateAlert("")).toBeNull();
    expect(heartRateAlert("72")).toBeNull();
    expect(heartRateAlert("52")).toContain("Bradicardia");
    expect(heartRateAlert("110")).toContain("Taquicardia");
    expect(heartRateAlert("300")).toBeNull();

    const ok = emptyAnamnesisAnswers();
    expect(anamnesisFormError(ok, "Dor", "NONE", "", "120/80", "")).toBeNull();
    expect(anamnesisFormError(ok, "Dor", "NONE", "", "120/80", "15")).toContain("Frequência cardíaca");
    expect(anamnesisFormError(ok, "Dor", "NONE", "", "300/90", "72")).toContain("faixa plausível");
  });
});

describe("odontograma (Fase 4)", () => {
  it("valida códigos FDI permanentes e decíduos", () => {
    expect(UPPER_PERMANENT.every(isValidToothCode)).toBe(true);
    expect(LOWER_PERMANENT.every(isValidToothCode)).toBe(true);
    expect(isValidToothCode("51")).toBe(true);
    expect(isDeciduousTooth("51")).toBe(true);
    expect(isDeciduousTooth("16")).toBe(false);
    expect(isValidToothCode("19")).toBe(false);
    expect(isValidToothCode("00")).toBe(false);
    expect(isValidToothCode("")).toBe(false);
  });

  it("deriva lado e arco do quadrante FDI", () => {
    expect(toothSide("16")).toBe("RIGHT");
    expect(toothSide("26")).toBe("LEFT");
    expect(toothSide("36")).toBe("LEFT");
    expect(toothSide("46")).toBe("RIGHT");
    expect(toothArch("16")).toBe("UPPER");
    expect(toothArch("36")).toBe("LOWER");
    expect(toothArch("75")).toBe("LOWER");
    expect(toothArch("64")).toBe("UPPER");
    expect(toothArch("99")).toBeNull();
  });

  it("tem as 12 condições com rótulos em PT-BR e tons", () => {
    expect(ODONTOGRAM_CONDITIONS).toHaveLength(50);
    expect(new Set(ODONTOGRAM_CONDITIONS.map((c) => c.code)).size).toBe(50);
    expect(odontogramConditionLabel("EXODONTIA")).toBe("Exodontia realizada");
    expect(odontogramConditionLabel("CARIE")).toBe("Cárie");
    expect(odontogramConditionLabel("RESTAURACAO")).toBe("Restauração");
    expect(odontogramConditionLabel("EXODONTIA_INDICADA")).toBe("Exodontia indicada");
    expect(odontogramConditionTone("CARIE")).toBe("danger");
    expect(odontogramConditionTone("SADIO")).toBe("success");
    expect(odontogramConditionLabel("DESCONHECIDA")).toBe("DESCONHECIDA");
  });

  it("rotula faces dentárias", () => {
    expect(surfaceLabel(null)).toBe("Dente inteiro");
    expect(surfaceLabel("V")).toBe("Vestibular");
    expect(surfaceLabel("P")).toBe("Palatina");
    expect(surfaceLabel("L")).toBe("Lingual");
    expect(surfaceLabel("O")).toBe("Oclusal");
    expect(surfaceLabel("I")).toBe("Incisal");
    expect(surfaceLabel("X")).toBe("X");
  });
});

describe("orçamentos (Fase 4)", () => {
  it("rotula e colore status, decisões e execução", () => {
    expect(budgetStatusLabel("RASCUNHO")).toBe("Rascunho");
    expect(budgetStatusLabel("APROVADO_TOTAL")).toBe("Aprovado (total)");
    expect(budgetStatusLabel("APROVADO_PARCIAL")).toBe("Aprovado (parcial)");
    expect(budgetStatusTone("APROVADO_TOTAL")).toBe("success");
    expect(budgetStatusTone("ENVIADO")).toBe("primary");
    expect(budgetStatusTone("RECUSADO")).toBe("danger");
    expect(budgetStatusTone("EXPIRADO")).toBe("warning");
    expect(budgetDecisionLabel("INCLUDED")).toBe("Incluído");
    expect(budgetDecisionLabel("APPROVED")).toBe("Aprovado");
    expect(budgetDecisionLabel("DEFERRED")).toBe("Adiado");
    expect(budgetDecisionLabel("REJECTED")).toBe("Recusado");
    expect(budgetDecisionTone("APPROVED")).toBe("success");
    expect(budgetDecisionTone("DEFERRED")).toBe("warning");
    expect(budgetDecisionTone("REJECTED")).toBe("danger");
    expect(executionStatusLabel("IN_PROGRESS")).toBe("Em andamento");
    expect(executionStatusLabel("COMPLETED")).toBe("Concluído");
    expect(executionStatusTone("COMPLETED")).toBe("success");
    expect(executionStatusTone("CANCELLED")).toBe("danger");
    expect(budgetEventActionLabel("ODONTOGRAM_LINKED")).toBe("Vinculado ao odontograma");
    expect(budgetEventActionLabel("PLAN_REMOVED")).toBe("Plano removido");
    expect(budgetEventActionLabel("DESCONHECIDA")).toBe("DESCONHECIDA");
  });

  it("converte o campo de desconto para inteiro (centavos ou pontos-base) sem calcular descontos", () => {
    expect(parseDiscountInput("NONE", "10,00")).toEqual({ ok: true, type: null, value: 0 });
    expect(parseDiscountInput("FIXED", "  ")).toEqual({ ok: true, type: null, value: 0 });
    expect(parseDiscountInput("FIXED", "0,00")).toEqual({ ok: true, type: null, value: 0 });
    expect(parseDiscountInput("FIXED", "150,50")).toEqual({ ok: true, type: "FIXED", value: 15050 });
    expect(parseDiscountInput("FIXED", "abc")).toMatchObject({ ok: false });
    expect(parseDiscountInput("PERCENT", "10")).toEqual({ ok: true, type: "PERCENT", value: 1000 });
    expect(parseDiscountInput("PERCENT", "7,5")).toEqual({ ok: true, type: "PERCENT", value: 750 });
    expect(parseDiscountInput("PERCENT", "0")).toEqual({ ok: true, type: null, value: 0 });
    expect(parseDiscountInput("PERCENT", "150")).toMatchObject({ ok: false });
    expect(parseDiscountInput("PERCENT", "12,345")).toMatchObject({ ok: false });
  });

  it("descreve o desconto para exibição com os formatadores PT-BR", () => {
    expect(formatDiscountSummary(null, 0, formatBpsPercent, formatBRL)).toBe("Sem desconto");
    expect(formatDiscountSummary("FIXED", 1000, formatBpsPercent, formatBRL).replace(/\u00a0/g, " ")).toBe("R$ 10,00");
    expect(formatDiscountSummary("PERCENT", 1000, formatBpsPercent, formatBRL)).toBe("10%");
  });
});
