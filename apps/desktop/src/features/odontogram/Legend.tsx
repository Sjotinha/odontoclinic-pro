// Legenda visual completa do odontograma: cada cor, preenchimento, traço e badge é
// representado por um ícone SVG em miniatura (não apenas bolinhas), com as camadas
// visíveis alternáveis no topo. Retrátil e fixável.
import { Pin, PinOff, X } from "lucide-react";
import { cn } from "../../lib/cn";
import { LAYER_COLORS, ODONTOGRAM_LAYERS, odontogramLayerLabel } from "../../lib/cfo";
import { ART } from "./anatomy/palette";

type SwatchKind =
  | "HEALTHY"
  | "ABSENT"
  | "RESIDUAL"
  | "INCLUDED"
  | "EXO"
  | "ENDO"
  | "ENDO_IND"
  | "RETREAT"
  | "PULP"
  | "POST"
  | "PERIAPICAL"
  | "FRACTURE"
  | "IMPLANT_PLAN"
  | "IMPLANT_SUB"
  | "IMPLANT_HEAL"
  | "IMPLANT_PROV"
  | "IMPLANT_FINAL"
  | "IMPLANT_CAP"
  | "CARIE"
  | "RESIN"
  | "AMALGAM"
  | "CIV"
  | "INLAY"
  | "DEFICIENT"
  | "PLANNED"
  | "SEALANT"
  | "VENEER"
  | "CRACK"
  | "WEAR"
  | "CROWN"
  | "BRIDGE"
  | "PPR"
  | "ORTHO"
  | "RETENTION"
  | "MOBILITY"
  | "RECESSION"
  | "FURCA"
  | "POSITION"
  | "PLANNED_PHASE"
  | "EXECUTED_PHASE"
  | "ADDENDUM"
  | "MULTI";

