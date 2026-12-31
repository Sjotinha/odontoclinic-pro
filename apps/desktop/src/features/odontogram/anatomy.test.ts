import { describe, expect, it } from "vitest";
import {
  ANATOMY,
  AXIS_X,
  buccalFrame,
  buccalZones,
  crownPathBuccal,
  isFlippedView,
  mainBuccalFace,
  mirrorOf,
  occlusalCrownPath,
  occlusalDetails,
  occlusalFrame,
  occlusalImplantCap,
  occlusalZones,
  rootBaseY,
  rootGeometry,
  rootTrunkPath,
  rootsInDrawOrder,
  targetOptionsForTooth,
  toothDef,
  toothLabel,
  toothMirror,
  viewShortLabel,
} from "./anatomy";
import { dentitionForAge, dentitionRows } from "./anatomy/dentition";

function tooth(code: string) {
  const t = toothDef(code);
  if (!t) throw new Error(`dente ausente no catálogo: ${code}`);
  return t;
}

/** Extrai coordenadas absolutas de um path (`M`/`L`/`C` em coordenadas do viewBox). */
function pathPoints(d: string): [number, number][] {
  const nums = d.match(/-?\d+(\.\d+)?/g)?.map(Number) ?? [];
  const pts: [number, number][] = [];
  for (let i = 0; i + 1 < nums.length; i += 2) pts.push([nums[i], nums[i + 1]]);
  return pts;
}

function bbox(d: string) {
  const pts = pathPoints(d);
  return {
    minX: Math.min(...pts.map((p) => p[0])),
    maxX: Math.max(...pts.map((p) => p[0])),
    minY: Math.min(...pts.map((p) => p[1])),
    maxY: Math.max(...pts.map((p) => p[1])),
  };
}

describe("catálogo anatômico v2", () => {
  it("tem os 52 dentes com viewBox simétrico e eixo axial explícito", () => {
    expect(Object.keys(ANATOMY.teeth)).toHaveLength(52);
    expect(ANATOMY.viewBox).toEqual({ width: 64, height: 100, centerX: 32, occlusalCenterY: 50 });
    expect(AXIS_X).toBe(ANATOMY.viewBox.centerX);
    for (const [code, t] of Object.entries(ANATOMY.teeth)) {
      expect(t.code, code).toBe(code);
      expect(t.roots.length, code).toBeGreaterThanOrEqual(1);
      expect(["UPPER", "LOWER"]).toContain(t.arch);
      expect(["RIGHT", "LEFT"]).toContain(t.side);
      expect(t.crown.w).toBeGreaterThan(0);
      expect(t.crown.h).toBeGreaterThan(0);
    }
  });

  it("individualiza raízes por grupo (16/27 com 3 raízes, 14 com 2, 15 com 1, 36/46 com 2)", () => {
    expect(tooth("16").roots.map((r) => r.id)).toEqual(["ROOT_MV", "ROOT_DV", "ROOT_P"]);
    expect(tooth("27").roots.map((r) => r.id)).toEqual(["ROOT_MV", "ROOT_DV", "ROOT_P"]);
    expect(tooth("14").roots.map((r) => r.id)).toEqual(["ROOT_V", "ROOT_P"]);
    expect(tooth("24").roots.map((r) => r.id)).toEqual(["ROOT_V", "ROOT_P"]);
    expect(tooth("15").roots.map((r) => r.id)).toEqual(["ROOT_ALL"]);
    expect(tooth("36").roots.map((r) => r.id)).toEqual(["ROOT_M", "ROOT_D"]);
    expect(tooth("46").roots.map((r) => r.id)).toEqual(["ROOT_M", "ROOT_D"]);
    expect(tooth("13").roots.map((r) => r.id)).toEqual(["ROOT_ALL"]);
    // Raiz palatina mais longa e central nos molares superiores.
    const r27 = tooth("27").roots;
    const palatina = r27.find((r) => r.id === "ROOT_P")!;
    expect(palatina.x).toBe(0);
    expect(palatina.length).toBeGreaterThan(r27[0].length);
    // 16/26 mais largos que 17/27; terceiros molares menores.
    expect(tooth("16").crown.w).toBeGreaterThan(tooth("17").crown.w);
    expect(tooth("17").crown.w).toBeGreaterThan(tooth("18").crown.w);
    expect(tooth("28").crown.w).toBeLessThan(tooth("27").crown.w);
    // Molares decíduos são menores/mais baixos que os primeiros molares permanentes.
    expect(tooth("55").crown.w).toBeLessThan(tooth("16").crown.w);
    expect(tooth("55").crown.h).toBeLessThan(tooth("16").crown.h);
    expect(tooth("85").crown.w).toBeLessThan(tooth("46").crown.w);
  });

  it("rótulo rico e opções de alvo por camada", () => {
    expect(toothLabel("27")).toBe("27 — Segundo Molar Superior Esquerdo");
    expect(toothLabel("99")).toBe("99");
    const roots16 = targetOptionsForTooth("16", "ROOT_ENDO").map((o) => o.value);
    expect(roots16).toEqual(["ROOT_ALL", "ROOT_MV", "ROOT_DV", "ROOT_P"]);
    const roots11 = targetOptionsForTooth("11", "IMPLANT").map((o) => o.value);
    expect(roots11).toEqual(["ROOT_ALL"]);
    const faces = targetOptionsForTooth("27", "CORONAL_FACE").map((o) => o.value);
    expect(faces).toContain("V");
    expect(faces).toContain("CERVICAL");
  });
});

