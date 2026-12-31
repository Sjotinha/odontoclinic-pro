// Desenho SVG anatômico dos 52 dentes (coroa + raízes) nas 3 vistas reais, com as camadas
// clínicas combinadas na ordem: Presença → Raízes/Endodontia → Implante → Faces coronárias →
// Prótese/Coroa → Ortodontia/Periodontal/Posição. Espelha o renderizador PDF em Rust
// (`crates/application/src/odontogram_art.rs`) e consome o catálogo `shared/odontogram/anatomy.json`.
import { useId, useState, type CSSProperties, type MouseEvent as ReactMouseEvent, type ReactNode } from "react";
import { cn } from "../../lib/cn";
import type { OdontogramEntry } from "../../lib/types";
import {
  AXIS_X,
  buccalFrame,
  buccalZones,
  crownPathBuccal,
  innerFaceOf,
  isFlippedView,
  mainBuccalFace,
  occlusalCrownPath,
  occlusalDetails,
  occlusalFrame,
  occlusalImplantCap,
  occlusalZones,
  rootGeometry,
  rootsInDrawOrder,
  rootTrunkPath,
  type BuccalFrame,
  type OcclusalFrame,
  type Pt,
  type ToothDef,
  type ToothView,
} from "./anatomy";
import { ART, FACE_NAMES, conditionColor, crownPalette, restorationPalette } from "./anatomy/palette";

const VB_W = 64;
const VB_H = 100;

export interface ToothPartInfo {
  kind: "face" | "root" | "crown";
  target: string;
  label: string;
  face?: string;
  rootId?: string;
}

export interface ToothSvgProps {
  tooth: ToothDef;
  entries: OdontogramEntry[];
  view: ToothView;
  width?: number;
  height?: number;
  className?: string;
  style?: CSSProperties;
  title?: string;
  selected?: boolean;
  showAbsentOutline?: boolean;
  hovered?: boolean;
  highlightTarget?: string | null;
  interactive?: boolean;
  onPartHover?: (info: ToothPartInfo | null, evt?: ReactMouseEvent) => void;
  onPartClick?: (info: ToothPartInfo) => void;
}

// ---------------------------------------------------------------------------
// Cores / pintura
// ---------------------------------------------------------------------------

interface ZonePaint {
  fill: string;
  fillOpacity: number;
  stroke: string;
  strokeWidth: number;
  dash?: string;
  hatch?: "blue" | "red" | "amber" | "teal" | "silver";
}

function facePaint(entry: OdontogramEntry): ZonePaint {
  const cond = entry.condition;
  const planned = entry.phase === "PLANNED";
  const executed = entry.phase === "EXECUTED";
  let fill = conditionColor(cond);
  let fillOpacity = 0.55;
  let stroke = fill;
  let strokeWidth = 0.9;
  let dash: string | undefined;
  let hatch: ZonePaint["hatch"];
  switch (cond) {
    case "RESTAURACAO": {
      const p = restorationPalette(entry.material);
      fill = p.fill;
      stroke = p.stroke;
      fillOpacity = 0.9;
      break;
    }
    case "RESTAURACAO_PROVISORIA":
      fill = "#93c5fd";
      stroke = "#2563eb";
      fillOpacity = 0.72;
      dash = "3 2";
      break;
    case "RESTAURACAO_PLANEJADA":
      fill = "#dbeafe";
      stroke = ART.planned;
      fillOpacity = 0.7;
      dash = "3 2";
      hatch = "blue";
      break;
    case "RESTAURACAO_DEFICIENTE":
      fill = "#fdba74";
      stroke = "#dc2626";
      fillOpacity = 0.88;
      dash = "2.4 1.8";
      strokeWidth = 1.35;
      break;
    case "SELANTE":
      fill = "#22d3ee";
      stroke = "#0891b2";
      fillOpacity = 0.36;
      dash = "2 1.6";
      break;
    case "FACETA":
      fill = "#fde68a";
      stroke = "#d97706";
      fillOpacity = 0.58;
      break;
    case "FRATURA":
      fill = "#be123c";
      stroke = "#be123c";
      fillOpacity = 0.2;
      break;
    case "DESGASTE":
      fill = ART.cervical;
      stroke = ART.cervicalStroke;
      fillOpacity = 0.8;
      break;
    case "CARIE_CERVICAL":
      fill = "#dc2626";
      stroke = "#b91c1c";
      fillOpacity = 0.62;
      break;
    case "CARIE":
    case "CARIE_RECIDIVANTE":
      fill = "#dc2626";
      stroke = "#b91c1c";
      fillOpacity = 0.6;
      break;
    case "OUTRO":
      fill = "#a855f7";
      stroke = "#7e22ce";
      fillOpacity = 0.45;
      break;
    default:
      fill = conditionColor(cond);
      stroke = fill;
      fillOpacity = 0.5;
  }
  if (planned) {
    fill = "#dbeafe";
    fillOpacity = 0.5;
    hatch = "blue";
    stroke = ART.planned;
    dash = "3 2";
    strokeWidth = 1.15;
  }
  if (executed) {
    stroke = ART.executed;
    strokeWidth = Math.max(strokeWidth, 1.3);
    dash = undefined;
  }
  return { fill, fillOpacity, stroke, strokeWidth, dash, hatch };
}

function isCervicalBand(entry: OdontogramEntry): boolean {
  return entry.condition === "DESGASTE" || entry.condition === "CARIE_CERVICAL" || entry.target_part === "CERVICAL";
}

function matchFace(target: string, face: string): boolean {
  if (target === face) return true;
  if ((target === "O" || target === "I") && (face === "O" || face === "I")) return true;
  if ((target === "P" || target === "L") && (face === "P" || face === "L")) return true;
  return false;
}

function hitsRoot(entry: OdontogramEntry, rootId: string): boolean {
  return entry.target_part === "ROOT_ALL" || entry.target_part === rootId;
}

function mobilityDegree(entry: OdontogramEntry): number {
  const txt = `${entry.notes ?? ""} ${entry.material ?? ""}`.toUpperCase();
  if (/\bIII\b|\b3\b/.test(txt)) return 3;
  if (/\bII\b|\b2\b/.test(txt)) return 2;
  return 1;
}

const IMPLANT_STATES = new Set(["PLANNED", "SUBMERGED", "HEALING_ABUTMENT", "PROVISIONAL_CROWN", "FINAL_CROWN", "PROTOCOL"]);
const BRIDGE_CONDS = new Set(["PONTE_PILAR", "PONTICO", "CONECTOR", "PPR", "PT"]);

function resolveImplantState(entry: OdontogramEntry, hasCrown: boolean, hasProvisional: boolean): string {
  if (entry.implant_state && IMPLANT_STATES.has(entry.implant_state)) return entry.implant_state;
  if (entry.phase === "PLANNED") return "PLANNED";
  if (hasCrown) return hasProvisional ? "PROVISIONAL_CROWN" : "FINAL_CROWN";
  return "SUBMERGED";
}

const IMPLANT_STAGE_RANK: Record<string, number> = {
  PLANNED: 0,
  SUBMERGED: 1,
  HEALING_ABUTMENT: 2,
  PROVISIONAL_CROWN: 3,
  FINAL_CROWN: 4,
  PROTOCOL: 5,
};

/**
 * Entre várias entradas de implante do mesmo dente (ex.: submerso na fase inicial e coroa
 * final na executada), o desenho mostra sempre o estágio mais avançado. Assim a grade em
 * "Comparar" (que empilha as fases) e o drawer (que recebe todas as fases do dente) exibem
 * exatamente o mesmo estado — o mais recente/avançado do tratamento.
 */
function resolveImplantEntry(
  implants: OdontogramEntry[],
  hasCrown: boolean,
  hasProvisional: boolean,
): OdontogramEntry | undefined {
  let best: OdontogramEntry | undefined;
  let bestKey = -1;
  for (const e of implants) {
    const state = resolveImplantState(e, hasCrown, hasProvisional);
    const rank = IMPLANT_STAGE_RANK[state] ?? 0;
    const key = rank * 2 + (e.phase === "PLANNED" ? 0 : 1);
    if (key >= bestKey) {
      best = e;
      bestKey = key;
    }
  }
  return best;
}

