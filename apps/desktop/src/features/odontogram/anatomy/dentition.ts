// Modos de dentição do odontograma e seleção automática por idade.
// Nenhuma regra clínica vive aqui: apenas apresentação/ordenação das fileiras.
import {
  LOWER_DECIDUOUS,
  LOWER_PERMANENT,
  UPPER_DECIDUOUS,
  UPPER_PERMANENT,
} from "../../../lib/clinical";

export type DentitionMode = "PERMANENT" | "DECIDUOUS" | "MIXED";

export const DENTITION_OPTIONS: { id: DentitionMode; label: string; description: string }[] = [
  { id: "PERMANENT", label: "Permanente (32)", description: "32 dentes permanentes" },
  { id: "DECIDUOUS", label: "Decídua (20)", description: "20 dentes decíduos, centralizados e ampliados" },
  { id: "MIXED", label: "Mista (52)", description: "52 dentes: permanente + decídua nos dois arcos" },
];

/**
 * Dentição inicial sugerida pela idade do paciente:
 * `< 6` anos → decídua; `6–12` anos → mista; `>= 13` anos → permanente.
 * Sem data de nascimento, assume permanente. O usuário sempre pode alternar.
 */
export function dentitionForAge(ageYears: number | null | undefined): DentitionMode {
  if (ageYears === null || ageYears === undefined || Number.isNaN(ageYears)) return "PERMANENT";
  if (ageYears < 6) return "DECIDUOUS";
  if (ageYears < 13) return "MIXED";
  return "PERMANENT";
}

/** Fileiras (da direita do paciente para a esquerda) por modo de dentição. */
export function dentitionRows(mode: DentitionMode): {
  upperPermanent: string[];
  upperDeciduous: string[];
  lowerDeciduous: string[];
  lowerPermanent: string[];
} {
  if (mode === "PERMANENT") {
    return {
      upperPermanent: UPPER_PERMANENT,
      upperDeciduous: [],
      lowerDeciduous: [],
      lowerPermanent: LOWER_PERMANENT,
    };
  }
  if (mode === "DECIDUOUS") {
    return {
      upperPermanent: [],
      upperDeciduous: UPPER_DECIDUOUS,
      lowerDeciduous: LOWER_DECIDUOUS,
      lowerPermanent: [],
    };
  }
  // Mista: superior permanente → superior decídua → linha oclusal → inferior decídua → inferior permanente.
  return {
    upperPermanent: UPPER_PERMANENT,
    upperDeciduous: UPPER_DECIDUOUS,
    lowerDeciduous: LOWER_DECIDUOUS,
    lowerPermanent: LOWER_PERMANENT,
  };
}
