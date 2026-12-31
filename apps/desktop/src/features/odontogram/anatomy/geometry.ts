// Geometria vetorial paramétrica dos 52 dentes (Bézier suaves a partir do catálogo `anatomy.json`).
// Espelhada em Rust (`crates/application/src/odontogram_art.rs`) para o PDF vetorial.
//
// Convenções:
// - `viewBox` 64×100, eixo axial em x = 32.
// - Coordenadas locais (canônicas): x positivo = MESIAL (espelhado por lado no `map`),
//   y = 0 na borda incisal/oclusal, y = h na linha cervical (CEJ); raízes crescem em +y.
// - Vistas bucais: VESTIBULAR superior e LINGUAL inferior são invertidas (raízes para cima,
//   coroa para baixo, borda incisal junto à linha oclusal em y≈94); VESTIBULAR inferior e
//   LINGUAL superior são naturais (coroa para cima, raízes para baixo, borda em y≈6).
// - Oclusal: sem raízes; face vestibular sempre para fora do arco (topo no superior,
//   base no inferior); mesial sempre aponta para a linha média; palatina/lingual para dentro.
import type { RootDef, ToothDef, ToothView } from "./index";

export type Pt = [number, number];

export const VB_W = 64;
export const VB_H = 100;
export const AXIS_X = 32;

function n2(v: number): string {
  return (Math.round(v * 100) / 100).toString();
}

function pt(p: Pt): string {
  return `${n2(p[0])} ${n2(p[1])}`;
}

/** Converte pontos em path Bézier cúbico (Catmull-Rom) fechado ou aberto. */
export function smoothPath(points: Pt[], closed: boolean, tension = 1): string {
  const n = points.length;
  if (n === 0) return "";
  if (n === 1) return `M ${pt(points[0])}`;
  const at = (i: number): Pt => {
    if (closed) return points[((i % n) + n) % n];
    return points[Math.max(0, Math.min(n - 1, i))];
  };
  const parts: string[] = [`M ${pt(points[0])}`];
  const segs = closed ? n : n - 1;
  for (let i = 0; i < segs; i++) {
    const p0 = at(i - 1);
    const p1 = at(i);
    const p2 = at(i + 1);
    const p3 = at(i + 2);
    const c1: Pt = [p1[0] + ((p2[0] - p0[0]) * tension) / 6, p1[1] + ((p2[1] - p0[1]) * tension) / 6];
    const c2: Pt = [p2[0] - ((p3[0] - p1[0]) * tension) / 6, p2[1] - ((p3[1] - p1[1]) * tension) / 6];
    parts.push(`C ${pt(c1)} ${pt(c2)} ${pt(p2)}`);
  }
  if (closed) parts.push("Z");
  return parts.join(" ");
}

/** Caminho de segmentos retos (polígonos). */
export function polyPath(points: Pt[], closed = true): string {
  if (points.length === 0) return "";
  const parts = [`M ${pt(points[0])}`];
  for (let i = 1; i < points.length; i++) parts.push(`L ${pt(points[i])}`);
  if (closed) parts.push("Z");
  return parts.join(" ");
}

function rotate(x: number, y: number, cx: number, cy: number, deg: number): Pt {
  if (!deg) return [x, y];
  const r = (deg * Math.PI) / 180;
  const c = Math.cos(r);
  const s = Math.sin(r);
  const dx = x - cx;
  const dy = y - cy;
  return [cx + dx * c - dy * s, cy + dx * s + dy * c];
}

export function mirrorOf(tooth: ToothDef): 1 | -1 {
  return tooth.side === "RIGHT" ? 1 : -1;
}

/** Vistas bucais invertidas (raízes para cima / coroa para baixo). */
export function isFlippedView(tooth: ToothDef, view: ToothView): boolean {
  if (view === "VESTIBULAR") return tooth.arch === "UPPER";
  if (view === "LINGUAL") return tooth.arch === "LOWER";
  return false;
}