// ---------------------------------------------------------------------------
// Componente
// ---------------------------------------------------------------------------

export function ToothSvg({
  tooth,
  entries,
  view,
  width,
  height,
  className,
  style,
  title,
  selected = false,
  showAbsentOutline = false,
  hovered = false,
  highlightTarget = null,
  interactive = false,
  onPartHover,
  onPartClick,
}: ToothSvgProps) {
  const rawId = useId();
  const uid = rawId.replace(/[^a-zA-Z0-9]/g, "");
  const [hoverPart, setHoverPart] = useState<string | null>(null);

  const w = width ?? (height ? (height * VB_W) / VB_H : 40);
  const hgt = height ?? (w * VB_H) / VB_W;

  const byLayer = (layer: string) => entries.filter((e) => (e.layer || "PRESENCE") === layer);
  const presence = byLayer("PRESENCE");
  const rootEndo = byLayer("ROOT_ENDO");
  const implants = byLayer("IMPLANT");
  const coronal = byLayer("CORONAL_FACE");
  const prosth = byLayer("PROSTHESIS");
  const ortho = byLayer("ORTHO_PERIO");

  const absent = presence.some((e) => e.condition === "AUSENTE" || e.condition === "EXODONTIA");
  const residual = presence.some((e) => e.condition === "RAIZ_RESIDUAL");
  const included = presence.some((e) => e.condition === "INCLUSO" || e.condition === "SEMI_INCLUSO");
  const exodontia = entries.some((e) => e.condition === "EXODONTIA_INDICADA");

  const hasImplant = implants.length > 0;
  const crownProsth = prosth.filter((e) => !BRIDGE_CONDS.has(e.condition));
  const hasCrownProsth = crownProsth.length > 0;
  const hasProvisional = crownProsth.some((e) => e.condition === "COROA_PROVISORIA");
  const implantEntry = hasImplant ? resolveImplantEntry(implants, hasCrownProsth, hasProvisional) : undefined;
  const implantState =
    hasImplant && implantEntry ? resolveImplantState(implantEntry, hasCrownProsth, hasProvisional) : null;
  const implantPlanned =
    hasImplant && implantEntry !== undefined && (implantEntry.phase === "PLANNED" || implantState === "PLANNED");
  const implantHasCrown = implantState === "PROVISIONAL_CROWN" || implantState === "FINAL_CROWN" || implantState === "PROTOCOL";
  const pontic = prosth.some((e) => e.condition === "PONTICO");
  const bridgePillar = prosth.some((e) => e.condition === "PONTE_PILAR");
  const connectorOnly = prosth.some((e) => e.condition === "CONECTOR");
  const ppr = prosth.some((e) => e.condition === "PPR");
  const pt = prosth.some((e) => e.condition === "PT");

  const crownVisible = !absent && !residual && (!hasImplant || implantHasCrown);
  const showGhost = absent && (showAbsentOutline || hovered);
  const showNaturalRoots = !absent && !hasImplant && view !== "OCLUSAL";
  const drawProsthCrown = hasCrownProsth || implantHasCrown || pontic;
  const drawBracket = ortho.some((e) => e.condition === "ORTODONTIA") && crownVisible;
  const drawRetention = ortho.some((e) => e.condition === "CONTENCAO") && crownVisible;

  // Inclinação/giroversão/inclusão
  const giro = ortho.some((e) => e.condition === "GIROVERSIA");
  const inclMesial = ortho.some((e) => e.condition === "INCLINACAO_MESIAL");
  const inclDistal = ortho.some((e) => e.condition === "INCLINACAO_DISTAL");
  const tiltDeg = view === "OCLUSAL" ? 0 : inclMesial ? 14 : inclDistal ? -14 : included ? 17 : 0;
  const occlusalRot = view === "OCLUSAL" && giro ? 24 : 0;

  const isOcclusal = view === "OCLUSAL";
  const bFrame: BuccalFrame | null = isOcclusal ? null : buccalFrame(tooth, view, tiltDeg);
  const oFrame: OcclusalFrame | null = isOcclusal ? occlusalFrame(tooth, occlusalRot) : null;

  const crownD = isOcclusal ? occlusalCrownPath(tooth, occlusalRot) : crownPathBuccal(tooth, view, tiltDeg);
  const clipId = `${uid}-crown`;
  const gradEnamel = `${uid}-enamel`;
  const gradRoot = `${uid}-root`;
  const gradResidual = `${uid}-residual`;
  const gradMetal = `${uid}-metal`;
  const pat = (k: NonNullable<ZonePaint["hatch"]>) => `${uid}-hatch-${k}`;

  // -------------------------------------------------------------------------
  // Helpers de interação
  // -------------------------------------------------------------------------
  const partHover = (info: ToothPartInfo | null, evt?: ReactMouseEvent) => {
    if (!interactive) return;
    setHoverPart(info ? `${info.kind}:${info.target}` : null);
    onPartHover?.(info, evt);
  };
  const partClick = (info: ToothPartInfo) => {
    if (!interactive) return;
    onPartClick?.(info);
  };
  const faceInfo = (face: string): ToothPartInfo => ({
    kind: "face",
    target: face,
    face,
    label: `Face ${FACE_NAMES[face] ?? face}`,
  });
  const rootInfo = (rootId: string, label: string): ToothPartInfo => ({
    kind: "root",
    target: rootId,
    rootId,
    label: label || "Raiz",
  });

  const isHighlight = (target: string) => highlightTarget === target;

  // -------------------------------------------------------------------------
  // Partes
  // -------------------------------------------------------------------------
  const defs: ReactNode[] = [
    <linearGradient key="g-enamel" id={gradEnamel} x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" style={{ stopColor: "var(--od-enamel-1, #ffffff)" }} />
      <stop offset="100%" style={{ stopColor: "var(--od-enamel-2, #eef2f7)" }} />
    </linearGradient>,
    <linearGradient key="g-root" id={gradRoot} x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" style={{ stopColor: "var(--od-root-1, #fdf8f1)" }} />
      <stop offset="100%" style={{ stopColor: "var(--od-root-2, #eedfca)" }} />
    </linearGradient>,
    <linearGradient key="g-res" id={gradResidual} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stopColor="#7f1d1d" />
      <stop offset="45%" stopColor="#dc2626" />
      <stop offset="100%" stopColor="#fecaca" />
    </linearGradient>,
    <linearGradient key="g-metal" id={gradMetal} x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stopColor="#e2e8f0" />
      <stop offset="55%" stopColor="#cbd5e1" />
      <stop offset="100%" stopColor="#94a3b8" />
    </linearGradient>,
    <pattern key="p-blue" id={pat("blue")} width="4.4" height="4.4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <line x1="0" y1="0" x2="0" y2="4.4" stroke={ART.planned} strokeWidth="1.25" />
    </pattern>,
    <pattern key="p-red" id={pat("red")} width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <line x1="0" y1="0" x2="0" y2="4" stroke={ART.lesion} strokeWidth="1.2" />
    </pattern>,
    <pattern key="p-amber" id={pat("amber")} width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <line x1="0" y1="0" x2="0" y2="4" stroke={ART.retreatment} strokeWidth="1.2" />
    </pattern>,
    <pattern key="p-teal" id={pat("teal")} width="4.4" height="4.4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <line x1="0" y1="0" x2="0" y2="4.4" stroke={ART.implant} strokeWidth="1.2" />
    </pattern>,
    <pattern key="p-silver" id={pat("silver")} width="3.8" height="3.8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <line x1="0" y1="0" x2="0" y2="3.8" stroke="#475569" strokeWidth="1.1" />
    </pattern>,
    <clipPath key="clip" id={clipId}>
      <path d={crownD} />
    </clipPath>,
  ];

  const parts: ReactNode[] = [];

  // ---- Contorno fantasma (ausente) ---------------------------------------
  if (showGhost) {
    const ghostStyle = {
      fill: "none",
      stroke: "var(--od-ghost, #94a3b8)",
      strokeWidth: 1.3,
      strokeDasharray: "3.2 2.4",
      opacity: 0.8,
    } as const;
    if (!isOcclusal && bFrame) {
      for (const root of rootsInDrawOrder(tooth)) {
        parts.push(<path key={`ghost-r-${root.id}`} d={rootGeometry(root, tooth, bFrame).outline} {...ghostStyle} />);
      }
    }
    parts.push(<path key="ghost-c" d={crownD} {...ghostStyle} />);
  }

  // ---- 1/2. Raízes naturais + endodontia ---------------------------------
  const rootGeos =
    !isOcclusal && bFrame && showNaturalRoots
      ? rootsInDrawOrder(tooth).map((root) => rootGeometry(root, tooth, bFrame))
      : [];

  if (rootGeos.length > 0 && bFrame) {
    const trunk = rootTrunkPath(tooth, bFrame);
    if (trunk) {
      parts.push(
        <path
          key="trunk"
          d={trunk}
          fill={residual ? `url(#${gradResidual})` : `url(#${gradRoot})`}
          stroke={residual ? "#7f1d1d" : "var(--od-root-stroke, #6b5a48)"}
          strokeWidth={1}
          strokeLinejoin="round"
          strokeDasharray={included ? "3 2" : undefined}
        />,
      );
    }
    for (const geo of rootGeos) {
      const rootId = geo.root.id;
      const hits = rootEndo.filter((e) => hitsRoot(e, rootId));
      const hasEndoFill = hits.some((e) =>
        ["ENDODONTIA", "RETRATAMENTO_ENDODONTICO", "NECROSE_PULPAR", "ENDODONTIA_INDICADA"].includes(e.condition),
      );
      const endoCond = hits.find((e) => ["RETRATAMENTO_ENDODONTICO", "ENDODONTIA", "NECROSE_PULPAR", "ENDODONTIA_INDICADA"].includes(e.condition));
      const rootFill = residual ? `url(#${gradResidual})` : `url(#${gradRoot})`;
      const rootStroke = residual ? "#7f1d1d" : "var(--od-root-stroke, #6b5a48)";
      parts.push(
        <path
          key={`root-${rootId}`}
          d={geo.outline}
          fill={rootFill}
          stroke={rootStroke}
          strokeWidth={1}
          strokeLinejoin="round"
          strokeDasharray={included ? "3 2" : undefined}
        />,
      );
      if (hasEndoFill && endoCond && !residual) {
        parts.push(
          <path
            key={`root-tint-${rootId}`}
            d={geo.outline}
            fill={conditionColor(endoCond.condition)}
            fillOpacity={0.24}
            stroke={conditionColor(endoCond.condition)}
            strokeWidth={0.7}
            strokeOpacity={0.6}
          />,
        );
      }
      if (residual) {
        // Topo cervical escurecido da raiz residual.
        const top = geo.centerAt(0.05);
        const base = geo.centerAt(0.0);
        parts.push(
          <line
            key={`root-res-cap-${rootId}`}
            x1={base[0] - geo.root.w * 0.42}
            y1={base[1]}
            x2={base[0] + geo.root.w * 0.42}
            y2={base[1]}
            stroke="#450a0a"
            strokeWidth={2.6}
            strokeLinecap="round"
            opacity={0.85}
          />,
        );
        void top;
      }

      // Canal / endodontia por condição
      for (const e of hits) {
        const k = `${rootId}-${e.id}`;
        if (e.condition === "ENDODONTIA") {
          if (e.phase === "PLANNED") {
            parts.push(
              <path key={`endo-${k}`} d={geo.canal} fill="none" stroke={ART.planned} strokeWidth={1.7} strokeDasharray="3 2.2" strokeLinecap="round" />,
            );
          } else {
            parts.push(
              <path key={`endo-${k}`} d={geo.canal} fill="none" stroke={ART.endo} strokeWidth={1.9} strokeLinecap="round" />,
            );
          }
        } else if (e.condition === "ENDODONTIA_INDICADA" || e.condition === "NECROSE_PULPAR") {
          parts.push(
            <path key={`endo-ind-${k}`} d={geo.canal} fill="none" stroke={ART.endoIndicated} strokeWidth={1.7} strokeDasharray="2.6 2" strokeLinecap="round" />,
          );
        } else if (e.condition === "RETRATAMENTO_ENDODONTICO") {
          parts.push(
            <path key={`retr-a-${k}`} d={geo.canal} fill="none" stroke={ART.retreatment} strokeWidth={1.5} strokeLinecap="round" />,
            <path
              key={`retr-b-${k}`}
              d={geo.canal}
              fill="none"
              stroke={ART.retreatment}
              strokeWidth={1.2}
              strokeDasharray="1.5 1.4"
              strokeLinecap="round"
              transform="translate(1.5 0)"
            />,
          );
        } else if (e.condition === "PINO") {
          const p0 = bFrame.map(0, tooth.crown.h * 0.42);
          const p1 = geo.centerAt(0.58);
          parts.push(
            <line key={`post-${k}`} x1={p0[0]} y1={p0[1]} x2={p1[0]} y2={p1[1]} stroke={ART.metalDark} strokeWidth={3} strokeLinecap="round" />,
            <line key={`post-in-${k}`} x1={p0[0]} y1={p0[1]} x2={p1[0]} y2={p1[1]} stroke="#e2e8f0" strokeWidth={1.3} strokeLinecap="round" />,
            <path key={`post-canal-${k}`} d={geo.canal} fill="none" stroke={ART.endo} strokeWidth={1.5} strokeLinecap="round" />,
          );
          const c0 = bFrame.map(-4.5, tooth.crown.h - 9);
          const c1 = bFrame.map(4.5, tooth.crown.h - 3.5);
          const x = Math.min(c0[0], c1[0]);
          const y = Math.min(c0[1], c1[1]);
          parts.push(
            <rect key={`post-core-${k}`} x={x} y={y} width={Math.abs(c1[0] - c0[0])} height={Math.abs(c1[1] - c0[1])} rx={1.4} fill="#cbd5e1" stroke={ART.metalDark} strokeWidth={0.8} />,
          );
        } else if (e.condition === "LESAO_PERIAPICAL" || e.condition === "FISTULA" || e.condition === "ABSCESSO") {
          const apex = geo.apex;
          parts.push(
            <circle key={`apex-${k}`} cx={apex[0]} cy={apex[1]} r={5.2} fill={ART.lesionFill} fillOpacity={0.62} stroke={ART.lesion} strokeWidth={1} strokeDasharray="2 1.5" />,
          );
          if (e.condition === "FISTULA") {
            const dir = bFrame.flipped ? -1 : 1;
            parts.push(
              <path
                key={`fistula-${k}`}
                d={`M ${apex[0]} ${apex[1]} Q ${apex[0] + 6} ${apex[1] + dir * 6} ${apex[0] + 3} ${apex[1] + dir * 13}`}
                fill="none"
                stroke={ART.lesion}
                strokeWidth={1.3}
                strokeDasharray="2 1.4"
                strokeLinecap="round"
              />,
            );
          }
        } else if (e.condition === "FRATURA_RADICULAR") {
          const c = geo.centerAt(0.46);
          parts.push(
            <path
              key={`frat-${k}`}
              d={`M ${c[0] - 5} ${c[1] + 1} L ${c[0] - 2.6} ${c[1] - 1.3} L ${c[0] - 0.4} ${c[1] + 1.2} L ${c[0] + 2} ${c[1] - 1.3} L ${c[0] + 5} ${c[1] + 0.8}`}
              fill="none"
              stroke="#be123c"
              strokeWidth={1.5}
              strokeLinecap="round"
              strokeLinejoin="round"
            />,
          );
        } else if (e.condition === "APICECTOMIA") {
          const apex = geo.apex;
          parts.push(
            <ellipse key={`apic-${k}`} cx={apex[0]} cy={apex[1]} rx={4.2} ry={2.2} fill="#ede9fe" stroke={ART.endo} strokeWidth={1.2} />,
            <line key={`apic-l-${k}`} x1={apex[0] - 4.6} y1={apex[1]} x2={apex[0] + 4.6} y2={apex[1]} stroke={ART.endo} strokeWidth={1.6} strokeLinecap="round" />,
          );
        }
      }
    }
  }

  // Pulpotomia / pino em dentes sem raiz natural (ou vista oclusal): câmara pulpar
  if (!absent && !hasImplant && rootEndo.length > 0) {
    const pulpo = rootEndo.find((e) => e.condition === "PULPOTOMIA");
    if (pulpo) {
      if (isOcclusal && oFrame) {
        const p = oFrame.map(0, 0);
        parts.push(<circle key="pulpo-o" cx={p[0]} cy={p[1]} r={4.2} fill={ART.endo} fillOpacity={0.72} stroke="#5b21b6" strokeWidth={1} />);
      } else if (bFrame) {
        const c = bFrame.map(0, tooth.crown.h - 6);
        parts.push(<ellipse key="pulpo-b" cx={c[0]} cy={c[1]} rx={4.6} ry={3.2} fill={ART.endo} fillOpacity={0.72} stroke="#5b21b6" strokeWidth={1} />);
      }
    }
  }

  // ---- 3. Implante ---------------------------------------------------------
  if (hasImplant) {
    if (isOcclusal) {
      if (!implantHasCrown) {
        const cap = occlusalImplantCap(tooth, occlusalRot);
        const hex = Array.from({ length: 6 }, (_, i) => {
          const a = (Math.PI / 3) * i + Math.PI / 6;
          return [cap.cx + cap.r * Math.cos(a), cap.cy + cap.r * Math.sin(a)] as Pt;
        });
        const hexD = `M ${hex.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`;
        parts.push(
          <g key="implant-cap">
            <path
              d={hexD}
              fill={implantPlanned ? "#cffafe" : `url(#${gradMetal})`}
              fillOpacity={implantPlanned ? 0.55 : 1}
              stroke={implantPlanned ? ART.implantPlanned : "#334155"}
              strokeWidth={1.6}
              strokeDasharray={implantPlanned ? "3 2" : undefined}
              strokeLinejoin="round"
            />
            <circle
              cx={cap.cx}
              cy={cap.cy}
              r={3.4}
              fill={implantPlanned ? "#e0f2fe" : "#94a3b8"}
              stroke={implantPlanned ? ART.implantPlanned : "#334155"}
              strokeWidth={1.1}
            />
            <circle cx={cap.cx} cy={cap.cy} r={1.2} fill="#475569" />
          </g>,
        );
      }
    } else if (bFrame) {
      const h = tooth.crown.h;
      const L = Math.max(24, Math.min(34, tooth.crown.w * 1.12));
      const y0 = h - 2;
      const m = bFrame.map;
      const bodyPts: Pt[] = [
        m(-4.7, y0),
        m(4.7, y0),
        m(3.5, y0 + L * 0.55),
        m(2.2, y0 + L * 0.9),
        m(0, y0 + L),
        m(-2.2, y0 + L * 0.9),
        m(-3.5, y0 + L * 0.55),
      ];
      const bodyD = `M ${bodyPts.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`;
      const stroke = implantPlanned ? ART.implantPlanned : "#0f766e";
      parts.push(
        <g key="implant">
          <path
            d={bodyD}
            fill={implantPlanned ? "#cffafe" : `url(#${gradMetal})`}
            fillOpacity={implantPlanned ? 0.4 : 1}
            stroke={stroke}
            strokeWidth={1.3}
            strokeDasharray={implantPlanned ? "3 2" : undefined}
            strokeLinejoin="round"
          />
          {[0.14, 0.27, 0.4, 0.53, 0.66, 0.79].map((t, i) => {
            const hw = 4.5 - 2.1 * t;
            const yy = y0 + L * t;
            const a = m(-hw, yy);
            const b = m(hw, yy + 1.3);
            return (
              <line
                key={`thread-${i}`}
                x1={a[0]}
                y1={a[1]}
                x2={b[0]}
                y2={b[1]}
                stroke={stroke}
                strokeWidth={0.95}
                strokeLinecap="round"
                opacity={implantPlanned ? 0.75 : 0.95}
              />
            );
          })}
          {/* Plataforma */}
          {(() => {
            const pl: Pt[] = [m(-6.2, y0 - 2.4), m(6.2, y0 - 2.4), m(6.2, y0 + 0.6), m(-6.2, y0 + 0.6)];
            return (
              <path
                d={`M ${pl.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`}
                fill={implantPlanned ? "#e0f2fe" : `url(#${gradMetal})`}
                stroke={stroke}
                strokeWidth={1.1}
                strokeDasharray={implantPlanned ? "3 2" : undefined}
                strokeLinejoin="round"
              />
            );
          })()}
          {implantState === "SUBMERGED" ? (
            (() => {
              const cap: Pt[] = [m(-3.3, y0 - 6.4), m(3.3, y0 - 6.4), m(3.3, y0 - 2.2), m(-3.3, y0 - 2.2)];
              return (
                <path
                  d={`M ${cap.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`}
                  fill="#94a3b8"
                  stroke="#334155"
                  strokeWidth={1}
                />
              );
            })()
          ) : null}
          {implantState === "HEALING_ABUTMENT" ? (
            (() => {
              const ab: Pt[] = [m(-3.1, y0 - 10.5), m(3.1, y0 - 10.5), m(3.1, y0 - 2.2), m(-3.1, y0 - 2.2)];
              return (
                <g>
                  <path
                    d={`M ${ab.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`}
                    fill={`url(#${gradMetal})`}
                    stroke="#334155"
                    strokeWidth={1.05}
                    strokeLinejoin="round"
                  />
                  <line x1={m(-3.1, y0 - 6.5)[0]} y1={m(-3.1, y0 - 6.5)[1]} x2={m(3.1, y0 - 6.5)[0]} y2={m(3.1, y0 - 6.5)[1]} stroke="#475569" strokeWidth={0.8} />
                </g>
              );
            })()
          ) : null}
          {implantHasCrown ? (
            (() => {
              const ab: Pt[] = [m(-3.4, y0 - 13), m(3.4, y0 - 13), m(3.6, y0 - 2.2), m(-3.6, y0 - 2.2)];
              return (
                <path
                  d={`M ${ab.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`}
                  fill={`url(#${gradMetal})`}
                  stroke="#334155"
                  strokeWidth={1.05}
                  strokeLinejoin="round"
                />
              );
            })()
          ) : null}
        </g>,
      );
    }
  }

  // ---- Raiz residual em vista oclusal: coto radicular avermelhado ----------
  if (residual && isOcclusal) {
    parts.push(
      <g key="residual-stump">
        <circle cx={AXIS_X} cy={50} r={10} fill={`url(#${gradResidual})`} stroke="#7f1d1d" strokeWidth={1.4} />
        <circle cx={AXIS_X} cy={50} r={4.2} fill="#7f1d1d" fillOpacity={0.6} stroke="#fecaca" strokeWidth={0.8} />
      </g>,
    );
  }

  // ---- Coroa base (natural ou de implante) ---------------------------------
  if (crownVisible) {
    parts.push(
      <path
        key="crown-base"
        d={crownD}
        fill={`url(#${gradEnamel})`}
        stroke="var(--od-enamel-stroke, #3f4a57)"
        strokeWidth={included ? 1.3 : 1.1}
        strokeDasharray={included ? "3 2" : undefined}
        strokeLinejoin="round"
      />,
    );
  }

  // ---- 4. Faces coronárias -------------------------------------------------
  if (crownVisible || (isOcclusal && hasImplant && !implantHasCrown)) {
    if (crownVisible) {
      if (isOcclusal) {
        const zones = occlusalZones(tooth, occlusalRot);
        const wholeEntries = coronal.filter((e) => e.target_part === "WHOLE" && !isCervicalBand(e));
        const ringEntries = coronal.filter((e) => isCervicalBand(e));
        for (const e of wholeEntries) {
          const p = facePaint(e);
          parts.push(
            <g key={`whole-${e.id}`} clipPath={`url(#${clipId})`}>
              <path d={crownD} fill={p.fill} fillOpacity={p.fillOpacity} />
              {p.hatch ? <path d={crownD} fill={`url(#${pat(p.hatch)})`} /> : null}
              {e.phase === "PLANNED" ? <path d={crownD} fill="none" stroke={ART.planned} strokeWidth={1.6} strokeDasharray="3 2" /> : null}
            </g>,
          );
        }
        for (const e of ringEntries) {
          const p = facePaint(e);
          parts.push(
            <path
              key={`ring-${e.id}`}
              d={crownD}
              fill="none"
              stroke={p.fill}
              strokeOpacity={0.85}
              strokeWidth={4.2}
              clipPath={`url(#${clipId})`}
            />,
          );
        }
        for (const z of zones) {
          const hits = coronal.filter((e) => !isCervicalBand(e) && matchFace(e.target_part, z.face));
          const hoveredZone = hoverPart === `face:${z.face}`;
          for (const e of hits) {
            const p = facePaint(e);
            parts.push(
              <g key={`z-${z.face}-${e.id}`} clipPath={`url(#${clipId})`}>
                <path d={z.d} fill={p.fill} fillOpacity={p.fillOpacity} />
                {p.hatch ? <path d={z.d} fill={`url(#${pat(p.hatch)})`} /> : null}
                <path d={z.d} fill="none" stroke={p.stroke} strokeWidth={p.strokeWidth} strokeDasharray={p.dash} strokeLinejoin="round" />
              </g>,
            );
            if (e.condition === "SELANTE") {
              const c = oFrame!.map(0, 0);
              parts.push(
                <g key={`sel-${e.id}`} fill="#0e7490" opacity={0.85}>
                  <circle cx={c[0]} cy={c[1] - 5} r={1.2} />
                  <circle cx={c[0]} cy={c[1]} r={1.2} />
                  <circle cx={c[0]} cy={c[1] + 5} r={1.2} />
                </g>,
              );
            }
          }
          if (hoveredZone) {
            parts.push(<path key={`hover-${z.face}`} d={z.d} fill="#ffffff" fillOpacity={0.22} clipPath={`url(#${clipId})`} pointerEvents="none" />);
          }
          if (isHighlight(z.face)) {
            parts.push(
              <path
                key={`hl-${z.face}`}
                d={z.d}
                fill="none"
                stroke="var(--primary, #2563eb)"
                strokeWidth={2.4}
                clipPath={`url(#${clipId})`}
                pointerEvents="none"
              />,
            );
          }
          if (interactive) {
            parts.push(
              <path
                key={`hit-${z.face}`}
                d={z.d}
                fill="transparent"
                stroke="none"
                style={{ cursor: "pointer" }}
                onClick={(ev) => {
                  ev.stopPropagation();
                  partClick(faceInfo(z.face));
                }}
                onMouseMove={(ev) => partHover(faceInfo(z.face), ev)}
              />,
            );
          }
        }
        // Detalhes anatômicos (cúspides, sulcos, ponte oblíqua, cíngulo)
        const det = occlusalDetails(tooth, occlusalRot);
        parts.push(
          <g key="occ-details" pointerEvents="none">
            {det.cusps.map((c, i) => (
              <ellipse key={`cusp-${i}`} cx={c.x} cy={c.y} rx={c.rx} ry={c.ry} fill="#ffffff" fillOpacity={0.28} stroke="var(--od-enamel-stroke, #3f4a57)" strokeOpacity={0.22} strokeWidth={0.8} />
            ))}
            {det.ridges.map((d, i) => (
              <path key={`ridge-${i}`} d={d} fill="none" stroke="var(--od-enamel-stroke, #3f4a57)" strokeOpacity={0.32} strokeWidth={2.6} strokeLinecap="round" />
            ))}
            {det.grooves.map((d, i) => (
              <path key={`groove-${i}`} d={d} fill="none" stroke="var(--od-enamel-stroke, #3f4a57)" strokeOpacity={0.55} strokeWidth={1.15} strokeLinecap="round" />
            ))}
            {det.cingulum ? (
              <path d={det.cingulum} fill="none" stroke="var(--od-enamel-stroke, #3f4a57)" strokeOpacity={0.42} strokeWidth={1.3} strokeLinecap="round" />
            ) : null}
          </g>,
        );
        // Trinca de fratura coronária (oclusal)
        for (const e of coronal.filter((x) => x.condition === "FRATURA")) {
          const c = oFrame!.map(0, 0);
          parts.push(
            <path
              key={`crack-o-${e.id}`}
              d={`M ${c[0] - 11} ${c[1] - 3} L ${c[0] - 4} ${c[1] + 1} L ${c[0] + 1} ${c[1] - 2} L ${c[0] + 6} ${c[1] + 2} L ${c[0] + 12} ${c[1] - 1}`}
              fill="none"
              stroke="#be123c"
              strokeWidth={1.5}
              strokeLinecap="round"
              strokeLinejoin="round"
              pointerEvents="none"
            />,
          );
        }
        for (const e of coronal.filter((x) => x.condition === "FACETA")) {
          const c = oFrame!.map(0, -oFrame!.hd * 0.5);
          parts.push(
            <path
              key={`gloss-o-${e.id}`}
              d={`M ${c[0] - 8} ${c[1] + 1} Q ${c[0]} ${c[1] - 3} ${c[0] + 8} ${c[1] + 1}`}
              fill="none"
              stroke="#ffffff"
              strokeOpacity={0.85}
              strokeWidth={1.6}
              strokeLinecap="round"
              pointerEvents="none"
            />,
          );
        }
      } else if (bFrame) {
        const main = mainBuccalFace(tooth, view);
        const w = tooth.crown.w;
        const half = w / 2;
        // WHOLE e face principal (V ou P/L) preenchem a coroa inteira
        const wholeOrMain = coronal.filter((e) => {
          if (e.target_part === "WHOLE") return true;
          if (main === "V") return e.target_part === "V";
          return e.target_part === "P" || e.target_part === "L";
        });
        for (const e of wholeOrMain) {
          if (isCervicalBand(e)) continue;
          const p = facePaint(e);
          parts.push(
            <g key={`main-${e.id}`} clipPath={`url(#${clipId})`}>
              <path d={crownD} fill={p.fill} fillOpacity={p.fillOpacity} />
              {p.hatch ? <path d={crownD} fill={`url(#${pat(p.hatch)})`} /> : null}
              {e.phase === "PLANNED" || e.condition === "RESTAURACAO_PLANEJADA" || e.condition === "RESTAURACAO_PROVISORIA" ? (
                <path d={crownD} fill="none" stroke={p.stroke} strokeWidth={1.4} strokeDasharray={p.dash ?? "3 2"} />
              ) : null}
            </g>,
          );
          if (e.condition === "FACETA") {
            const a = bFrame.map(-half * 0.55, tooth.crown.h * 0.28);
            const b = bFrame.map(0, tooth.crown.h * 0.16);
            const c = bFrame.map(half * 0.4, tooth.crown.h * 0.26);
            parts.push(
              <path
                key={`gloss-${e.id}`}
                d={`M ${a[0]} ${a[1]} Q ${b[0]} ${b[1]} ${c[0]} ${c[1]}`}
                fill="none"
                stroke="#ffffff"
                strokeOpacity={0.85}
                strokeWidth={1.7}
                strokeLinecap="round"
                pointerEvents="none"
              />,
            );
          }
          if (e.condition === "FRATURA") {
            const pts: Pt[] = [
              bFrame.map(-w * 0.1, tooth.crown.h * 0.1),
              bFrame.map(w * 0.06, tooth.crown.h * 0.3),
              bFrame.map(-w * 0.03, tooth.crown.h * 0.48),
              bFrame.map(w * 0.14, tooth.crown.h * 0.72),
            ];
            parts.push(
              <path
                key={`crack-${e.id}`}
                d={`M ${pts.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")}`}
                fill="none"
                stroke="#be123c"
                strokeWidth={1.5}
                strokeLinecap="round"
                strokeLinejoin="round"
                pointerEvents="none"
              />,
            );
          }
        }
        // Zonas: M, D, O/I, CERVICAL (e faixas cervicais de desgaste/cárie cervical)
        const zones = buccalZones(tooth, view, tiltDeg);
        const faceList: { face: string; d: string }[] = [
          { face: main, d: crownD },
          ...zones,
        ];
        for (const z of faceList) {
          const hits = coronal.filter((e) => {
            if (isCervicalBand(e)) return z.face === "CERVICAL";
            if (z.face === main) return false; // já pintado acima
            return matchFace(e.target_part, z.face);
          });
          const hoveredZone = hoverPart === `face:${z.face}` && z.face !== main;
          for (const e of hits) {
            const p = facePaint(e);
            parts.push(
              <g key={`bz-${z.face}-${e.id}`} clipPath={`url(#${clipId})`}>
                <path d={z.d} fill={p.fill} fillOpacity={p.fillOpacity} />
                {p.hatch ? <path d={z.d} fill={`url(#${pat(p.hatch)})`} /> : null}
                <path d={z.d} fill="none" stroke={p.stroke} strokeWidth={p.strokeWidth} strokeDasharray={p.dash} strokeLinejoin="round" />
              </g>,
            );
          }
          if (hoveredZone) {
            parts.push(<path key={`bhover-${z.face}`} d={z.d} fill="#ffffff" fillOpacity={0.22} clipPath={`url(#${clipId})`} pointerEvents="none" />);
          }
          if (isHighlight(z.face)) {
            parts.push(
              <path key={`bhl-${z.face}`} d={z.d} fill="none" stroke="var(--primary, #2563eb)" strokeWidth={2.4} clipPath={`url(#${clipId})`} pointerEvents="none" />,
            );
          }
        }
        if (isHighlight(main)) {
          parts.push(
            <path key="bhl-main" d={crownD} fill="none" stroke="var(--primary, #2563eb)" strokeWidth={2.6} pointerEvents="none" />,
          );
        }
        // Detalhe palatino/lingual: cíngulo ou sulco palatino
        if (view === "LINGUAL") {
          const h = tooth.crown.h;
          if (tooth.group === "INCISOR" || tooth.group === "CANINE") {
            const a = bFrame.map(-half * 0.5, h * 0.72);
            const b = bFrame.map(0, h * 0.84);
            const c = bFrame.map(half * 0.5, h * 0.72);
            parts.push(
              <path key="cingulum" d={`M ${a[0]} ${a[1]} Q ${b[0]} ${b[1]} ${c[0]} ${c[1]}`} fill="none" stroke="var(--od-enamel-stroke, #3f4a57)" strokeOpacity={0.4} strokeWidth={1.3} strokeLinecap="round" pointerEvents="none" />,
            );
          } else {
            const a = bFrame.map(0, h * 0.22);
            const b = bFrame.map(-half * 0.14, h * 0.5);
            const c = bFrame.map(half * 0.1, h * 0.8);
            parts.push(
              <path key="pal-groove" d={`M ${a[0]} ${a[1]} Q ${b[0]} ${b[1]} ${c[0]} ${c[1]}`} fill="none" stroke="var(--od-enamel-stroke, #3f4a57)" strokeOpacity={0.38} strokeWidth={1.2} strokeLinecap="round" pointerEvents="none" />,
            );
          }
        }
      }
    }
  }

  // ---- 5. Prótese / coroa ---------------------------------------------------
  if (drawProsthCrown && (crownVisible || pontic)) {
    const baseEntry = crownProsth[crownProsth.length - 1];
    const material = baseEntry?.material ?? null;
    const condition = baseEntry?.condition ?? (implantState === "PROVISIONAL_CROWN" ? "COROA_PROVISORIA" : "COROA");
    const pal = crownPalette(material, condition);
    const provisional = condition === "COROA_PROVISORIA" || implantState === "PROVISIONAL_CROWN";
    const planned = baseEntry?.phase === "PLANNED";
    const opacity = provisional ? 0.5 : 0.52;
    const crownShape = crownD;
    const highlightD = (() => {
      if (isOcclusal && oFrame) {
        const c = oFrame.map(-oFrame.hw * 0.36, -oFrame.hd * 0.42);
        const c2 = oFrame.map(oFrame.hw * 0.1, -oFrame.hd * 0.56);
        return `M ${c[0]} ${c[1]} Q ${(c[0] + c2[0]) / 2} ${c[1] - 2.2} ${c2[0]} ${c2[1]}`;
      }
      if (!bFrame) return "";
      const h = tooth.crown.h;
      const half = tooth.crown.w / 2;
      const a = bFrame.map(-half * 0.62, h * 0.3);
      const b = bFrame.map(-half * 0.36, h * 0.12);
      const c = bFrame.map(half * 0.05, h * 0.09);
      return `M ${a[0]} ${a[1]} Q ${b[0]} ${b[1]} ${c[0]} ${c[1]}`;
    })();
    parts.push(
      <g key="prosth-crown" clipPath={`url(#${clipId})`} pointerEvents="none">
        {planned ? (
          <>
            <path d={crownShape} fill="#dbeafe" fillOpacity={0.32} />
            <path d={crownShape} fill={`url(#${pat("blue")})`} />
          </>
        ) : (
          <path d={crownShape} fill={pal.fill} fillOpacity={opacity} />
        )}
        {pal.collar && !isOcclusal && bFrame ? (
          (() => {
            const h = tooth.crown.h;
            const half = tooth.crown.w / 2;
            const pts: Pt[] = [bFrame.map(-half, h * 0.84), bFrame.map(half, h * 0.84), bFrame.map(half, h + 2), bFrame.map(-half, h + 2)];
            return <path d={`M ${pts.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`} fill="#94a3b8" fillOpacity={0.75} />;
          })()
        ) : null}
        <path
          d={crownShape}
          fill="none"
          stroke={planned ? ART.planned : provisional ? "#b45309" : pal.stroke}
          strokeWidth={2.1}
          strokeDasharray={planned ? "3.4 2.2" : provisional ? "4 2.4" : undefined}
          strokeLinejoin="round"
        />
        {highlightD ? <path d={highlightD} fill="none" stroke="#ffffff" strokeOpacity={0.8} strokeWidth={1.5} strokeLinecap="round" /> : null}
      </g>,
    );
    if (isOcclusal && implantHasCrown) {
      const cap = occlusalImplantCap(tooth, occlusalRot);
      parts.push(
        <g key="access-hole" pointerEvents="none">
          <circle cx={cap.cx} cy={cap.cy} r={2.9} fill="#64748b" fillOpacity={0.85} stroke="#e2e8f0" strokeWidth={0.9} />
          <circle cx={cap.cx} cy={cap.cy} r={1.1} fill="#1e293b" />
        </g>,
      );
    }
  }

  // Pôntico / pilares / conectores / PPR / PT
  if (pontic) {
    const pal = crownPalette(crownProsth[0]?.material, "COROA");
    parts.push(
      <g key="pontic" pointerEvents="none">
        <path d={crownD} fill={pal.fill} fillOpacity={0.58} stroke={pal.stroke} strokeWidth={2} strokeLinejoin="round" />
        {!isOcclusal && bFrame ? (
          (() => {
            const h = tooth.crown.h;
            const half = tooth.crown.w / 2;
            const pts: Pt[] = [bFrame.map(-half * 0.72, h - 2), bFrame.map(0, h + 3.6), bFrame.map(half * 0.72, h - 2)];
            return <path d={`M ${pts[0][0]} ${pts[0][1]} Q ${pts[1][0]} ${pts[1][1]} ${pts[2][0]} ${pts[2][1]}`} fill="none" stroke={pal.stroke} strokeWidth={1.8} strokeLinecap="round" />;
          })()
        ) : null}
      </g>,
    );
  }
  if ((pontic || bridgePillar || connectorOnly) && !isOcclusal && bFrame) {
    const pal = crownPalette(crownProsth[0]?.material, "COROA");
    const h = tooth.crown.h;
    const half = tooth.crown.w / 2;
    for (const side of [1, -1]) {
      const pts: Pt[] = [bFrame.map(side * half * 0.84, h * 0.36), bFrame.map(side * (half + 3.2), h * 0.36), bFrame.map(side * (half + 3.2), h * 0.62), bFrame.map(side * half * 0.84, h * 0.62)];
      parts.push(
        <path
          key={`conn-${side}`}
          d={`M ${pts.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`}
          fill={pal.fill}
          fillOpacity={0.8}
          stroke={pal.stroke}
          strokeWidth={1.4}
          strokeLinejoin="round"
          pointerEvents="none"
        />,
      );
    }
  }
  if (connectorOnly && isOcclusal && oFrame) {
    const pal = crownPalette(crownProsth[0]?.material, "COROA");
    for (const side of [1, -1]) {
      const pts: Pt[] = [oFrame.map(side * oFrame.hw * 0.8, -3), oFrame.map(side * (oFrame.hw + 3.4), -3), oFrame.map(side * (oFrame.hw + 3.4), 3), oFrame.map(side * oFrame.hw * 0.8, 3)];
      parts.push(
        <path
          key={`conn-o-${side}`}
          d={`M ${pts.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`}
          fill={pal.fill}
          fillOpacity={0.85}
          stroke={pal.stroke}
          strokeWidth={1.3}
          pointerEvents="none"
        />,
      );
    }
  }
  if (ppr) {
    if (isOcclusal && oFrame) {
      const a = oFrame.map(-oFrame.hw * 0.72, oFrame.hd * 0.52);
      const b = oFrame.map(0, oFrame.hd * 0.98);
      const c = oFrame.map(oFrame.hw * 0.72, oFrame.hd * 0.52);
      parts.push(<path key="ppr" d={`M ${a[0]} ${a[1]} Q ${b[0]} ${b[1]} ${c[0]} ${c[1]}`} fill="none" stroke="#475569" strokeWidth={2} strokeLinecap="round" pointerEvents="none" />);
    } else if (bFrame) {
      const h = tooth.crown.h;
      const half = tooth.crown.w / 2;
      const a = bFrame.map(-half - 1.5, h * 0.66);
      const b = bFrame.map(0, h * 0.82);
      const c = bFrame.map(half + 1.5, h * 0.66);
      parts.push(
        <g key="ppr" pointerEvents="none">
          <path d={`M ${a[0]} ${a[1]} Q ${b[0]} ${b[1]} ${c[0]} ${c[1]}`} fill="none" stroke="#475569" strokeWidth={2} strokeLinecap="round" />
          <circle cx={a[0]} cy={a[1]} r={1.8} fill="#64748b" />
        </g>,
      );
    }
  }
  if (pt) {
    if (isOcclusal) {
      parts.push(<path key="pt" d={crownD} fill="none" stroke="#f472b6" strokeWidth={4.4} strokeOpacity={0.6} pointerEvents="none" />);
    } else if (bFrame) {
      const h = tooth.crown.h;
      const half = tooth.crown.w / 2;
      const pts: Pt[] = [bFrame.map(-half - 2, h - 4), bFrame.map(half + 2, h - 4), bFrame.map(half + 1, h + 6), bFrame.map(0, h + 8.5), bFrame.map(-half - 1, h + 6)];
      parts.push(
        <path
          key="pt"
          d={`M ${pts.map((p) => `${p[0].toFixed(2)} ${p[1].toFixed(2)}`).join(" L ")} Z`}
          fill="#f9a8d4"
          fillOpacity={0.55}
          stroke="#db2777"
          strokeWidth={1.1}
          strokeLinejoin="round"
          pointerEvents="none"
        />,
      );
    }
  }

  // ---- 6. Ortodontia / periodontal / posição --------------------------------
  if (ortho.length > 0) {
    const perioHits = ortho.filter((e) =>
      ["MOBILIDADE", "RECESSAO_GENGIVAL", "LESAO_FURCA", "SANGRAMENTO_PERIODONTAL"].includes(e.condition),
    );
    // Aparelho fixo: bráquete + arco contínuo
    if (drawBracket) {
      if (isOcclusal && oFrame) {
        const c = oFrame.map(0, -oFrame.hd * 0.86);
        parts.push(
          <g key="bracket" pointerEvents="none">
            <rect x={c[0] - 4} y={c[1] - 2.6} width={8} height={5.2} rx={1.2} fill="#ffffff" stroke={ART.bracket} strokeWidth={1.3} />
            <line x1={c[0] - 2.2} y1={c[1]} x2={c[0] + 2.2} y2={c[1]} stroke={ART.bracket} strokeWidth={0.9} />
          </g>,
        );
      } else if (bFrame) {
        const c = bFrame.map(0, tooth.crown.h * 0.46);
        parts.push(
          <g key="bracket" pointerEvents="none">
            <line x1={0} y1={bFrame.wireY} x2={VB_W} y2={bFrame.wireY} stroke={ART.wire} strokeWidth={1.5} />
            <rect x={c[0] - 4.6} y={bFrame.wireY - 3.2} width={9.2} height={6.4} rx={1.4} fill="#ffffff" stroke={ART.bracket} strokeWidth={1.4} />
            <line x1={c[0] - 2.6} y1={bFrame.wireY} x2={c[0] + 2.6} y2={bFrame.wireY} stroke={ART.bracket} strokeWidth={1} />
          </g>,
        );
      }
    }
    // Contenção: fio fino + pads
    if (drawRetention) {
      if (isOcclusal && oFrame) {
        const a = oFrame.map(-oFrame.hw * 0.5, oFrame.hd * 0.72);
        const b = oFrame.map(oFrame.hw * 0.5, oFrame.hd * 0.72);
        parts.push(<line key="retention" x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} stroke={ART.wire} strokeWidth={1.3} strokeLinecap="round" pointerEvents="none" />);
      } else if (bFrame) {
        parts.push(
          <g key="retention" pointerEvents="none">
            <line x1={0} y1={bFrame.retentionY} x2={VB_W} y2={bFrame.retentionY} stroke={ART.wire} strokeWidth={1.3} />
            <rect x={AXIS_X - 6.5} y={bFrame.retentionY - 1.6} width={3.4} height={3.2} rx={1} fill="#e2e8f0" stroke={ART.wire} strokeWidth={0.7} />
            <rect x={AXIS_X + 3.1} y={bFrame.retentionY - 1.6} width={3.4} height={3.2} rx={1} fill="#e2e8f0" stroke={ART.wire} strokeWidth={0.7} />
          </g>,
        );
      }
    }
    // Giroversão (vista bucal): seta curva
    if (giro && !isOcclusal && bFrame) {
      const cx = AXIS_X;
      const cy = bFrame.map(0, tooth.crown.h * 0.5)[1];
      parts.push(
        <g key="giro" pointerEvents="none" fill="none" stroke={ART.perio} strokeWidth={1.5} strokeLinecap="round">
          <path d={`M ${cx - 11} ${cy - 7} Q ${cx} ${cy - 15} ${cx + 11} ${cy - 7}`} />
          <path d={`M ${cx + 11} ${cy - 7} l -3.6 -0.6 M ${cx + 11} ${cy - 7} l -0.8 -3.4`} />
        </g>,
      );
    }
    // Extrusão / intrusão / diastema / apinhamento: setas verdes
    const arrows: ReactNode[] = [];
    const arrow = (key: string, x1: number, y1: number, x2: number, y2: number) => {
      const ang = Math.atan2(y2 - y1, x2 - x1);
      const hx = (a: number) => x2 - 4.4 * Math.cos(ang + a);
      const hy = (a: number) => y2 - 4.4 * Math.sin(ang + a);
      return (
        <g key={key}>
          <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={ART.perio} strokeWidth={1.6} strokeLinecap="round" />
          <path d={`M ${hx(0.5)} ${hy(0.5)} L ${x2} ${y2} L ${hx(-0.5)} ${hy(-0.5)}`} fill="none" stroke={ART.perio} strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" />
        </g>
      );
    };
    if (bFrame) {
      const dirY = bFrame.occlusalDir;
      if (ortho.some((e) => e.condition === "EXTRUSAO")) {
        arrows.push(arrow("ext", 8, 50 - 9 * dirY, 8, 50 + 9 * dirY));
      }
      if (ortho.some((e) => e.condition === "INTRUSAO")) {
        arrows.push(arrow("int", 8, 50 + 9 * dirY, 8, 50 - 9 * dirY));
      }
    }
    if (ortho.some((e) => e.condition === "DIASTEMA")) {
      arrows.push(arrow("dia-l", 17, 50, 9, 50), arrow("dia-r", 47, 50, 55, 50));
    }
    if (ortho.some((e) => e.condition === "APINHAMENTO")) {
      arrows.push(arrow("ap-l", 9, 50, 17, 50), arrow("ap-r", 55, 50, 47, 50));
    }
    if (arrows.length > 0) {
      parts.push(
        <g key="pos-arrows" pointerEvents="none">
          {arrows}
        </g>,
      );
    }
    // Mobilidade I–III: arcos ao lado da raiz
    for (const e of perioHits.filter((x) => x.condition === "MOBILIDADE")) {
      const n = mobilityDegree(e);
      const baseY = isOcclusal ? 64 : bFrame ? (bFrame.flipped ? 24 : 74) : 64;
      parts.push(
        <g key={`mob-${e.id}`} pointerEvents="none" fill="none" stroke={ART.perio} strokeWidth={1.5} strokeLinecap="round">
          {Array.from({ length: n }, (_, i) => (
            <path key={i} d={`M ${47 + i * 4.6} ${baseY - 6} Q ${52 + i * 4.6} ${baseY} ${47 + i * 4.6} ${baseY + 6}`} />
          ))}
        </g>,
      );
    }
    // Recessão gengival: linha/ seta no terço cervical da raiz
    if (bFrame && perioHits.some((e) => e.condition === "RECESSAO_GENGIVAL")) {
      const cej = bFrame.map(0, tooth.crown.h)[1];
      const y = bFrame.flipped ? cej - 7 : cej + 7;
      const dir = bFrame.flipped ? -1 : 1;
      parts.push(
        <g key="recessao" pointerEvents="none" stroke={ART.perio} strokeWidth={1.8} strokeLinecap="round">
          <line x1={16} y1={y} x2={48} y2={y} />
          <line x1={AXIS_X} y1={y - 4 * dir} x2={AXIS_X} y2={y + 3 * dir} />
          <path d={`M ${AXIS_X - 2.4} ${y + 0.6 * dir} L ${AXIS_X} ${y + 3 * dir} L ${AXIS_X + 2.4} ${y + 0.6 * dir}`} fill="none" />
        </g>,
      );
    }
    // Lesão de furca: marca na região de furca
    if (bFrame && perioHits.some((e) => e.condition === "LESAO_FURCA")) {
      const f = bFrame.map(0, tooth.crown.h + 4);
      parts.push(<circle key="furca" cx={f[0]} cy={f[1]} r={3.2} fill="#fed7aa" stroke={ART.furca} strokeWidth={1.3} pointerEvents="none" />);
    }
    // Sangramento periodontal: gotas na margem gengival
    if (bFrame && perioHits.some((e) => e.condition === "SANGRAMENTO_PERIODONTAL")) {
      const y = bFrame.map(0, tooth.crown.h)[1];
      parts.push(
        <g key="sangramento" pointerEvents="none" fill={ART.bleeding}>
          <circle cx={AXIS_X - 9} cy={y} r={1.7} />
          <circle cx={AXIS_X} cy={y + 0.8} r={1.9} />
          <circle cx={AXIS_X + 9} cy={y} r={1.7} />
        </g>,
      );
    }
  }

  // ---- Exodontia indicada: X vermelho forte sobre coroa + raiz ------------
  if (exodontia) {
    if (isOcclusal) {
      parts.push(
        <g key="exo-x" pointerEvents="none" stroke={ART.absentX} strokeWidth={3.4} strokeLinecap="round" opacity={0.92}>
          <line x1={13} y1={31} x2={51} y2={69} />
          <line x1={51} y1={31} x2={13} y2={69} />
        </g>,
      );
    } else {
      parts.push(
        <g key="exo-x" pointerEvents="none" stroke={ART.absentX} strokeWidth={3.4} strokeLinecap="round" opacity={0.92}>
          <line x1={9} y1={9} x2={55} y2={91} />
          <line x1={55} y1={9} x2={9} y2={91} />
        </g>,
      );
    }
  }

  // ---- Interação: zonas clicáveis da vista bucal ---------------------------
  if (interactive && !isOcclusal && bFrame) {
    const main = mainBuccalFace(tooth, view);
    const hits: ReactNode[] = [];
    // Coroa: face principal (V ou P/L)
    hits.push(
      <path
        key="hit-main"
        d={crownD}
        fill="transparent"
        style={{ cursor: "pointer" }}
        onClick={(ev) => {
          ev.stopPropagation();
          partClick(faceInfo(main));
        }}
        onMouseMove={(ev) => partHover(faceInfo(main), ev)}
      />,
    );
    // Zonas específicas M/D/O-I/CERVICAL por cima
    const zones = buccalZones(tooth, view, tiltDeg);
    for (const z of zones) {
      hits.push(
        <path
          key={`hit-${z.face}`}
          d={z.d}
          fill="transparent"
          clipPath={`url(#${clipId})`}
          style={{ cursor: "pointer" }}
          onClick={(ev) => {
            ev.stopPropagation();
            partClick(faceInfo(z.face));
          }}
          onMouseMove={(ev) => partHover(faceInfo(z.face), ev)}
        />,
      );
    }
    // Raízes
    for (const geo of rootGeos) {
      const info = rootInfo(geo.root.id, geo.root.label);
      hits.push(
        <path
          key={`hit-root-${geo.root.id}`}
          d={geo.outline}
          fill="transparent"
          stroke="transparent"
          strokeWidth={2}
          style={{ cursor: "pointer" }}
          onClick={(ev) => {
            ev.stopPropagation();
            partClick(info);
          }}
          onMouseMove={(ev) => partHover(info, ev)}
        />,
      );
      if (isHighlight(geo.root.id)) {
        hits.push(
          <path key={`hl-root-${geo.root.id}`} d={geo.outline} fill="none" stroke="var(--primary, #2563eb)" strokeWidth={2.2} pointerEvents="none" />,
        );
      }
    }
    parts.push(
      <g key="hits" onMouseLeave={() => partHover(null)}>
        {hits}
      </g>,
    );
  }

  const label = title ?? `Dente ${tooth.code} — ${tooth.name} (${view.toLowerCase()})`;

  return (
    <svg
      viewBox={`0 0 ${VB_W} ${VB_H}`}
      width={w}
      height={hgt}
      role="img"
      aria-label={label}
      className={cn("shrink-0 overflow-visible select-none", selected && "drop-shadow-[0_0_2px_var(--primary)]", className)}
      style={style}
      onMouseLeave={() => {
        if (interactive) {
          setHoverPart(null);
          onPartHover?.(null);
        }
      }}
    >
      <title>{label}</title>
      <defs>{defs}</defs>
      {parts}
    </svg>
  );
}

/** Caminho da raiz isolado (usado por testes/legenda). */
export function rootCountLabel(tooth: ToothDef): string {
  const n = tooth.roots.length;
  if (n <= 1) return "raiz única";
  return `${n} raízes`;
}

export { isFlippedView, innerFaceOf };