describe("orientação e espelhamento das vistas", () => {
  it("Vestibular superior (18–28/55–65) tem raízes para CIMA e coroa para BAIXO", () => {
    for (const code of ["18", "11", "21", "28", "55", "65"]) {
      const t = tooth(code);
      expect(isFlippedView(t, "VESTIBULAR")).toBe(true);
      const f = buccalFrame(t, "VESTIBULAR");
      // y local 0 = borda incisal/oclusal; y = h = CEJ. Invertido: borda embaixo (94), CEJ acima.
      expect(f.flipped).toBe(true);
      expect(f.map(0, 0)[1]).toBeCloseTo(94, 5);
      const cej = f.map(0, t.crown.h)[1];
      expect(cej).toBeLessThan(94);
      // Ápice das raízes ainda mais acima (y menor) que o CEJ.
      for (const root of t.roots) {
        const geo = rootGeometry(root, t, f);
        expect(geo.apex[1]).toBeLessThan(cej);
      }
    }
  });

  it("Vestibular inferior (38–48/75–85) tem coroa para CIMA e raízes para BAIXO", () => {
    for (const code of ["48", "41", "31", "38", "85", "75"]) {
      const t = tooth(code);
      expect(isFlippedView(t, "VESTIBULAR")).toBe(false);
      const f = buccalFrame(t, "VESTIBULAR");
      expect(f.map(0, 0)[1]).toBeCloseTo(6, 5);
      const cej = f.map(0, t.crown.h)[1];
      expect(cej).toBeGreaterThan(6);
      for (const root of t.roots) {
        expect(rootGeometry(root, t, f).apex[1]).toBeGreaterThan(cej);
      }
    }
  });

  it("Palatina superior: coroa em cima / raízes para baixo; Lingual inferior: raízes para cima / coroa embaixo", () => {
    for (const code of ["16", "27", "54", "65"]) {
      const t = tooth(code);
      expect(isFlippedView(t, "LINGUAL")).toBe(false);
      expect(buccalFrame(t, "LINGUAL").map(0, 0)[1]).toBeCloseTo(6, 5);
    }
    for (const code of ["36", "47", "74", "85"]) {
      const t = tooth(code);
      expect(isFlippedView(t, "LINGUAL")).toBe(true);
      expect(buccalFrame(t, "LINGUAL").map(0, 0)[1]).toBeCloseTo(94, 5);
    }
    // Oclusal nunca é invertida e nunca desenha raiz.
    expect(isFlippedView(tooth("27"), "OCLUSAL")).toBe(false);
    expect(isFlippedView(tooth("37"), "OCLUSAL")).toBe(false);
  });

  it("mesial aponta para a linha média (quadrantes 1/4 à esquerda da tela; 2/3 à direita)", () => {
    // Lado direito do paciente = esquerda da tela; x local positivo = mesial.
    for (const code of ["11", "14", "16", "41", "46", "51", "55", "81", "85"]) {
      expect(mirrorOf(tooth(code))).toBe(1);
      const f = buccalFrame(tooth(code), "VESTIBULAR");
      expect(f.map(5, 0)[0]).toBeGreaterThan(AXIS_X);
    }
    for (const code of ["21", "24", "27", "31", "36", "61", "65", "71", "75"]) {
      expect(mirrorOf(tooth(code))).toBe(-1);
      const f = buccalFrame(tooth(code), "VESTIBULAR");
      expect(f.map(5, 0)[0]).toBeLessThan(AXIS_X);
    }
    expect(toothMirror(tooth("27"))).toBe(-1);
    expect(toothMirror(tooth("17"))).toBe(1);
  });

  it("palatina/lingual é espelhada em x em relação à vestibular (vista de dentro da boca)", () => {
    // 27 (lado esquerdo do paciente): na vestibular a mesial fica à esquerda da tela;
    // na palatina, à direita. 17 (lado direito): o inverso.
    const v27 = buccalFrame(tooth("27"), "VESTIBULAR");
    const l27 = buccalFrame(tooth("27"), "LINGUAL");
    expect(v27.map(5, 0)[0]).toBeLessThan(AXIS_X);
    expect(l27.map(5, 0)[0]).toBeGreaterThan(AXIS_X);
    expect(l27.mirrorX).toBe(-v27.mirrorX);
    const v17 = buccalFrame(tooth("17"), "VESTIBULAR");
    const l17 = buccalFrame(tooth("17"), "LINGUAL");
    expect(v17.map(5, 0)[0]).toBeGreaterThan(AXIS_X);
    expect(l17.map(5, 0)[0]).toBeLessThan(AXIS_X);
    expect(l17.mirrorX).toBe(-v17.mirrorX);
    // A oclusal não é espelhada por vista (apenas pelo lado do paciente).
    expect(occlusalFrame(tooth("27")).map(5, 0)[0]).toBeLessThan(AXIS_X);
    expect(occlusalFrame(tooth("17")).map(5, 0)[0]).toBeGreaterThan(AXIS_X);
  });

  it("raízes nascem no colo anatômico (CEJ) sobre o eixo, sem fresta lateral", () => {
    for (const code of ["11", "13", "14", "16", "27", "36", "37", "46", "47", "55", "74", "85"]) {
      const t = tooth(code);
      for (const view of ["VESTIBULAR", "LINGUAL"] as const) {
        const f = buccalFrame(t, view);
        for (const root of t.roots) {
          const geo = rootGeometry(root, t, f);
          const base = geo.centerAt(0);
          // A vista lingual/palatina é espelhada em x: usa o mirrorX do frame.
          expect(base[0]).toBeCloseTo(AXIS_X + f.mirrorX * root.x, 4);
          expect(f.mirrorX).toBe(view === "LINGUAL" ? -mirrorOf(t) : mirrorOf(t));
          const cejY = f.map(0, rootBaseY(t))[1];
          expect(base[1]).toBeCloseTo(cejY, 4);
          expect(geo.halfWidthAt(0)).toBeCloseTo(root.w / 2, 4);
          expect(geo.halfWidthAt(1)).toBe(0);
          // Canal acompanha o centro da raiz (termina no ápice).
          expect(geo.canal.startsWith("M ")).toBe(true);
          expect(geo.canal).toContain("C");
        }
        if (t.roots.length > 1) expect(rootTrunkPath(t, f)).not.toBeNull();
        else expect(rootTrunkPath(t, f)).toBeNull();
      }
    }
    // Ordem de desenho: raiz palatina ao fundo (P antes de MV/DV).
    expect(rootsInDrawOrder(tooth("27")).map((r) => r.id)).toEqual(["ROOT_P", "ROOT_MV", "ROOT_DV"]);
  });

  it("coroa bucal fica dentro do viewBox e respeita a inversão", () => {
    for (const code of ["27", "13", "11", "41", "36", "74"]) {
      const t = tooth(code);
      for (const view of ["VESTIBULAR", "LINGUAL"] as const) {
        const d = crownPathBuccal(t, view);
        const b = bbox(d);
        expect(b.minX).toBeGreaterThan(0);
        expect(b.maxX).toBeLessThan(64);
        expect(b.minY).toBeGreaterThan(0);
        expect(b.maxY).toBeLessThan(100);
      }
    }
    // Na vestibular superior a coroa (borda→CEJ) ocupa y de ~94-h*? até 94.
    const b11 = bbox(crownPathBuccal(tooth("11"), "VESTIBULAR"));
    expect(b11.maxY).toBeCloseTo(94, 0);
    const b41 = bbox(crownPathBuccal(tooth("41"), "VESTIBULAR"));
    expect(b41.minY).toBeCloseTo(6, 0);
  });

  it("zona principal da vista bucal: V na vestibular, P/L na palatina/lingual", () => {
    expect(mainBuccalFace(tooth("27"), "VESTIBULAR")).toBe("V");
    expect(mainBuccalFace(tooth("27"), "LINGUAL")).toBe("P");
    expect(mainBuccalFace(tooth("47"), "LINGUAL")).toBe("L");
    expect(buccalZones(tooth("27"), "VESTIBULAR").map((z) => z.face)).toEqual(["M", "D", "O", "CERVICAL"]);
    expect(buccalZones(tooth("13"), "VESTIBULAR").map((z) => z.face)).toEqual(["M", "D", "I", "CERVICAL"]);
  });
});