export interface BuccalFrame {
  mirrorX: 1 | -1;
  flipped: boolean;
  tiltDeg: number;
  h: number;
  /** Converte coordenadas locais canônicas (x mesial+, y para baixo) em coordenadas do viewBox. */
  map: (x: number, y: number) => Pt;
  /** Y fixo da linha do arco ortodôntico (mesmo entre dentes vizinhos). */
  wireY: number;
  /** Y fixo da contenção. */
  retentionY: number;
  /** Direção do movimento de extrusão no viewBox (+1 para baixo, -1 para cima). */
  occlusalDir: 1 | -1;
}

export function buccalFrame(tooth: ToothDef, view: ToothView, tiltDeg = 0): BuccalFrame {
  // A vista palatina/lingual é observada de dentro da boca: é espelhada horizontalmente
  // em relação à vestibular (mesial/distal trocam de lado na tela).
  const mirrorX: 1 | -1 = view === "LINGUAL" ? ((-mirrorOf(tooth)) as 1 | -1) : mirrorOf(tooth);
  const flipped = isFlippedView(tooth, view);
  const h = tooth.crown.h;
  const baseY = flipped ? 94 : 6;
  const pivotY = h * 0.86;
  return {
    mirrorX,
    flipped,
    tiltDeg,
    h,
    wireY: flipped ? 80 : 20,
    retentionY: flipped ? 86 : 14,
    occlusalDir: tooth.arch === "UPPER" ? 1 : -1,
    map: (x, y) => {
      const [rx, ry] = rotate(x, y, 0, pivotY, tiltDeg);
      return [AXIS_X + mirrorX * rx, flipped ? baseY - ry : baseY + ry];
    },
  };
}

// ---------------------------------------------------------------------------
// Coroa — vista bucal (vestibular / palatina / lingual)
// ---------------------------------------------------------------------------

function crownOutlineLocal(tooth: ToothDef): { pts: Pt[]; tension: number } {
  const w = tooth.crown.w;
  const h = tooth.crown.h;
  const group = tooth.group;
  const deciduous = tooth.dentition === "DECIDUOUS";
  if (group === "INCISOR") {
    const pts: Pt[] = [
      [-0.45 * w, 0.075 * h],
      [-0.21 * w, 0.02 * h],
      [0.05 * w, 0.0],
      [0.29 * w, 0.018 * h],
      [0.46 * w, 0.06 * h],
      [0.5 * w, 0.22 * h],
      [0.48 * w, 0.48 * h],
      [0.41 * w, 0.74 * h],
      [0.34 * w, 0.94 * h],
      [0.27 * w, 1.0 * h],
      [0.08 * w, 0.985 * h],
      [-0.1 * w, 0.985 * h],
      [-0.28 * w, 1.0 * h],
      [-0.35 * w, 0.94 * h],
      [-0.43 * w, 0.72 * h],
      [-0.49 * w, 0.46 * h],
      [-0.5 * w, 0.22 * h],
    ];
    return { pts, tension: deciduous ? 0.95 : 0.85 };
  }
  if (group === "CANINE") {
    const pts: Pt[] = [
      [0.0, 0.0],
      [0.22 * w, 0.11 * h],
      [0.42 * w, 0.22 * h],
      [0.5 * w, 0.44 * h],
      [0.45 * w, 0.7 * h],
      [0.34 * w, 0.93 * h],
      [0.24 * w, 1.0 * h],
      [0.0, 0.985 * h],
      [-0.24 * w, 1.0 * h],
      [-0.34 * w, 0.93 * h],
      [-0.46 * w, 0.7 * h],
      [-0.51 * w, 0.44 * h],
      [-0.42 * w, 0.22 * h],
      [-0.22 * w, 0.11 * h],
    ];
    return { pts, tension: 0.82 };
  }
  if (group === "PREMOLAR") {
    const pts: Pt[] = [
      [0.0, 0.0],
      [0.2 * w, 0.06 * h],
      [0.39 * w, 0.15 * h],
      [0.5 * w, 0.36 * h],
      [0.46 * w, 0.64 * h],
      [0.37 * w, 0.9 * h],
      [0.27 * w, 1.0 * h],
      [0.0, 0.985 * h],
      [-0.27 * w, 1.0 * h],
      [-0.37 * w, 0.9 * h],
      [-0.47 * w, 0.64 * h],
      [-0.51 * w, 0.36 * h],
      [-0.39 * w, 0.15 * h],
      [-0.2 * w, 0.065 * h],
    ];
    return { pts, tension: 0.82 };
  }
  // MOLAR — borda oclusal com cúspides vestibulares (2 ou 3).
  const threeBumps = !deciduous && tooth.number === 6 && tooth.arch === "LOWER";
  const top: Pt[] = threeBumps
    ? [
        [-0.43 * w, 0.11 * h],
        [-0.31 * w, 0.03 * h],
        [-0.15 * w, 0.085 * h],
        [0.0, 0.03 * h],
        [0.15 * w, 0.085 * h],
        [0.31 * w, 0.03 * h],
        [0.43 * w, 0.11 * h],
      ]
    : [
        [-0.43 * w, 0.11 * h],
        [-0.29 * w, 0.03 * h],
        [-0.13 * w, 0.085 * h],
        [0.02 * w, 0.085 * h],
        [0.18 * w, 0.03 * h],
        [0.32 * w, 0.075 * h],
        [0.43 * w, 0.11 * h],
      ];
  const bulge = deciduous ? 0.53 : 0.5;
  const bulgeY = deciduous ? 0.46 : 0.32;
  const pts: Pt[] = [
    ...top,
    [bulge * w, bulgeY * h],
    [0.48 * w, 0.6 * h],
    [0.4 * w, 0.88 * h],
    [0.3 * w, 1.0 * h],
    [0.0, 0.985 * h],
    [-0.3 * w, 1.0 * h],
    [-0.4 * w, 0.88 * h],
    [-0.48 * w, 0.6 * h],
    [-bulge * w, bulgeY * h],
  ];
  return { pts, tension: deciduous ? 0.95 : 0.82 };
}