function Swatch({ kind }: { kind: SwatchKind }) {
  const common = { fill: "none", strokeLinecap: "round" as const, strokeLinejoin: "round" as const };
  switch (kind) {
    case "HEALTHY":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M8 2 C5 2 3 5 3 8 C3 12 5 17 8 18 C10 18 10 13 14 13 C18 13 18 18 20 18 C23 17 25 12 25 8 C25 5 23 2 20 2 C17 2 16 4 14 4 C12 4 11 2 8 2 Z" fill="#fff" stroke="#64748b" strokeWidth="1.2" />
        </svg>
      );
    case "ABSENT":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M8 3 C5 3 4 6 4 9 C4 12 6 16 8 16 C10 16 10 12 14 12 C18 12 18 16 20 16 C22 16 24 12 24 9 C24 6 23 3 20 3 C17 3 16 5 14 5 C12 5 11 3 8 3 Z" {...common} stroke={ART.ghost} strokeWidth="1.2" strokeDasharray="2.4 1.8" />
        </svg>
      );
    case "RESIDUAL":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M9 3 L19 3 L20 17 L14 15 L8 17 Z" fill="#fecaca" stroke="#7f1d1d" strokeWidth="1.2" />
          <rect x="8" y="2" width="12" height="3.4" fill="#7f1d1d" />
        </svg>
      );
    case "INCLUDED":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <g transform="rotate(18 14 10)">
            <path d="M9 3 L19 3 L18 9 L14 12 L10 9 Z" fill="#fff" stroke="#64748b" strokeWidth="1.1" strokeDasharray="2.2 1.6" />
            <path d="M11 10 L10 17 M17 10 L18 17" {...common} stroke="#64748b" strokeWidth="1.1" strokeDasharray="2.2 1.6" />
          </g>
        </svg>
      );
    case "EXO":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M9 3 L19 3 L18 9 L14 12 L10 9 Z" fill="#fff" stroke="#94a3b8" strokeWidth="1" />
          <path d="M9 10 L10 17 M17 10 L18 17" {...common} stroke="#94a3b8" strokeWidth="1" />
          <path d="M5 3 L23 18 M23 3 L5 18" {...common} stroke={ART.absentX} strokeWidth="2.2" />
        </svg>
      );
    case "ENDO":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M9 2 L19 2 L18 8 L15 11 L15 18 M13 11 L13 18" {...common} stroke="#cbd5e1" strokeWidth="4" />
          <path d="M14 9 L14 18" {...common} stroke={ART.endo} strokeWidth="1.8" />
        </svg>
      );
    case "ENDO_IND":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M14 8 L14 18" {...common} stroke={ART.endoIndicated} strokeWidth="1.8" strokeDasharray="2.4 1.8" />
        </svg>
      );
    case "RETREAT":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M12.5 8 L12.5 18" {...common} stroke={ART.retreatment} strokeWidth="1.5" />
          <path d="M15.5 8 L15.5 18" {...common} stroke={ART.retreatment} strokeWidth="1.2" strokeDasharray="1.4 1.3" />
        </svg>
      );
    case "PULP":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="8" y="5" width="12" height="9" rx="3" fill="#ede9fe" stroke="#94a3b8" strokeWidth="1" />
          <rect x="11" y="8" width="6" height="3.6" rx="1.6" fill={ART.endo} />
        </svg>
      );
    case "POST":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="9" y="3" width="10" height="5" rx="1.4" fill="#cbd5e1" stroke="#475569" strokeWidth="1" />
          <rect x="12.6" y="7" width="2.8" height="11" fill="#94a3b8" stroke="#475569" strokeWidth="0.9" />
        </svg>
      );
    case "PERIAPICAL":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M12 2 L16 2 L15.6 12 L14 15 L12.4 12 Z" fill="#fff" stroke="#94a3b8" strokeWidth="1" />
          <circle cx="14" cy="16" r="3.4" fill={ART.lesionFill} fillOpacity="0.7" stroke={ART.lesion} strokeWidth="1" strokeDasharray="2 1.4" />
        </svg>
      );
    case "FRACTURE":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M14 2 L14 18" {...common} stroke="#cbd5e1" strokeWidth="4.4" />
          <path d="M8 10 L11 8 L14 11 L17 8 L20 10" {...common} stroke="#be123c" strokeWidth="1.5" />
        </svg>
      );
    case "IMPLANT_PLAN":
    case "IMPLANT_SUB":
    case "IMPLANT_HEAL":
    case "IMPLANT_PROV":
    case "IMPLANT_FINAL": {
      const planned = kind === "IMPLANT_PLAN";
      const stroke = planned ? ART.implantPlanned : "#0f766e";
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          {kind === "IMPLANT_FINAL" || kind === "IMPLANT_PROV" ? (
            <path d="M7 2 Q14 0 21 2 L20 7 L8 7 Z" fill={kind === "IMPLANT_PROV" ? "#fde68a" : "#fefce8"} fillOpacity="0.75" stroke={kind === "IMPLANT_PROV" ? "#b45309" : "#a16207"} strokeWidth="1.1" strokeDasharray={kind === "IMPLANT_PROV" ? "2.4 1.6" : undefined} />
          ) : null}
          {kind === "IMPLANT_HEAL" ? <rect x="11.6" y="3" width="4.8" height="5" rx="1" fill="#cbd5e1" stroke="#334155" strokeWidth="0.9" /> : null}
          {kind === "IMPLANT_SUB" ? <rect x="10.8" y="6" width="6.4" height="2.2" rx="0.8" fill="#94a3b8" stroke="#334155" strokeWidth="0.8" /> : null}
          <path d="M10 7 L18 7 L16.6 15 L14 18.5 L11.4 15 Z" fill={planned ? "#cffafe" : "url(#legend-metal)"} fillOpacity={planned ? 0.6 : 1} stroke={stroke} strokeWidth="1.2" strokeDasharray={planned ? "2.2 1.6" : undefined} />
          <path d="M10.6 10 L17.4 11 M11.1 12.4 L16.9 13.4 M11.6 14.6 L16.4 15.4" {...common} stroke={stroke} strokeWidth="0.8" />
          <defs>
            <linearGradient id="legend-metal" x1="0" y1="0" x2="1" y2="0">
              <stop offset="0%" stopColor="#e2e8f0" />
              <stop offset="100%" stopColor="#94a3b8" />
            </linearGradient>
          </defs>
        </svg>
      );
    }
    case "IMPLANT_CAP":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <polygon points="14,3 20,6.5 20,13.5 14,17 8,13.5 8,6.5" fill="#cbd5e1" stroke="#334155" strokeWidth="1.2" />
          <circle cx="14" cy="10" r="2.4" fill="#64748b" stroke="#1e293b" strokeWidth="0.8" />
        </svg>
      );
    case "CARIE":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="7" y="3" width="14" height="14" rx="4" fill="#fff" stroke="#64748b" strokeWidth="1.1" />
          <circle cx="15" cy="10" r="4.2" fill="#dc2626" fillOpacity="0.65" stroke="#b91c1c" strokeWidth="1" />
        </svg>
      );
    case "RESIN":
    case "AMALGAM":
    case "CIV":
    case "INLAY": {
      const map = {
        RESIN: ["#60a5fa", "#1d4ed8"],
        AMALGAM: ["#94a3b8", "#334155"],
        CIV: ["#e7e5e4", "#78716c"],
        INLAY: ["#fbbf24", "#b45309"],
      } as const;
      const [fill, stroke] = map[kind];
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="7" y="3" width="14" height="14" rx="4" fill="#fff" stroke="#64748b" strokeWidth="1.1" />
          <rect x="10" y="6" width="8" height="8" rx="2.4" fill={fill} fillOpacity="0.9" stroke={stroke} strokeWidth="1" />
          {kind === "AMALGAM" ? <path d="M11 8 L17 12 M17 8 L11 12" {...common} stroke="#475569" strokeWidth="0.7" /> : null}
        </svg>
      );
    }
    case "DEFICIENT":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="7" y="3" width="14" height="14" rx="4" fill="#fff" stroke="#64748b" strokeWidth="1.1" />
          <rect x="10" y="6" width="8" height="8" rx="2.4" fill="#fdba74" fillOpacity="0.9" stroke="#dc2626" strokeWidth="1.3" strokeDasharray="2 1.4" />
        </svg>
      );
    case "PLANNED":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="7" y="3" width="14" height="14" rx="4" fill="#dbeafe" fillOpacity="0.6" stroke={ART.planned} strokeWidth="1.4" strokeDasharray="2.4 1.6" />
          <path d="M9 15 L16 4 M12 15 L19 4" {...common} stroke={ART.planned} strokeWidth="0.9" />
        </svg>
      );
    case "SEALANT":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="7" y="3" width="14" height="14" rx="4" fill="#fff" stroke="#64748b" strokeWidth="1.1" />
          <path d="M10 11 Q14 7 18 11" {...common} stroke="#0891b2" strokeWidth="1.6" strokeDasharray="1.6 1.6" />
          <circle cx="14" cy="10" r="1.1" fill="#22d3ee" />
        </svg>
      );
    case "VENEER":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M9 3 Q14 1 19 3 L18 15 Q14 18 10 15 Z" fill="#fde68a" fillOpacity="0.75" stroke="#d97706" strokeWidth="1.2" />
          <path d="M11 6 Q14 3.6 17 6" {...common} stroke="#fff" strokeWidth="1.3" />
        </svg>
      );
    case "CRACK":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="7" y="3" width="14" height="14" rx="4" fill="#fff" stroke="#64748b" strokeWidth="1.1" />
          <path d="M10 5 L14 9 L12 12 L16 15 L18 8" {...common} stroke="#be123c" strokeWidth="1.5" />
        </svg>
      );
    case "WEAR":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="7" y="3" width="14" height="14" rx="4" fill="#fff" stroke="#64748b" strokeWidth="1.1" />
          <rect x="7.6" y="12.2" width="12.8" height="3.8" rx="1.6" fill={ART.cervical} fillOpacity="0.85" stroke={ART.cervicalStroke} strokeWidth="0.8" />
        </svg>
      );
    case "CROWN":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M8 3 Q14 0.6 20 3 L19 15 Q14 18 9 15 Z" fill="#fefce8" fillOpacity="0.75" stroke="#a16207" strokeWidth="2" />
          <path d="M11 5.6 Q13 4.4 15 5.4" {...common} stroke="#fff" strokeWidth="1.4" />
        </svg>
      );
    case "BRIDGE":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M3 6 Q6 2 9 6 L8 15 L4 15 Z M19 6 Q22 2 25 6 L24 15 L20 15 Z" fill="#fefce8" stroke="#a16207" strokeWidth="1.3" />
          <path d="M9 9 Q14 5 19 9 L18 14 Q14 17 10 14 Z" fill="#fefce8" fillOpacity="0.8" stroke="#a16207" strokeWidth="1.3" />
          <rect x="8" y="8" width="2.4" height="4" fill="#a16207" />
          <rect x="17.6" y="8" width="2.4" height="4" fill="#a16207" />
        </svg>
      );
    case "PPR":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M4 7 Q14 12 24 7" {...common} stroke="#475569" strokeWidth="2" />
          <path d="M5 7 Q3 12 7 14 M23 7 Q25 12 21 14" {...common} stroke="#64748b" strokeWidth="1.5" />
          <rect x="10" y="9" width="8" height="3.4" rx="1.6" fill="#f9a8d4" stroke="#db2777" strokeWidth="0.9" />
        </svg>
      );
    case "ORTHO":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <line x1="2" y1="10" x2="26" y2="10" stroke="#475569" strokeWidth="1.6" />
          <rect x="9" y="6.4" width="10" height="7.2" rx="1.6" fill="#fff" stroke="#64748b" strokeWidth="1.3" />
          <line x1="11" y1="10" x2="17" y2="10" stroke="#64748b" strokeWidth="1" />
        </svg>
      );
    case "RETENTION":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <line x1="2" y1="10" x2="26" y2="10" stroke="#475569" strokeWidth="1.3" />
          <rect x="8" y="8.4" width="4" height="3.2" rx="1" fill="#e2e8f0" stroke="#475569" strokeWidth="0.8" />
          <rect x="16" y="8.4" width="4" height="3.2" rx="1" fill="#e2e8f0" stroke="#475569" strokeWidth="0.8" />
        </svg>
      );
    case "MOBILITY":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M12 4 L12 16" {...common} stroke="#cbd5e1" strokeWidth="3.6" />
          <path d="M18 4 Q22 10 18 16 M22 5 Q26 10 22 15" {...common} stroke={ART.perio} strokeWidth="1.5" />
        </svg>
      );
    case "RECESSION":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M11 2 L17 2 L16 16 L14 18 L12 16 Z" fill="#fff" stroke="#94a3b8" strokeWidth="1" />
          <path d="M5 9 L23 9" {...common} stroke={ART.perio} strokeWidth="1.7" />
          <path d="M14 6 L14 13 M11.8 11 L14 13.4 L16.2 11" {...common} stroke={ART.perio} strokeWidth="1.5" />
        </svg>
      );
    case "FURCA":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <path d="M8 3 L20 3 L18 9 L15 17 M13 9 L10 17" {...common} stroke="#94a3b8" strokeWidth="3.4" />
          <circle cx="14" cy="10" r="3" fill="#fed7aa" stroke={ART.furca} strokeWidth="1.3" />
        </svg>
      );
    case "POSITION":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <line x1="6" y1="4" x2="6" y2="16" stroke={ART.perio} strokeWidth="1.6" />
          <path d="M3.4 13 L6 16.4 L8.6 13" {...common} stroke={ART.perio} strokeWidth="1.6" />
          <path d="M14 10 Q19 5 24 10 M24 10 L20.6 9.6 M24 10 L23.4 6.8" {...common} stroke={ART.perio} strokeWidth="1.5" />
        </svg>
      );
    case "PLANNED_PHASE":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="5" y="4" width="18" height="12" rx="4" fill="#dbeafe" fillOpacity="0.55" stroke={ART.planned} strokeWidth="1.6" strokeDasharray="3 2" />
        </svg>
      );
    case "EXECUTED_PHASE":
      return (
        <svg viewBox="0 0 28 20" className="size-5 shrink-0" aria-hidden="true">
          <rect x="5" y="4" width="18" height="12" rx="4" fill="#dcfce7" fillOpacity="0.7" stroke={ART.executed} strokeWidth="1.8" />
          <path d="M10 10.4 L12.8 13 L18 7.6" {...common} stroke={ART.executed} strokeWidth="1.8" />
        </svg>
      );
    case "ADDENDUM":
      return (
        <span className="inline-flex size-5 shrink-0 items-center justify-center rounded-full bg-amber-100 text-[11px] font-bold text-amber-700 ring-1 ring-amber-400 dark:bg-amber-500/20 dark:text-amber-300">
          A
        </span>
      );
    case "MULTI":
      return (
        <span className="inline-flex size-5 shrink-0 items-center justify-center rounded-full bg-surface-2 text-[10px] font-bold text-ink-soft ring-1 ring-border">
          3
        </span>
      );
    default:
      return null;
  }
}

