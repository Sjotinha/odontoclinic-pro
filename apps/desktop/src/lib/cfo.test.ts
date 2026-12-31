import { describe, expect, it } from "vitest";
import {
  ANATOMY,
  targetOptionsForTooth,
  toothDef,
  toothLabel,
} from "../features/odontogram/anatomy";
import {
  ANAMNESIS_CFO_BLOCKS,
  ANAMNESIS_INVENTORY_TEXT_FIELDS,
  annexStatusLabel,
  capacityLabel,
  CERTIFICATE_KINDS,
  CFO_ANNEX_TYPES,
  certificateKindLabel,
  odontogramEntryLabel,
  odontogramLayerLabel,
  odontogramTargetLabel,
  signerTypeLabel,
} from "./cfo";

describe("catálogo anatômico do odontograma", () => {
  it("contém os 52 dentes (32 permanentes + 20 decíduos) com coroa e raízes", () => {
    const codes = Object.keys(ANATOMY.teeth);
    expect(codes).toHaveLength(52);
    expect(codes.filter((c) => c[0] === "1" || c[0] === "2" || c[0] === "3" || c[0] === "4")).toHaveLength(32);
    expect(codes.filter((c) => c[0] === "5" || c[0] === "6" || c[0] === "7" || c[0] === "8")).toHaveLength(20);
    for (const code of codes) {
      const t = toothDef(code)!;
      expect(t.code).toBe(code);
      expect(t.name.length).toBeGreaterThan(0);
      expect(t.crown.w).toBeGreaterThan(0);
      expect(t.crown.h).toBeGreaterThan(0);
      expect(t.roots.length).toBeGreaterThanOrEqual(1);
      for (const r of t.roots) {
        expect(r.length).toBeGreaterThan(0);
        expect(r.w).toBeGreaterThan(0);
      }
    }
    // Molares superiores têm 3 raízes (MV, DV, P); inferiores têm 2 (M, D).
    expect(toothDef("16")!.roots.map((r) => r.id)).toEqual(["ROOT_MV", "ROOT_DV", "ROOT_P"]);
    expect(toothDef("36")!.roots.map((r) => r.id)).toEqual(["ROOT_M", "ROOT_D"]);
    expect(toothDef("11")!.roots.map((r) => r.id)).toEqual(["ROOT_ALL"]);
    expect(toothLabel("16")).toContain("16");
    expect(toothLabel("99")).toBe("99");
  });

  it("oferece alvos anatômicos coerentes com a camada", () => {
    expect(targetOptionsForTooth("16", "ROOT_ENDO").map((o) => o.value)).toEqual([
      "ROOT_ALL",
      "ROOT_MV",
      "ROOT_DV",
      "ROOT_P",
    ]);
    expect(targetOptionsForTooth("11", "ROOT_ENDO").map((o) => o.value)).toEqual(["ROOT_ALL"]);
    expect(targetOptionsForTooth("16", "IMPLANT").map((o) => o.value)).toContain("ROOT_P");
    expect(targetOptionsForTooth("16", "CORONAL_FACE").map((o) => o.value)).toContain("O");
    expect(targetOptionsForTooth("16", "PRESENCE").map((o) => o.value)).toEqual(["WHOLE"]);
    expect(targetOptionsForTooth("99", "CORONAL_FACE").map((o) => o.value)).toEqual(["WHOLE"]);
  });
});

describe("helpers CFO", () => {
  it("rótulos de fases, camadas, alvos e implantes", () => {
    expect(odontogramLayerLabel("ROOT_ENDO")).toBeTruthy();
    expect(odontogramLayerLabel("DESCONHECIDA")).toBe("DESCONHECIDA");
    expect(odontogramTargetLabel("ROOT_MV")).toBeTruthy();
    expect(odontogramTargetLabel("O")).toBeTruthy();
    expect(odontogramEntryLabel({ phase: "PLANNED", tooth_code: "16", condition: "CARIE", target_part: "O" })).toContain("16");
  });

  it("capacidade civil e signatários", () => {
    expect(capacityLabel("UNDER_16")).toContain("16");
    expect(capacityLabel("BETWEEN_16_18")).toContain("16");
    expect(capacityLabel("ADULT")).toContain("18");
    expect(signerTypeLabel("A_ROGO")).toContain("rogo");
    expect(signerTypeLabel("RESPONSIBLE")).toContain("Responsável");
  });

  it("modelos dos anexos CFO e declarações distintas", () => {
    expect(CFO_ANNEX_TYPES).toHaveLength(9);
    expect(annexStatusLabel("ISSUED")).toBeTruthy();
    expect(annexStatusLabel("ACTIVE")).toBeTruthy();
    expect(annexStatusLabel("REVOKED")).toBeTruthy();
    const kinds = CERTIFICATE_KINDS.map((k) => k.code);
    expect(kinds).toContain("DECLARACAO_COMPARECIMENTO_PACIENTE");
    expect(kinds).toContain("DECLARACAO_COMPARECIMENTO_ACOMPANHANTE");
    expect(certificateKindLabel("DECLARACAO_COMPARECIMENTO_PACIENTE")).not.toBe(
      certificateKindLabel("DECLARACAO_COMPARECIMENTO_ACOMPANHANTE"),
    );
  });

  it("blocos e inventário da anamnese CFO usam exatamente as chaves do backend", () => {
    expect(ANAMNESIS_CFO_BLOCKS.length).toBe(17);
    expect(ANAMNESIS_INVENTORY_TEXT_FIELDS.map((f) => f.key)).toEqual([
      "estado_denticao",
      "restauracoes",
      "protese",
      "aparelho",
      "observacoes",
    ]);
  });
});