/** Contorno da coroa na vista bucal, em coordenadas do viewBox. */
export function crownPathBuccal(tooth: ToothDef, view: ToothView, tiltDeg = 0): string {
  const frame = buccalFrame(tooth, view, tiltDeg);
  const { pts, tension } = crownOutlineLocal(tooth);
  return smoothPath(
    pts.map(([x, y]) => frame.map(x, y)),
    true,
    tension,
  );
}

/** Zonas clicáveis/coloríveis da coroa na vista bucal (coordenadas do viewBox). */
export function buccalZones(tooth: ToothDef, view: ToothView, tiltDeg = 0): { face: string; d: string }[] {
  const frame = buccalFrame(tooth, view, tiltDeg);
  const w = tooth.crown.w;
  const h = tooth.crown.h;
  const rect = (x0: number, y0: number, x1: number, y1: number): string =>
    polyPath(
      [
        [x0, y0],
        [x1, y0],
        [x1, y1],
        [x0, y1],
      ].map(([x, y]) => frame.map(x, y)),
      true,
    );
  const half = w / 2;
  const occlusalFace = tooth.number <= 3 ? "I" : "O";
  return [
    { face: "M", d: rect(half * 0.6, -2, half + 2, h + 2) },
    { face: "D", d: rect(-half - 2, -2, -half * 0.6, h + 2) },
    { face: occlusalFace, d: rect(-half - 2, -2, half + 2, h * 0.26) },
    { face: "CERVICAL", d: rect(-half - 2, h * 0.8, half + 2, h + 2) },
  ];
}

/** Face principal visível na vista bucal (V na vestibular; P/L na lingual/palatina). */
export function mainBuccalFace(tooth: ToothDef, view: ToothView): string {
  if (view === "VESTIBULAR") return "V";
  return tooth.arch === "UPPER" ? "P" : "L";
}

// ---------------------------------------------------------------------------
// Raízes — vista bucal
// ---------------------------------------------------------------------------

