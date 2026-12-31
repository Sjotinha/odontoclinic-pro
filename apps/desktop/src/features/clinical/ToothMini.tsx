import { toothArch, toothSide } from "../../lib/clinical";
import { cn } from "../../lib/cn";
import type { OdontogramEntry } from "../../lib/types";
import { toothDef } from "../odontogram/anatomy";
import { ToothSvg } from "../odontogram/ToothSvg";

/** Cria registros sintéticos apenas para pré-visualizar as faces indicadas no item de orçamento. */
function surfaceEntries(toothCode: string, surfaces: string[]): OdontogramEntry[] {
  const now = new Date(0).toISOString();
  return surfaces.map((surface, idx) => ({
    id: `budget-mini-${toothCode}-${surface}-${idx}`,
    patient_id: "",
    dentition: toothArch(toothCode) === "UPPER" ? "PERMANENT" : "PERMANENT",
    scope: "TOOTH",
    tooth_code: toothCode,
    surface: surface || null,
    condition: "RESTAURACAO",
    notes: null,
    source_budget_item_id: null,
    recorded_by_name: null,
    recorded_at: now,
    is_current: true,
    superseded_by_id: null,
    linked_items: [],
    phase: "INITIAL",
    layer: "CORONAL_FACE",
    target_part: surface || "WHOLE",
    material: "Resina",
    implant_state: null,
    origin: "CLINIC",
    entry_kind: "BASE",
    amends_entry_id: null,
    reason: null,
    source_evolution_id: null,
  }));
}

/**
 * Miniatura anatômica de um dente (FDI) com as faces indicadas no item de orçamento destacadas.
 * Reutiliza a mesma biblioteca vetorial do odontograma: vista vestibular (com raízes na orientação
 * correta do arco — raízes para cima no superior) + vista oclusal/incisal (mapa das 5 faces).
 * Sem faces (`surfaces` vazio) representa o dente inteiro. Apenas apresentação.
 */
export function ToothMini({
  toothCode,
  surfaces,
  className,
}: {
  toothCode: string;
  surfaces: string[];
  className?: string;
}) {
  const def = toothDef(toothCode);
  if (def) {
    const validFaces = surfaces.filter((s) => ["V", "P", "L", "M", "D", "O", "I"].includes(s));
    const entries = validFaces.length > 0 ? surfaceEntries(toothCode, validFaces) : [];
    const label = `Miniatura anatômica do dente ${toothCode}${
      validFaces.length === 0 ? " (dente inteiro)" : ` — faces ${validFaces.join(", ")}`
    }`;
    return (
      <span className={cn("inline-flex shrink-0 items-center justify-center gap-0.5", className)} title={label}>
        <ToothSvg
          tooth={def}
          entries={entries}
          view="VESTIBULAR"
          height={28}
          className="h-full w-auto"
          title={`${label} — vista vestibular`}
        />
        <ToothSvg
          tooth={def}
          entries={entries}
          view="OCLUSAL"
          height={28}
          className="h-full w-auto"
          title={`${label} — vista oclusal`}
        />
      </span>
    );
  }

  // Fallback geométrico para códigos fora do catálogo (não deve ocorrer em dados válidos).
  const upper = toothArch(toothCode) === "UPPER";
  const right = toothSide(toothCode) === "RIGHT";
  const top = upper ? "V" : "L";
  const bottom = upper ? "P" : "V";
  const left = right ? "D" : "M";
  const rightSide = right ? "M" : "D";
  const digit = Number(toothCode[1]);
  const center = digit >= 1 && digit <= 3 ? "I" : "O";
  const whole = surfaces.length === 0;
  const fill = (surface: string) => (surfaces.includes(surface) ? "var(--primary)" : "#ffffff");
  const stroke = "rgba(100,116,139,0.45)";
  return (
    <svg
      viewBox="0 0 24 24"
      role="img"
      aria-label={`Miniatura do dente ${toothCode}${whole ? " (dente inteiro)" : ` — faces ${surfaces.join(", ")}`}`}
      className={cn("shrink-0", className)}
    >
      <rect x="2" y="2" width="20" height="20" rx="5" fill={whole ? "var(--primary)" : "#ffffff"} fillOpacity={whole ? 0.22 : 1} stroke={whole ? "var(--primary)" : stroke} strokeWidth="1.2" />
      <polygon points="2,2 22,2 12,12" fill={fill(top)} stroke={stroke} strokeWidth="0.7" strokeLinejoin="round" />
      <polygon points="22,2 22,22 12,12" fill={fill(rightSide)} stroke={stroke} strokeWidth="0.7" strokeLinejoin="round" />
      <polygon points="22,22 2,22 12,12" fill={fill(bottom)} stroke={stroke} strokeWidth="0.7" strokeLinejoin="round" />
      <polygon points="2,22 2,2 12,12" fill={fill(left)} stroke={stroke} strokeWidth="0.7" strokeLinejoin="round" />
      <circle cx="12" cy="12" r="3.4" fill={fill(center)} stroke={stroke} strokeWidth="0.7" />
    </svg>
  );
}
