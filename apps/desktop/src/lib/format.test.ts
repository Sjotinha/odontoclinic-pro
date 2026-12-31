import { describe, expect, it } from "vitest";
import {
  ageFromBirthDate,
  alertSeverityLabel,
  alertTypeLabel,
  auditActionLabel,
  auditTone,
  commissionBasisLabel,
  formatBpsPercent,
  formatBpsToInput,
  formatBRL,
  formatBytes,
  formatCentsForInput,
  formatCep,
  formatCnpj,
  formatCnpjOrCpf,
  formatCpf,
  formatDateBR,
  formatDateTimeBR,
  formatPhone,
  formatRecoveryCode,
  initials,
  maskCepInput,
  maskCnpjOrCpfInput,
  maskCpfInput,
  maskPhoneInput,
  parseBRLToCents,
  parsePercentToBps,
  priceTableTypeLabel,
  roleLabel,
} from "./format";

describe("formatadores PT-BR", () => {
  it("formata moeda em reais a partir de centavos", () => {
    // Intl usa espaço não separável entre R$ e o número.
    expect(formatBRL(123456).replace(/\u00a0/g, " ")).toBe("R$ 1.234,56");
    expect(formatBRL(0).replace(/\u00a0/g, " ")).toBe("R$ 0,00");
    expect(formatBRL(-1990).replace(/\u00a0/g, " ")).toBe("-R$ 19,90");
  });

  it("formata datas no fuso America/Sao_Paulo", () => {
    expect(formatDateTimeBR("2026-01-01T02:30:00Z")).toBe("31/12/2025, 23:30");
    expect(formatDateTimeBR(null)).toBe("—");
    expect(formatDateTimeBR("data-invalida")).toBe("—");
  });

  it("formata tamanho de arquivo", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1,5 KB");
    expect(formatBytes(10 * 1024 * 1024)).toBe("10 MB");
    expect(formatBytes(-1)).toBe("—");
  });

  it("traduz perfis e ações de auditoria", () => {
    expect(roleLabel("ADMINISTRADOR")).toBe("Administrador");
    expect(roleLabel("RECEPCAO")).toBe("Recepção");
    expect(roleLabel(null)).toBe("—");
    expect(auditActionLabel("LOGIN_FAIL")).toBe("Falha de login");
    expect(auditActionLabel("ACAO_DESCONHECIDA")).toBe("ACAO_DESCONHECIDA");
  });

  it("mapeia tons semânticos para ações de auditoria", () => {
    expect(auditTone("LOGIN")).toBe("success");
    expect(auditTone("LOGIN_FAIL")).toBe("danger");
    expect(auditTone("CHANGE_PASSWORD")).toBe("warning");
    expect(auditTone("BACKUP")).toBe("primary");
    expect(auditTone("SAFE_REMOVE")).toBe("accent");
    expect(auditTone("EVENTO_DESCONHECIDO")).toBe("neutral");
  });

  it("gera iniciais e normaliza código de recuperação", () => {
    expect(initials("Dra. Ana Administradora")).toBe("DA");
    expect(initials("Ana")).toBe("AN");
    expect(initials("   ")).toBe("?");
    expect(formatRecoveryCode("abcd1234ef")).toBe("ABCD-1234-EF");
  });
});

describe("formatadores de cadastros (Fase 2)", () => {
  it("formata e calcula idade a partir da data de nascimento", () => {
    expect(formatDateBR("1990-05-20")).toBe("20/05/1990");
    expect(formatDateBR(null)).toBe("—");
    expect(formatDateBR("invalida")).toBe("—");
    // 15/06/2000 — referência em São Paulo
    expect(ageFromBirthDate("2000-06-15", new Date("2026-06-14T15:00:00Z"))).toBe(25);
    expect(ageFromBirthDate("2000-06-15", new Date("2026-06-15T15:00:00Z"))).toBe(26);
    expect(ageFromBirthDate(null)).toBeNull();
  });

  it("formata CPF, CNPJ, CEP e telefone", () => {
    expect(formatCpf("12345678901")).toBe("123.456.789-01");
    expect(formatCnpj("12345678000195")).toBe("12.345.678/0001-95");
    expect(formatCnpjOrCpf("12345678901")).toBe("123.456.789-01");
    expect(formatCnpjOrCpf("12345678000195")).toBe("12.345.678/0001-95");
    expect(formatCnpjOrCpf("")).toBe("—");
    expect(formatCep("01001000")).toBe("01001-000");
    expect(formatPhone("11987654321")).toBe("(11) 98765-4321");
    expect(formatPhone("1130000000")).toBe("(11) 3000-0000");
    expect(formatPhone(null)).toBe("—");
  });

  it("aplica máscaras progressivas de digitação", () => {
    expect(maskCpfInput("12345678901")).toBe("123.456.789-01");
    expect(maskCpfInput("1234")).toBe("123.4");
    expect(maskCnpjOrCpfInput("12345678000195")).toBe("12.345.678/0001-95");
    expect(maskPhoneInput("11987654321")).toBe("(11) 98765-4321");
    expect(maskPhoneInput("1198")).toBe("(11) 98");
    expect(maskCepInput("01001000")).toBe("01001-000");
  });

  it("converte valores monetários digitados em centavos sem float", () => {
    expect(parseBRLToCents("1.234,56")).toBe(123456);
    expect(parseBRLToCents("1234.56")).toBe(123456);
    expect(parseBRLToCents("R$ 19,90")).toBe(1990);
    expect(parseBRLToCents("0,00")).toBe(0);
    expect(parseBRLToCents("-5,00")).toBe(-500);
    expect(parseBRLToCents("1.234")).toBe(123400);
    expect(parseBRLToCents("12,345")).toBeNull();
    expect(parseBRLToCents("abc")).toBeNull();
    expect(parseBRLToCents("")).toBeNull();
    expect(formatCentsForInput(123456)).toBe("1234,56");
    expect(formatCentsForInput(5)).toBe("0,05");
    expect(formatCentsForInput(null)).toBe("");
  });

  it("converte percentuais em pontos-base", () => {
    expect(parsePercentToBps("30")).toBe(3000);
    expect(parsePercentToBps("33,5")).toBe(3350);
    expect(parsePercentToBps("33.5")).toBe(3350);
    expect(parsePercentToBps("100")).toBe(10000);
    expect(parsePercentToBps("100,01")).toBeNull();
    expect(parsePercentToBps("33,555")).toBeNull();
    expect(parsePercentToBps("abc")).toBeNull();
    expect(formatBpsToInput(3000)).toBe("30");
    expect(formatBpsToInput(3350)).toBe("33,5");
    expect(formatBpsToInput(3325)).toBe("33,25");
    expect(formatBpsPercent(3000)).toBe("30%");
    expect(formatBpsPercent(null)).toBe("—");
  });

  it("traduz rótulos de alertas, comissão e tabela de preço", () => {
    expect(alertTypeLabel("ALERGIA")).toBe("Alergia");
    expect(alertTypeLabel("CONDICAO")).toBe("Condição de saúde");
    expect(alertSeverityLabel("CRITICO")).toBe("Crítico");
    expect(alertSeverityLabel("DESCONHECIDA")).toBe("DESCONHECIDA");
    expect(commissionBasisLabel("CASH")).toBe("Regime de caixa");
    expect(commissionBasisLabel("COMPETENCE")).toBe("Por competência");
    expect(priceTableTypeLabel("PARTICULAR")).toBe("Particular");
    expect(priceTableTypeLabel("CONVENIO")).toBe("Convênio");
  });
});