describe("vista oclusal / incisal (sem raízes nem parafuso de pé)", () => {
  it("tem 5 zonas clicáveis por grupo: anteriores V/P-L/M/D/I, pré-molares e molares V/P-L/M/D/O", () => {
    for (const code of ["11", "13", "21", "41", "51"]) {
      const faces = occlusalZones(tooth(code)).map((z) => z.face);
      expect(faces, code).toEqual(["M", "D", "I", "V", tooth(code).arch === "UPPER" ? "P" : "L"]);
    }
    for (const code of ["14", "24", "15", "25", "45", "35"]) {
      const faces = occlusalZones(tooth(code)).map((z) => z.face);
      expect(faces, code).toEqual(["M", "D", "V", "O", tooth(code).arch === "UPPER" ? "P" : "L"]);
    }
    for (const code of ["16", "26", "27", "36", "46", "37", "47"]) {
      const faces = occlusalZones(tooth(code)).map((z) => z.face);
      expect(faces, code).toEqual(["M", "D", "V", "O", tooth(code).arch === "UPPER" ? "P" : "L"]);
    }
  });

  it("mesial sempre aponta para a linha média e a vestibular para fora do arco", () => {
    // 27 (lado esquerdo do paciente, à direita da tela): mesial para -x; vestibular para cima (+y no
    // viewBox superior, onde y cresce para baixo? A face V é a borda superior do dente no arco superior).
    const f27 = occlusalFrame(tooth("27"));
    expect(f27.map(1, 0)[0]).toBeLessThan(AXIS_X);
    expect(f27.map(0, -1)[1]).toBeLessThan(50); // V do 27 fica acima do centro (fora do arco)
    // 17 (lado direito): mesial para +x.
    expect(occlusalFrame(tooth("17")).map(1, 0)[0]).toBeGreaterThan(AXIS_X);
    // 47: lado direito do paciente, inferior → V para baixo (fora do arco), mesial para +x.
    expect(occlusalFrame(tooth("47")).map(1, 0)[0]).toBeGreaterThan(AXIS_X);
    expect(occlusalFrame(tooth("47")).map(0, -1)[1]).toBeGreaterThan(50);
    // 37: lado esquerdo, inferior → V para baixo, mesial para -x.
    expect(occlusalFrame(tooth("37")).map(1, 0)[0]).toBeLessThan(AXIS_X);
    expect(occlusalFrame(tooth("37")).map(0, -1)[1]).toBeGreaterThan(50);
  });

  it("detalhes anatômicos: 4 cúspides em 27, 5 cúspides em 36/46, 4 em cruz em 37/47, ponte oblíqua em 16/26", () => {
    const d27 = occlusalDetails(tooth("27"));
    expect(d27.cusps).toHaveLength(4);
    expect(d27.grooves.length).toBeGreaterThanOrEqual(4);
    expect(d27.ridges).toHaveLength(0);
    const d16 = occlusalDetails(tooth("16"));
    expect(d16.cusps).toHaveLength(4);
    expect(d16.ridges).toHaveLength(2);
    expect(occlusalDetails(tooth("36")).cusps).toHaveLength(5);
    expect(occlusalDetails(tooth("46")).cusps).toHaveLength(5);
    expect(occlusalDetails(tooth("37")).cusps).toHaveLength(4);
    expect(occlusalDetails(tooth("47")).cusps).toHaveLength(4);
    expect(occlusalDetails(tooth("14")).cusps).toHaveLength(2);
    expect(occlusalDetails(tooth("13")).cingulum).toBeTruthy();
    expect(occlusalDetails(tooth("11")).cingulum).toBeTruthy();
  });

  it("contorno oclusal permanece na região central do viewBox (nunca desce como raiz)", () => {
    for (const code of ["11", "13", "14", "15", "16", "27", "36", "37", "46", "47", "51", "74", "85"]) {
      const b = bbox(occlusalCrownPath(tooth(code)));
      expect(b.minY, code).toBeGreaterThan(10);
      expect(b.maxY, code).toBeLessThan(90);
      expect(b.minX, code).toBeGreaterThan(8);
      expect(b.maxX, code).toBeLessThan(56);
    }
    // A tampa/hexágono do implante fica no centro do viewBox, sem parafuso lateral.
    const cap = occlusalImplantCap(tooth("13"));
    expect(cap.cx).toBeCloseTo(32, 4);
    expect(cap.cy).toBeCloseTo(50, 4);
    expect(cap.r).toBeLessThan(10);
  });

  it("rótulos de vista: incisal para anteriores, oclusal para posteriores, palatina/lingual por arco", () => {
    expect(viewShortLabel(tooth("13"), "OCLUSAL")).toBe("Incisal");
    expect(viewShortLabel(tooth("27"), "OCLUSAL")).toBe("Oclusal");
    expect(viewShortLabel(tooth("27"), "LINGUAL")).toBe("Palatina");
    expect(viewShortLabel(tooth("37"), "LINGUAL")).toBe("Lingual");
  });
});

