import { describe, expect, it } from "vitest";
import {
  activeAllergies,
  allergySummary,
  canIssueWithTemplate,
  clampPage,
  clampZoom,
  documentCategoryLabel,
  documentSignedModeLabel,
  extractPlaceholders,
  freePlaceholderMeta,
  insertPlaceholder,
  isPrescriptionCategory,
  patientActiveAllergies,
  pdfViewerSrc,
  validateDocumentTemplateDraft,
  validateWhatsappTemplateDraft,
  whatsappCategoryLabel,
} from "./documents";

describe("documents helpers", () => {
  it("labels document categories and signed modes", () => {
    expect(documentCategoryLabel("PRESCRIPTION")).toBe("Receituário simples");
    expect(documentCategoryLabel("ANAMNESIS")).toBe("Anamnese");
    expect(documentCategoryLabel("DESCONHECIDA")).toBe("DESCONHECIDA");
    expect(isPrescriptionCategory("PRESCRIPTION_CONTROLLED")).toBe(true);
    expect(isPrescriptionCategory("DECLARATION")).toBe(false);
    expect(documentSignedModeLabel("SCREEN")).toBe("Assinado na tela");
    expect(whatsappCategoryLabel("POS_OPERATORIO")).toBe("Pós-operatório");
  });

  it("extracts placeholders in first-appearance order without duplicates", () => {
    expect(extractPlaceholders("Olá {{paciente}}, {{ clinica }} e {{paciente}}! {{data}}")).toEqual([
      "paciente",
      "clinica",
      "data",
    ]);
    expect(extractPlaceholders("Sem placeholders")).toEqual([]);
    expect(freePlaceholderMeta("medicamentos").multiline).toBe(true);
    expect(freePlaceholderMeta("desconhecido").label).toBe("desconhecido");
  });

  it("validates document template drafts against known placeholders", () => {
    const ok = validateDocumentTemplateDraft({
      title: "Receituário",
      body: "Paciente {{paciente}} — {{medicamentos}}",
    });
    expect(ok.ok).toBe(true);
    if (ok.ok) {
      expect(ok.placeholders).toEqual(["paciente", "medicamentos"]);
      expect(ok.free).toEqual(["medicamentos"]);
    }
    expect(validateDocumentTemplateDraft({ title: " ", body: "x" }).ok).toBe(false);
    expect(validateDocumentTemplateDraft({ title: "T", body: " " }).ok).toBe(false);
    const unknown = validateDocumentTemplateDraft({ title: "T", body: "Olá {{inexistente}}" });
    expect(unknown.ok).toBe(false);
    if (!unknown.ok) expect(unknown.error).toContain("inexistente");
    const unclosed = validateDocumentTemplateDraft({ title: "T", body: "Olá {{paciente" });
    expect(unclosed.ok).toBe(false);
    const extraClose = validateDocumentTemplateDraft({ title: "T", body: "Olá paciente}}" });
    expect(extraClose.ok).toBe(false);
    const emptyName = validateDocumentTemplateDraft({ title: "T", body: "Olá {{ }}" });
    expect(emptyName.ok).toBe(false);
  });

  it("validates WhatsApp template drafts", () => {
    const ok = validateWhatsappTemplateDraft({ title: "Lembrete", body: "Olá {{paciente}}, {{clinica}}!" });
    expect(ok.ok).toBe(true);
    if (ok.ok) expect(ok.placeholders).toEqual(["paciente", "clinica"]);
    expect(validateWhatsappTemplateDraft({ title: "", body: "oi" }).ok).toBe(false);
    expect(validateWhatsappTemplateDraft({ title: "T", body: "" }).ok).toBe(false);
    expect(validateWhatsappTemplateDraft({ title: "T", body: "a".repeat(1001) }).ok).toBe(false);
    const bad = validateWhatsappTemplateDraft({ title: "T", body: "Olá {{whatsapp_extra}}" });
    expect(bad.ok).toBe(false);
    if (!bad.ok) expect(bad.error).toContain("whatsapp_extra");
    expect(validateWhatsappTemplateDraft({ title: "T", body: "Olá {{paciente" }).ok).toBe(false);
  });

  it("inserts placeholders at cursor or at the end", () => {
    expect(insertPlaceholder("Olá !", "paciente", 4)).toEqual({ text: "Olá {{paciente}}!", cursor: 16 });
    expect(insertPlaceholder("Olá ", "clinica", null)).toEqual({ text: "Olá {{clinica}}", cursor: 15 });
    expect(insertPlaceholder("abc", "data", 999).text).toBe("abc{{data}}");
  });

  it("filters active allergies and summarizes them", () => {
    const alerts = [
      { id: "1", tipo: "ALERGIA", descricao: "Dipirona", severidade: "CRITICO", source: "ANAMNESE" },
      { id: "2", tipo: "CONDICAO", descricao: "Hipertensão", severidade: "ATENCAO", source: "MANUAL" },
      { id: "3", tipo: "alergia", descricao: "Látex", severidade: "ATENCAO", source: "MANUAL" },
    ];
    const active = activeAllergies(alerts);
    expect(active.map((a) => a.descricao)).toEqual(["Dipirona", "Látex"]);
    expect(allergySummary(active)).toBe("Dipirona (CRITICO); Látex (ATENCAO)");
    expect(activeAllergies(null)).toEqual([]);

    const patientAlerts = [
      { id: "1", patient_id: "p", tipo: "ALERGIA", descricao: "Dipirona", severidade: "CRITICO", ativo: true, source: "MANUAL", created_at: "", updated_at: "" },
      { id: "2", patient_id: "p", tipo: "ALERGIA", descricao: "Antiga", severidade: "CRITICO", ativo: false, source: "MANUAL", created_at: "", updated_at: "" },
      { id: "3", patient_id: "p", tipo: "CONDICAO", descricao: "Hipertensão", severidade: "ATENCAO", ativo: true, source: "MANUAL", created_at: "", updated_at: "" },
    ];
    expect(patientActiveAllergies(patientAlerts).map((a) => a.descricao)).toEqual(["Dipirona"]);
  });

  it("checks issue preconditions before calling the backend", () => {
    const base = {
      signedMode: "PAPER",
      signature: "",
      requiresSignature: true,
      requiresAllergyAck: false,
      allergyAck: false,
    };
    expect(canIssueWithTemplate(base)).toBeNull();
    expect(canIssueWithTemplate({ ...base, signedMode: "NONE" })).toContain("exige assinatura");
    expect(canIssueWithTemplate({ ...base, signedMode: "NONE", requiresSignature: false })).toBeNull();
    expect(canIssueWithTemplate({ ...base, signedMode: "SCREEN" })).toContain("Desenhe a assinatura");
    expect(canIssueWithTemplate({ ...base, signedMode: "SCREEN", signature: "data:image/png;base64,AAAA" })).toBeNull();
    expect(canIssueWithTemplate({ ...base, requiresAllergyAck: true })).toContain("ciência do alerta");
    expect(canIssueWithTemplate({ ...base, requiresAllergyAck: true, allergyAck: true })).toBeNull();
  });

  it("clamps PDF viewer page and zoom and builds the data URL", () => {
    expect(clampPage(0, 3)).toBe(1);
    expect(clampPage(9, 3)).toBe(3);
    expect(clampPage(Number.NaN, 3)).toBe(1);
    expect(clampPage(2, 0)).toBe(1);
    expect(clampZoom(10)).toBe(50);
    expect(clampZoom(999)).toBe(200);
    expect(clampZoom(137)).toBe(140);
    expect(clampZoom(Number.NaN)).toBe(100);
    expect(pdfViewerSrc("QUJD", 9, 137, 3)).toBe("data:application/pdf;base64,QUJD#page=3&zoom=140");
  });
});
