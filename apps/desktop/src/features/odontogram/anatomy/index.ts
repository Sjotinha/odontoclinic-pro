// Catálogo anatômico canônico dos 52 dentes (compartilhado com o renderizador PDF em Rust).
// A biblioteca vetorial fica em `./geometry` e é consumida por `ToothSvg`, `ToothMini`,
// pela legenda e pelo PDF vetorial — uma única fonte de verdade para proporções e orientação.
import raw from "@shared/odontogram/anatomy.json";
import { odontogramTargetLabel } from "../../../lib/cfo";

export interface RootDef {
  id: string;
  label: string;
  /** Deslocamento mesial-positivo em relação ao eixo axial do dente (espelhado por lado). */
  x: number;
  w: number;
  length: number;
  /** Curvatura apical para distal (magnitude, espelhada por lado). */
  curve: number;
}

export interface CrownDef {
  w: number;
  h: number;
  shape: string;
}

export interface ToothDef {
  code: string;
  name: string;
  short: string;
  dentition: string;
  quadrant: number;
  number: number;
  arch: string;
  side: string;
  group: string;
  crown: CrownDef;
  roots: RootDef[];
}

export interface AnatomyFile {
  version: number;
  source: string;
  viewBox: { width: number; height: number; centerX: number; occlusalCenterY: number };
  teeth: Record<string, ToothDef>;
}

export const ANATOMY = raw as unknown as AnatomyFile;

export function toothDef(code: string): ToothDef | undefined {
  return ANATOMY.teeth[code];
}

/** Rótulo rico: `27 — Segundo Molar Superior Esquerdo`. */
export function toothLabel(code: string): string {
  const t = ANATOMY.teeth[code];
  return t ? `${code} — ${t.name}` : code;
}

export function toothName(code: string): string {
  return ANATOMY.teeth[code]?.name ?? code;
}

/** `+1` para quadrantes 1/4/5/8 (lado direito do paciente = esquerda da tela); `-1` para 2/3/6/7. */
export function toothMirror(tooth: ToothDef): 1 | -1 {
  return tooth.side === "RIGHT" ? 1 : -1;
}

export function isUpper(tooth: ToothDef): boolean {
  return tooth.arch === "UPPER";
}

export function isDeciduous(tooth: ToothDef): boolean {
  return tooth.dentition === "DECIDUOUS";
}

/** Face proximal interna (palatina no superior, lingual no inferior). */
export function innerFaceOf(tooth: ToothDef): "P" | "L" {
  return tooth.arch === "UPPER" ? "P" : "L";
}

/** Alvos anatômicos oferecidos no editor para a camada selecionada. */
export function targetOptionsForTooth(code: string, layer: string): { value: string; label: string }[] {
  const tooth = toothDef(code);
  if (!tooth) return [{ value: "WHOLE", label: odontogramTargetLabel("WHOLE") }];
  let targets: string[];
  if (layer === "ROOT_ENDO" || layer === "IMPLANT") {
    if (tooth.roots.length <= 1) {
      targets = ["ROOT_ALL"];
    } else {
      targets = ["ROOT_ALL", ...tooth.roots.map((r) => r.id)];
    }
  } else if (layer === "CORONAL_FACE" || layer === "PROSTHESIS") {
    targets =
      layer === "PROSTHESIS"
        ? ["WHOLE", "V", "L", "P", "M", "D", "O", "I"]
        : ["WHOLE", "V", "L", "P", "M", "D", "O", "I", "CERVICAL"];
  } else {
    targets = ["WHOLE"];
  }
  return targets.map((value) => ({ value, label: targetLabelForTooth(value, tooth) }));
}

/** Nome do alvo anatômico ciente do arco (palatina no superior, lingual no inferior). */
export function targetLabelForTooth(target: string, tooth?: ToothDef): string {
  if (target === "P" && tooth && tooth.arch === "LOWER") return "Lingual";
  if (target === "L" && tooth && tooth.arch === "UPPER") return "Palatina";
  if (target === "P/L" && tooth) return tooth.arch === "UPPER" ? "Palatina" : "Lingual";
  return odontogramTargetLabel(target);
}

export type ToothView = "VESTIBULAR" | "OCLUSAL" | "LINGUAL";

export const TOOTH_VIEWS: { id: ToothView; label: string; short: string }[] = [
  { id: "VESTIBULAR", label: "Vista vestibular", short: "Vestibular" },
  { id: "OCLUSAL", label: "Vista oclusal / incisal", short: "Oclusal" },
  { id: "LINGUAL", label: "Vista lingual / palatina", short: "Palatina/Lingual" },
];

export function viewShortLabel(tooth: ToothDef, view: ToothView): string {
  if (view === "VESTIBULAR") return "Vestibular";
  if (view === "OCLUSAL") return tooth.number <= 3 ? "Incisal" : "Oclusal";
  return tooth.arch === "UPPER" ? "Palatina" : "Lingual";
}

export * from "./geometry";
export * from "./palette";