export interface RootGeometry {
  root: RootDef;
  /** Contorno da raiz (fechado). */
  outline: string;
  /** Linha central do canal, do assoalho pulpar ao ápice. */
  canal: string;
  apex: Pt;
  mid: Pt;
  /** Ponto central da raiz no parâmetro t (0 = CEJ, 1 = ápice), em coordenadas do viewBox. */
  centerAt: (t: number) => Pt;
  /** Meia-largura da raiz no parâmetro t. */
  halfWidthAt: (t: number) => number;
}

export function rootBaseY(tooth: ToothDef): number {
  return tooth.crown.h - 2.5;
}

export function rootGeometry(root: RootDef, tooth: ToothDef, frame: BuccalFrame): RootGeometry {
  const baseY = rootBaseY(tooth);
  const L = root.length;
  const centerLocal = (t: number): Pt => [root.x - root.curve * Math.pow(t, 2.2), baseY + L * t];
  const halfWidth = (t: number): number => {
    const k = Math.max(0, 1 - t);
    return (root.w / 2) * Math.pow(k, 0.7) * (1 + 0.1 * Math.sin(Math.PI * t));
  };
  const ts = [0, 0.16, 0.34, 0.54, 0.72, 0.87, 0.96];
  const left: Pt[] = [];
  const right: Pt[] = [];
  for (const t of ts) {
    const [cx, cy] = centerLocal(t);
    const hw = halfWidth(t);
    left.push(frame.map(cx - hw, cy));
    right.push(frame.map(cx + hw, cy));
  }
  const apexLocal = centerLocal(1);
  const apex = frame.map(apexLocal[0], apexLocal[1]);
  const outlinePts = [...left, apex, ...right.reverse()];
  const outline = smoothPath(outlinePts, true, 0.72);
  const p0 = frame.map(root.x, tooth.crown.h - 1);
  const c1 = frame.map(root.x, baseY + L * 0.25);
  const apexC = centerLocal(0.985);
  const c2 = frame.map(apexC[0], baseY + L * 0.62);
  const end = frame.map(apexC[0], apexC[1]);
  const canal = `M ${pt(p0)} C ${pt(c1)} ${pt(c2)} ${pt(end)}`;
  const mid = frame.map(...centerLocal(0.5));
  return {
    root,
    outline,
    canal,
    apex,
    mid,
    centerAt: (t) => frame.map(...centerLocal(t)),
    halfWidthAt: halfWidth,
  };
}

/** Base comum das raízes (tronco radicular) para dentes multirradiculares — evita frestas no CEJ. */
export function rootTrunkPath(tooth: ToothDef, frame: BuccalFrame): string | null {
  if (tooth.roots.length <= 1) return null;
  const span = Math.max(...tooth.roots.map((r) => Math.abs(r.x) + r.w / 2));
  const tw = Math.min(tooth.crown.w * 0.8, span * 2 + 0.6);
  const h = tooth.crown.h;
  const minLen = Math.min(...tooth.roots.map((r) => r.length));
  const depth = Math.min(4.4, minLen * 0.17);
  const pts: Pt[] = [
    [-tw / 2, h - 3],
    [tw / 2, h - 3],
    [tw / 2, h + depth * 0.55],
    [tw * 0.3, h + depth],
    [0, h + depth * 1.12],
    [-tw * 0.3, h + depth],
    [-tw / 2, h + depth * 0.55],
  ];
  return smoothPath(
    pts.map(([x, y]) => frame.map(x, y)),
    true,
    0.75,
  );
}

/** Ordem de desenho: raiz palatina/lingual ao fundo; vestibulares/mesiais à frente. */
export function rootsInDrawOrder(tooth: ToothDef): RootDef[] {
  const rank = (id: string): number => {
    if (id === "ROOT_P" || id === "ROOT_L" || id === "ROOT_V") return 0;
    if (id === "ROOT_ALL") return 1;
    return 2;
  };
  return [...tooth.roots].sort((a, b) => rank(a.id) - rank(b.id));
}

// ---------------------------------------------------------------------------
// Vista oclusal / incisal
// ---------------------------------------------------------------------------

export interface OcclusalFrame {
  mirrorX: 1 | -1;
  ySign: 1 | -1;
  hw: number;
  hd: number;
  rotDeg: number;
  map: (x: number, y: number) => Pt;
}