const SECTIONS: { title: string; items: { kind: SwatchKind; label: string }[] }[] = [
  {
    title: "Presença",
    items: [
      { kind: "HEALTHY", label: "Hígido" },
      { kind: "ABSENT", label: "Ausente (fantasma tracejado no hover/toggle)" },
      { kind: "RESIDUAL", label: "Raiz residual (coroa oculta, topo cervical escurecido)" },
      { kind: "INCLUDED", label: "Incluso / semi-incluso (tracejado e inclinado)" },
      { kind: "EXO", label: "Exodontia indicada (X vermelho sobre coroa e raiz)" },
    ],
  },
  {
    title: "Raiz e endodontia (roxo)",
    items: [
      { kind: "ENDO", label: "Canal tratado (linha sólida roxa até o ápice)" },
      { kind: "ENDO_IND", label: "Endodontia indicada / necrose (tracejado vermelho)" },
      { kind: "RETREAT", label: "Retratamento (linha dupla serrilhada âmbar)" },
      { kind: "PULP", label: "Pulpotomia (câmara pulpar preenchida)" },
      { kind: "POST", label: "Pino / núcleo intrarradicular (metal no canal + base)" },
      { kind: "PERIAPICAL", label: "Lesão periapical / abscesso / fístula (halo vermelho no ápice)" },
      { kind: "FRACTURE", label: "Fratura radicular / apicectomia" },
    ],
  },
  {
    title: "Implante (verde-água)",
    items: [
      { kind: "IMPLANT_PLAN", label: "Planejado (tracejado ciano, sem coroa)" },
      { kind: "IMPLANT_SUB", label: "Submerso / osseointegração (parafuso + tampa metálica)" },
      { kind: "IMPLANT_HEAL", label: "Com cicatrizador (parafuso + cicatrizador curto)" },
      { kind: "IMPLANT_PROV", label: "Coroa provisória (pilar + coroa tracejada)" },
      { kind: "IMPLANT_FINAL", label: "Coroa definitiva (parafuso + pilar + coroa)" },
      { kind: "IMPLANT_CAP", label: "Oclusal sem coroa: hexágono/tampa metálica (nunca parafuso de pé)" },
    ],
  },
  {
    title: "Faces coronárias",
    items: [
      { kind: "CARIE", label: "Cárie (vermelho no recorte exato da face)" },
      { kind: "RESIN", label: "Restauração em resina (azul)" },
      { kind: "AMALGAM", label: "Restauração em amálgama (cinza)" },
      { kind: "CIV", label: "Restauração em CIV / ionômero (teal claro)" },
      { kind: "INLAY", label: "Inlay / Onlay (âmbar)" },
      { kind: "DEFICIENT", label: "Restauração deficiente / infiltrada / fraturada (borda vermelha tracejada)" },
      { kind: "PLANNED", label: "Restauração planejada (contorno/hachura azul)" },
      { kind: "SEALANT", label: "Selante (ciano pontilhado)" },
      { kind: "VENEER", label: "Faceta / lente estética (vestibular)" },
      { kind: "CRACK", label: "Fratura coronária (trinca)" },
      { kind: "WEAR", label: "Desgaste / abfração e faixa cervical (salmão/coral)" },
    ],
  },
  {
    title: "Prótese e coroa",
    items: [
      { kind: "CROWN", label: "Coroa unitária: total, metalocerâmica, zircônia, E-max, provisória" },
      { kind: "BRIDGE", label: "Ponte fixa: pilares + pôntico suspenso + conectores" },
      { kind: "PPR", label: "PPR / PT: grampos e faixa" },
    ],
  },
  {
    title: "Ortodontia, periodontal e posição",
    items: [
      { kind: "ORTHO", label: "Aparelho fixo (bráquetes + arco contínuo)" },
      { kind: "RETENTION", label: "Contenção (fio fino + pads)" },
      { kind: "MOBILITY", label: "Mobilidade I–III (arcos ao lado da raiz)" },
      { kind: "RECESSION", label: "Recessão gengival (linha e seta na raiz)" },
      { kind: "FURCA", label: "Lesão de furca (marca na furca)" },
      { kind: "POSITION", label: "Giroversão, inclinação, extrusão, intrusão, diastema, apinhamento" },
    ],
  },
  {
    title: "Fases e badges",
    items: [
      { kind: "PLANNED_PHASE", label: "Azul tracejado = planejado" },
      { kind: "EXECUTED_PHASE", label: "Verde = executado" },
      { kind: "ADDENDUM", label: "A laranja = adendo (clique para ver data e motivo)" },
      { kind: "MULTI", label: "Badge numérico = múltiplos achados no dente" },
    ],
  },
];

