// Paleta e classificação de materiais usados pelo desenho vetorial, legenda, tooltip e PDF.
// As cores base das condições vêm de `lib/clinical.ts` (fonte única das 49 condições).
import { odontogramCondition } from "../../../lib/clinical";

export type RestorationKind = "RESINA" | "AMALGAMA" | "CIV" | "INLAY";

export const RESTORATION_KINDS: { id: RestorationKind; label: string; fill: string; stroke: string; hatch?: string }[] = [
  { id: "RESINA", label: "Resina composta", fill: "#60a5fa", stroke: "#1d4ed8" },
  { id: "AMALGAMA", label: "Amálgama", fill: "#94a3b8", stroke: "#334155", hatch: "#475569" },
  { id: "CIV", label: "CIV (ionômero de vidro)", fill: "#e7e5e4", stroke: "#78716c" },
  { id: "INLAY", label: "Inlay / Onlay", fill: "#fbbf24", stroke: "#b45309", hatch: "#d97706" },
];

export function restorationKind(material: string | null | undefined): RestorationKind {
  const m = (material ?? "").toLowerCase();
  if (m.includes("amalg")) return "AMALGAMA";
  if (m.includes("civ") || m.includes("ionômero") || m.includes("ionomero") || m.includes("vidro")) return "CIV";
  if (m.includes("inlay") || m.includes("onlay") || m.includes("cerâm") || m.includes("ceram") || m.includes("ouro") || m.includes("metal")) return "INLAY";
  return "RESINA";
}

export function restorationPalette(material: string | null | undefined): { fill: string; stroke: string; hatch?: string; label: string } {
  const kind = restorationKind(material);
  const found = RESTORATION_KINDS.find((k) => k.id === kind)!;
  return { fill: found.fill, stroke: found.stroke, hatch: found.hatch, label: found.label };
}

export type CrownMaterialKind = "CERAMICA" | "ZIRCONIA" | "EMAX" | "METALOCERAMICA" | "PROVISORIA";

export const CROWN_MATERIALS: { id: CrownMaterialKind; label: string; fill: string; stroke: string; collar?: string }[] = [
  { id: "CERAMICA", label: "Coroa total / cerâmica", fill: "#fefce8", stroke: "#a16207" },
  { id: "ZIRCONIA", label: "Zircônia", fill: "#f0f9ff", stroke: "#0369a1" },
  { id: "EMAX", label: "E-max / dissilicato", fill: "#fff7ed", stroke: "#c2410c" },
  { id: "METALOCERAMICA", label: "Metalocerâmica", fill: "#fef9ef", stroke: "#92400e", collar: "#94a3b8" },
  { id: "PROVISORIA", label: "Coroa provisória", fill: "#fde68a", stroke: "#b45309" },
];

export function crownMaterialKind(material: string | null | undefined, condition?: string | null): CrownMaterialKind {
  if (condition === "COROA_PROVISORIA") return "PROVISORIA";
  const m = (material ?? "").toLowerCase();
  if (m.includes("prov") || m.includes("acríl") || m.includes("acril")) return "PROVISORIA";
  if (m.includes("zirc")) return "ZIRCONIA";
  if (m.includes("e-max") || m.includes("emax") || m.includes("dissilicato") || m.includes("lítio") || m.includes("litio")) return "EMAX";
  if (m.includes("metal")) return "METALOCERAMICA";
  return "CERAMICA";
}

export function crownPalette(material: string | null | undefined, condition?: string | null) {
  const kind = crownMaterialKind(material, condition);
  return CROWN_MATERIALS.find((k) => k.id === kind)!;
}

/** Cor base da condição (mesma tabela do editor e do rodapé). */
export function conditionColor(condition: string): string {
  return odontogramCondition(condition).color;
}

/** Cores fixas de traços/realces que não dependem da condição. */
export const ART = {
  planned: "#2563eb",
  plannedSoft: "#60a5fa",
  executed: "#16a34a",
  addendum: "#d97706",
  endo: "#7c3aed",
  endoIndicated: "#dc2626",
  retreatment: "#d97706",
  post: "#64748b",
  lesion: "#dc2626",
  lesionFill: "#fecaca",
  implant: "#0d9488",
  implantFill: "#ccfbf1",
  implantPlanned: "#0891b2",
  cervical: "#fb7185",
  cervicalStroke: "#e11d48",
  perio: "#16a34a",
  bleeding: "#e11d48",
  furca: "#ea580c",
  incisalWear: "#fb923c",
  ghost: "#94a3b8",
  absentX: "#dc2626",
  metal: "#94a3b8",
  metalDark: "#475569",
  wire: "#475569",
  bracket: "#64748b",
  acrylic: "#f9a8d4",
} as const;

export const FACE_NAMES: Record<string, string> = {
  V: "Vestibular",
  P: "Palatina",
  L: "Lingual",
  M: "Mesial",
  D: "Distal",
  O: "Oclusal",
  I: "Incisal",
  CERVICAL: "Cervical",
  WHOLE: "Dente inteiro",
};