export type OcclusalKind = "ANTERIOR" | "PREMOLAR" | "UPPER_MOLAR" | "LOWER_MOLAR";

export function occlusalKind(tooth: ToothDef): OcclusalKind {
  if (tooth.group === "INCISOR" || tooth.group === "CANINE") return "ANTERIOR";
  if (tooth.group === "PREMOLAR") return "PREMOLAR";
  return tooth.arch === "UPPER" ? "UPPER_MOLAR" : "LOWER_MOLAR";
}

export function occlusalDims(tooth: ToothDef): { ow: number; od: number } {
  const w = tooth.crown.w;
  const kind = occlusalKind(tooth);
  let ow: number;
  let od: number;
  if (kind === "ANTERIOR") {
    ow = w * (tooth.group === "CANINE" ? 1.34 : 1.3);
    od = Math.max(16, ow * (tooth.group === "CANINE" ? 0.95 : 0.78));
  } else if (kind === "PREMOLAR") {
    ow = w * 1.35;
    od = ow * 1.08;
  } else if (kind === "UPPER_MOLAR") {
    ow = w * 1.25;
    od = ow * 0.92;
  } else {
    ow = w * 1.2;
    od = ow * 0.86;
  }
  const scale = 1.08;
  return { ow: ow * scale, od: od * scale };
}

export function occlusalFrame(tooth: ToothDef, rotDeg = 0): OcclusalFrame {
  const { ow, od } = occlusalDims(tooth);
  const mirrorX = mirrorOf(tooth);
  const ySign: 1 | -1 = tooth.arch === "UPPER" ? 1 : -1;
  return {
    mirrorX,
    ySign,
    hw: ow / 2,
    hd: od / 2,
    rotDeg,
    map: (x, y) => {
      const [rx, ry] = rotate(x, y, 0, 0, rotDeg);
      return [AXIS_X + mirrorX * rx, 50 + ySign * ry];
    },
  };
}

const OCCLUSAL_OUTLINES: Record<OcclusalKind, { pts: Pt[]; tension: number }> = {
  ANTERIOR: {
    pts: [
      [-0.34, -0.9],
      [-0.06, -1.0],
      [0.28, -0.92],
      [0.48, -0.62],
      [0.5, -0.18],
      [0.44, 0.34],
      [0.26, 0.82],
      [0.0, 1.0],
      [-0.24, 0.86],
      [-0.42, 0.4],
      [-0.5, -0.14],
      [-0.48, -0.6],
    ],
    tension: 0.85,
  },
  PREMOLAR: {
    pts: [
      [-0.36, -0.92],
      [0.0, -1.0],
      [0.36, -0.92],
      [0.5, -0.5],
      [0.48, 0.1],
      [0.36, 0.8],
      [0.0, 1.0],
      [-0.36, 0.8],
      [-0.48, 0.1],
      [-0.5, -0.5],
    ],
    tension: 0.6,
  },
  UPPER_MOLAR: {
    pts: [
      [-0.46, -0.7],
      [-0.18, -0.98],
      [0.18, -1.0],
      [0.48, -0.7],
      [0.44, -0.1],
      [0.34, 0.6],
      [0.16, 0.94],
      [-0.16, 0.96],
      [-0.38, 0.52],
      [-0.48, -0.18],
    ],
    tension: 0.62,
  },
  LOWER_MOLAR: {
    pts: [
      [-0.4, -0.88],
      [0.0, -1.0],
      [0.4, -0.88],
      [0.52, -0.3],
      [0.4, 0.62],
      [0.0, 1.0],
      [-0.4, 0.62],
      [-0.52, -0.3],
    ],
    tension: 0.55,
  },
};

function occlusalOutlineLocal(tooth: ToothDef): { pts: Pt[]; tension: number } {
  const kind = occlusalKind(tooth);
  const base = OCCLUSAL_OUTLINES[kind];
  // Segundo/terceiro molares inferiores: contorno mais retangular/arredondado (4 cúspides em cruz).
  if (kind === "LOWER_MOLAR" && tooth.number >= 7) {
    return {
      pts: [
        [-0.46, -0.86],
        [-0.16, -0.98],
        [0.16, -0.98],
        [0.46, -0.86],
        [0.5, -0.28],
        [0.48, 0.46],
        [0.3, 0.9],
        [0.0, 1.0],
        [-0.3, 0.9],
        [-0.48, 0.46],
        [-0.5, -0.28],
      ],
      tension: 0.72,
    };
  }
  return base;
}