export function OdontogramLegend({
  open,
  pinned,
  onTogglePin,
  onClose,
  visibleLayers,
  onToggleLayer,
}: {
  open: boolean;
  pinned: boolean;
  onTogglePin: () => void;
  onClose: () => void;
  visibleLayers: Set<string>;
  onToggleLayer: (layer: string) => void;
}) {
  if (!open) return null;
  return (
    <div
      className={cn(
        "mt-3 rounded-2xl border bg-surface p-3.5",
        pinned ? "border-primary/50 ring-1 ring-primary/20" : "border-border",
      )}
      role="region"
      aria-label="Legenda visual do odontograma"
    >
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <span className="text-[12px] font-semibold uppercase tracking-[0.1em] text-muted">Legenda visual</span>
          {pinned ? <span className="rounded-full bg-primary-50 px-2 py-0.5 text-[10.5px] font-semibold text-primary-700">Fixada</span> : null}
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onTogglePin}
            aria-pressed={pinned}
            title={pinned ? "Desafixar legenda" : "Fixar legenda"}
            className={cn(
              "inline-flex h-7 items-center gap-1.5 rounded-lg border px-2 text-[11.5px] font-medium transition-colors",
              pinned ? "border-primary/40 bg-primary-50 text-primary-700" : "border-border bg-surface text-muted hover:text-ink",
            )}
          >
            {pinned ? <PinOff className="size-3.5" aria-hidden="true" /> : <Pin className="size-3.5" aria-hidden="true" />}
            {pinned ? "Desafixar" : "Fixar"}
          </button>
          <button
            type="button"
            onClick={onClose}
            title="Fechar legenda"
            aria-label="Fechar legenda"
            className="inline-flex size-7 items-center justify-center rounded-lg border border-border text-muted transition-colors hover:text-ink"
          >
            <X className="size-3.5" aria-hidden="true" />
          </button>
        </div>
      </div>

      <div className="mb-3 flex flex-wrap items-center gap-1.5 border-b border-border pb-3">
        <span className="mr-1 text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">Camadas visíveis:</span>
        {ODONTOGRAM_LAYERS.map((layer) => {
          const visible = visibleLayers.has(layer);
          return (
            <button
              key={layer}
              type="button"
              aria-pressed={visible}
              onClick={() => onToggleLayer(layer)}
              title={visible ? "Ocultar camada na visualização" : "Mostrar camada na visualização"}
              className={cn(
                "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-medium transition-colors",
                visible
                  ? "border-border bg-surface-2/60 text-ink-soft"
                  : "border-dashed border-border bg-surface text-muted line-through opacity-70",
              )}
            >
              <span className="inline-block size-2.5 rounded-sm" style={{ backgroundColor: LAYER_COLORS[layer] }} aria-hidden="true" />
              {odontogramLayerLabel(layer)}
            </button>
          );
        })}
      </div>

      <div className="grid gap-x-5 gap-y-3.5 sm:grid-cols-2 xl:grid-cols-3">
        {SECTIONS.map((section) => (
          <div key={section.title}>
            <h4 className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">{section.title}</h4>
            <ul className="space-y-1">
              {section.items.map((item) => (
                <li key={item.kind + item.label} className="flex items-start gap-2 text-[11.5px] leading-snug text-ink-soft">
                  <Swatch kind={item.kind} />
                  <span>{item.label}</span>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </div>
  );
}