describe("dentição: modo por idade e fileiras ordenadas", () => {
  it("auto-seleção: <6 decídua, 6–12 mista, >=13 permanente", () => {
    expect(dentitionForAge(0)).toBe("DECIDUOUS");
    expect(dentitionForAge(5)).toBe("DECIDUOUS");
    expect(dentitionForAge(5.9)).toBe("DECIDUOUS");
    expect(dentitionForAge(6)).toBe("MIXED");
    expect(dentitionForAge(9)).toBe("MIXED");
    expect(dentitionForAge(12)).toBe("MIXED");
    expect(dentitionForAge(12.9)).toBe("MIXED");
    expect(dentitionForAge(13)).toBe("PERMANENT");
    expect(dentitionForAge(40)).toBe("PERMANENT");
    // Sem data de nascimento: assume permanente (sempre alternável na barra).
    expect(dentitionForAge(null)).toBe("PERMANENT");
    expect(dentitionForAge(undefined)).toBe("PERMANENT");
    expect(dentitionForAge(Number.NaN)).toBe("PERMANENT");
  });

  it("Permanente (32): 16 superiores + 16 inferiores, da direita para a esquerda do paciente", () => {
    const rows = dentitionRows("PERMANENT");
    expect(rows.upperPermanent).toHaveLength(16);
    expect(rows.lowerPermanent).toHaveLength(16);
    expect(rows.upperDeciduous).toHaveLength(0);
    expect(rows.lowerDeciduous).toHaveLength(0);
    expect(rows.upperPermanent[0]).toBe("18");
    expect(rows.upperPermanent[15]).toBe("28");
    expect(rows.lowerPermanent[0]).toBe("48");
    expect(rows.lowerPermanent[15]).toBe("38");
    // Linha média entre 11|21 e 41|31.
    expect(rows.upperPermanent.slice(7, 9)).toEqual(["11", "21"]);
    expect(rows.lowerPermanent.slice(7, 9)).toEqual(["41", "31"]);
  });

  it("Decídua (20): 10 superiores + 10 inferiores centralizados na mesma linha média", () => {
    const rows = dentitionRows("DECIDUOUS");
    expect(rows.upperDeciduous).toHaveLength(10);
    expect(rows.lowerDeciduous).toHaveLength(10);
    expect(rows.upperPermanent).toHaveLength(0);
    expect(rows.lowerPermanent).toHaveLength(0);
    expect(rows.upperDeciduous.join(",")).toBe("55,54,53,52,51,61,62,63,64,65");
    expect(rows.lowerDeciduous.join(",")).toBe("85,84,83,82,81,71,72,73,74,75");
    expect(rows.upperDeciduous.slice(4, 6)).toEqual(["51", "61"]);
    expect(rows.lowerDeciduous.slice(4, 6)).toEqual(["81", "71"]);
  });

  it("Mista (52): superior permanente → superior decídua → inferior decídua → inferior permanente", () => {
    const rows = dentitionRows("MIXED");
    expect(rows.upperPermanent).toHaveLength(16);
    expect(rows.upperDeciduous).toHaveLength(10);
    expect(rows.lowerDeciduous).toHaveLength(10);
    expect(rows.lowerPermanent).toHaveLength(16);
    const total = new Set([
      ...rows.upperPermanent,
      ...rows.upperDeciduous,
      ...rows.lowerDeciduous,
      ...rows.lowerPermanent,
    ]);
    expect(total.size).toBe(52);
    expect(rows.upperPermanent[0]).toBe("18");
    expect(rows.upperDeciduous[0]).toBe("55");
    expect(rows.lowerDeciduous[0]).toBe("85");
    expect(rows.lowerPermanent[15]).toBe("38");
  });
});