/** Contorno oclusal/incisal em coordenadas do viewBox. */
export function occlusalCrownPath(tooth: ToothDef, rotDeg = 0): string {
  const frame = occlusalFrame(tooth, rotDeg);
  const { pts, tension } = occlusalOutlineLocal(tooth);
  return smoothPath(
    pts.map(([x, y]) => frame.map(x * frame.hw, y * frame.hd)),
    true,
    tension,
  );
}

export interface OcclusalZone {
  face: string;
  d: string;
}

/** Cinco zonas da vista oclusal/incisal: V, P/L, M, D e O/I (partição sem sobreposição). */
export function occlusalZones(tooth: ToothDef, rotDeg = 0): OcclusalZone[] {
  const frame = occlusalFrame(tooth, rotDeg);
  const { hw, hd } = frame;
  const kind = occlusalKind(tooth);
  const inner = tooth.arch === "UPPER" ? "P" : "L";
  const rect = (x0: number, y0: number, x1: number, y1: number): string =>
    polyPath(
      [
        [x0, y0],
        [x1, y0],
        [x1, y1],
        [x0, y1],
      ].map(([x, y]) => frame.map(x * hw, y * hd)),
      true,
    );
  const side = kind === "LOWER_MOLAR" ? 0.62 : kind === "UPPER_MOLAR" ? 0.6 : 0.58;
  const zones: OcclusalZone[] = [
    { face: "M", d: rect(side, -1.12, 1.12, 1.12) },
    { face: "D", d: rect(-1.12, -1.12, -side, 1.12) },
  ];
  if (kind === "ANTERIOR") {
    zones.push(
      { face: "I", d: rect(-side, -1.12, side, -0.6) },
      { face: "V", d: rect(-side, -0.6, side, -0.12) },
      { face: inner, d: rect(-side, -0.12, side, 1.12) },
    );
  } else if (kind === "PREMOLAR") {
    zones.push(
      { face: "V", d: rect(-side, -1.12, side, -0.26) },
      { face: "O", d: rect(-side, -0.26, side, 0.26) },
      { face: inner, d: rect(-side, 0.26, side, 1.12) },
    );
  } else {
    zones.push(
      { face: "V", d: rect(-side, -1.12, side, -0.36) },
      { face: "O", d: rect(-side, -0.36, side, 0.36) },
      { face: inner, d: rect(-side, 0.36, side, 1.12) },
    );
  }
  return zones;
}

export interface OcclusalDetail {
  cusps: { x: number; y: number; rx: number; ry: number }[];
  grooves: string[];
  ridges: string[];
  cingulum?: string;
}

/** Detalhes anatômicos decorativos da oclusal (cúspides, sulcos, ponte oblíqua, cíngulo). */
export function occlusalDetails(tooth: ToothDef, rotDeg = 0): OcclusalDetail {
  const frame = occlusalFrame(tooth, rotDeg);
  const { hw, hd } = frame;
  const L = (x: number, y: number): Pt => frame.map(x * hw, y * hd);
  const kind = occlusalKind(tooth);
  const cusps: OcclusalDetail["cusps"] = [];
  const grooves: string[] = [];
  const ridges: string[] = [];
  let cingulum: string | undefined;

  const line = (pts: [number, number][], closed = false): string => smoothPath(pts.map(([x, y]) => L(x, y)), closed, 0.8);
  const cusp = (x: number, y: number, r = 0.14) => {
    const p = L(x, y);
    const edge = L(x + r, y);
    const edgeY = L(x, y + r * (hw / hd));
    cusps.push({ x: p[0], y: p[1], rx: Math.abs(edge[0] - p[0]), ry: Math.abs(edgeY[1] - p[1]) });
  };

  if (kind === "ANTERIOR") {
    cingulum = line([
      [-0.34, 0.5],
      [-0.16, 0.66],
      [0.02, 0.7],
      [0.2, 0.64],
      [0.34, 0.48],
    ]);
    ridges.push(
      line([
        [-0.36, -0.42],
        [-0.1, -0.34],
        [0.16, -0.34],
        [0.38, -0.42],
      ]),
    );
  } else if (kind === "PREMOLAR") {
    cusp(0, -0.55, 0.17);
    cusp(0, 0.55, 0.17);
    grooves.push(line([[0, -0.92], [0, -0.3]]));
    grooves.push(line([[0, 0.3], [0, 0.92]]));
    grooves.push(line([[-0.34, 0], [-0.08, 0]]));
    grooves.push(line([[0.08, 0], [0.34, 0]]));
    ridges.push(
      line([
        [-0.36, -0.16],
        [-0.12, -0.08],
        [0.12, -0.08],
        [0.36, -0.16],
      ]),
    );
    ridges.push(
      line([
        [-0.36, 0.16],
        [-0.12, 0.08],
        [0.12, 0.08],
        [0.36, 0.16],
      ]),
    );
  } else if (kind === "UPPER_MOLAR") {
    cusp(0.26, -0.56, 0.16);
    cusp(-0.26, -0.56, 0.16);
    cusp(0.22, 0.56, 0.15);
    cusp(-0.24, 0.56, 0.15);
    grooves.push(line([[-0.34, -0.06], [-0.12, 0.04], [0.12, 0.02], [0.34, -0.04]]));
    grooves.push(line([[0.02, -0.92], [0.02, -0.2]]));
    grooves.push(line([[0.0, 0.2], [0.02, 0.9]]));
    grooves.push(line([[-0.38, 0.26], [-0.2, 0.12]]));
    grooves.push(line([[0.2, 0.12], [0.36, 0.24]]));
    if (tooth.number === 6) {
      // Ponte de esmalte oblíqua (crista oblíqua) — 16/26 e primeiros molares decíduos.
      ridges.push(line([[0.24, 0.5], [0.06, 0.18], [-0.08, -0.18], [-0.24, -0.5]]));
      ridges.push(line([[0.16, 0.46], [0.0, 0.16], [-0.12, -0.16], [-0.28, -0.44]]));
    }
  } else {
    if (tooth.number === 6) {
      // 36/46: 5 cúspides (3 vestibulares + 2 linguais), sulcos em Y.
      cusp(0.32, -0.55, 0.15);
      cusp(0.0, -0.62, 0.15);
      cusp(-0.32, -0.55, 0.15);
      cusp(0.25, 0.55, 0.16);
      cusp(-0.25, 0.55, 0.16);
      grooves.push(line([[-0.34, 0.0], [-0.1, 0.06], [0.1, 0.06], [0.34, 0.0]]));
      grooves.push(line([[-0.16, 0.06], [-0.18, -0.5]]));
      grooves.push(line([[0.16, 0.06], [0.18, -0.5]]));
      grooves.push(line([[0.0, 0.06], [0.0, 0.9]]));
    } else {
      // 37/47 e 38/48: 4 cúspides em cruz.
      cusp(0.26, -0.54, 0.16);
      cusp(-0.26, -0.54, 0.16);
      cusp(0.24, 0.54, 0.16);
      cusp(-0.24, 0.54, 0.16);
      grooves.push(line([[-0.38, 0.0], [0.0, 0.02], [0.38, 0.0]]));
      grooves.push(line([[0.0, -0.9], [0.0, 0.0], [0.0, 0.9]]));
    }
  }
  return { cusps, grooves, ridges, cingulum };
}

/** Posição do hexágono/plataforma do implante na vista oclusal (coordenadas do viewBox). */
export function occlusalImplantCap(tooth: ToothDef, rotDeg = 0): { cx: number; cy: number; r: number } {
  const p = occlusalFrame(tooth, rotDeg).map(0, 0);
  return { cx: p[0], cy: p[1], r: 8 };
}
