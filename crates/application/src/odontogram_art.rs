//! Arte vetorial do odontograma para o PDF: mesma biblioteca anatômica (`anatomy.json` v2) e
//! mesmas regras de orientação/espelhamento do `ToothSvg` do frontend.
//!
//! Convenções (idênticas ao TS em `apps/desktop/src/features/odontogram/anatomy/geometry.ts`):
//! - viewBox 64×100, eixo axial em x = 32.
//! - Coordenadas locais canônicas: x positivo = MESIAL (espelhado por lado), y = 0 na borda
//!   incisal/oclusal, y = h na linha cervical (CEJ); raízes crescem em +y.
//! - VESTIBULAR superior e LINGUAL inferior são invertidas (raízes para cima, coroa para baixo);
//!   VESTIBULAR inferior e LINGUAL superior são naturais (coroa em cima, raízes para baixo).
//! - OCLUSAL nunca desenha raízes nem parafuso de implante de pé.

#![allow(clippy::too_many_arguments)]

use crate::pdf::{PathCmd, PdfBuilder, PdfPathStyle, Rgb};
use odontoclinic_shared::dto::OdontogramEntryDto;
use serde::Deserialize;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::OnceLock;

pub type Pt = (f32, f32);

// ---------------------------------------------------------------------------
// Catálogo anatômico (v2)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct AnatomyFile {
    pub teeth: HashMap<String, ToothDef>,
}

#[derive(Deserialize, Clone)]
pub struct ToothDef {
    #[allow(dead_code)]
    pub code: String,
    pub name: String,
    pub dentition: String,
    #[allow(dead_code)]
    pub quadrant: i64,
    pub number: i64,
    pub arch: String,
    pub side: String,
    pub group: String,
    pub crown: CrownDef,
    pub roots: Vec<RootDef>,
}

#[derive(Deserialize, Clone)]
pub struct CrownDef {
    pub w: f32,
    pub h: f32,
    #[allow(dead_code)]
    #[serde(default)]
    pub shape: String,
}

#[derive(Deserialize, Clone)]
pub struct RootDef {
    pub id: String,
    pub label: String,
    pub x: f32,
    pub w: f32,
    pub length: f32,
    pub curve: f32,
}

pub fn anatomy() -> &'static AnatomyFile {
    static ANATOMY: OnceLock<AnatomyFile> = OnceLock::new();
    ANATOMY.get_or_init(|| {
        let raw = include_str!("../../../shared/odontogram/anatomy.json");
        serde_json::from_str::<AnatomyFile>(raw).unwrap_or(AnatomyFile {
            teeth: HashMap::new(),
        })
    })
}

pub const VB_W: f32 = 64.0;
pub const VB_H: f32 = 100.0;
pub const AXIS_X: f32 = 32.0;

// ---------------------------------------------------------------------------
// Cores (tema claro, fundo branco do PDF)
// ---------------------------------------------------------------------------

const fn hex(v: u32) -> Rgb {
    [
        ((v >> 16) & 0xff) as u8,
        ((v >> 8) & 0xff) as u8,
        (v & 0xff) as u8,
    ]
}

/// Converte um hexadecimal `0xRRGGBB` em `Rgb`.
pub fn rgb(v: u32) -> Rgb {
    hex(v)
}

pub const C_ENAMEL_FILL: Rgb = hex(0xfdfcf9);
pub const C_ENAMEL_STROKE: Rgb = hex(0x3f4a57);
pub const C_ROOT_FILL: Rgb = hex(0xfdf8f1);
pub const C_ROOT_STROKE: Rgb = hex(0x6b5a48);
pub const C_RESIDUAL_FILL: Rgb = hex(0xfca5a5);
pub const C_RESIDUAL_STROKE: Rgb = hex(0x7f1d1d);
pub const C_RESIDUAL_CAP: Rgb = hex(0x450a0a);
pub const C_METAL: Rgb = hex(0xcbd5e1);
pub const C_METAL_DARK: Rgb = hex(0x475569);
pub const C_METAL_STROKE: Rgb = hex(0x334155);
pub const C_GHOST: Rgb = hex(0x94a3b8);
pub const C_PLANNED: Rgb = hex(0x2563eb);
pub const C_EXECUTED: Rgb = hex(0x16a34a);
pub const C_ENDO: Rgb = hex(0x7c3aed);
pub const C_ENDO_DARK: Rgb = hex(0x5b21b6);
pub const C_ENDO_INDICATED: Rgb = hex(0xdc2626);
pub const C_RETREATMENT: Rgb = hex(0xd97706);
pub const C_LESION: Rgb = hex(0xdc2626);
pub const C_LESION_FILL: Rgb = hex(0xfecaca);
pub const C_IMPLANT: Rgb = hex(0x0d9488);
pub const C_IMPLANT_DARK: Rgb = hex(0x0f766e);
pub const C_IMPLANT_PLANNED: Rgb = hex(0x0891b2);
pub const C_IMPLANT_PLANNED_FILL: Rgb = hex(0xcffafe);
pub const C_CERVICAL: Rgb = hex(0xfb7185);
pub const C_PERIO: Rgb = hex(0x16a34a);
pub const C_BLEEDING: Rgb = hex(0xe11d48);
pub const C_FURCA: Rgb = hex(0xea580c);
pub const C_ABSENT_X: Rgb = hex(0xdc2626);
pub const C_WIRE: Rgb = hex(0x475569);
pub const C_BRACKET: Rgb = hex(0x64748b);
pub const C_WHITE: Rgb = hex(0xffffff);

/// Cor base da condição (mesma tabela de `lib/clinical.ts` / editor / rodapé).
pub fn condition_color(condition: &str) -> Rgb {
    match condition {
        "SADIO" => hex(0x10b981),
        "CARIE" | "CARIE_CERVICAL" | "CARIE_RECIDIVANTE" => hex(0xdc2626),
        "RESTAURACAO" => hex(0x2563eb),
        "RESTAURACAO_DEFICIENTE" => hex(0xea580c),
        "RESTAURACAO_PLANEJADA" => hex(0x2563eb),
        "RESTAURACAO_PROVISORIA" => hex(0x60a5fa),
        "SELANTE" => hex(0x06b6d4),
        "DESGASTE" => hex(0xea580c),
        "FRATURA" => hex(0xbe123c),
        "FACETA" => hex(0xd97706),
        "ENDODONTIA" | "RETRATAMENTO_ENDODONTICO" | "PINO" | "APICECTOMIA" => hex(0x7c3aed),
        "ENDODONTIA_INDICADA" | "LESAO_PERIAPICAL" => hex(0x9333ea),
        "NECROSE_PULPAR" => hex(0x6d28d9),
        "PULPOTOMIA" => hex(0x8b5cf6),
        "FISTULA" | "OUTRO" => hex(0xa855f7),
        "FRATURA_RADICULAR" => hex(0xbe123c),
        "IMPLANTE" => hex(0x0d9488),
        "COROA" => hex(0xd97706),
        "COROA_PROVISORIA" => hex(0xf59e0b),
        "PONTE_PILAR" | "PONTICO" | "PPR" | "PT" => hex(0xb45309),
        "CONECTOR" => hex(0xd97706),
        "ORTODONTIA" | "CONTENCAO" | "GIROVERSIA" | "INCLINACAO_MESIAL" | "INCLINACAO_DISTAL"
        | "EXTRUSAO" | "INTRUSAO" | "DIASTEMA" | "APINHAMENTO" | "MOBILIDADE"
        | "RECESSAO_GENGIVAL" | "LESAO_FURCA" | "SANGRAMENTO_PERIODONTAL" => hex(0x16a34a),
        "INCLUSO" | "SEMI_INCLUSO" | "AUSENTE" | "EXODONTIA" => hex(0x64748b),
        "RAIZ_RESIDUAL" => hex(0x991b1b),
        "EXODONTIA_INDICADA" => hex(0xf97316),
        _ => hex(0x94a3b8),
    }
}

/// Cor representativa da camada (legenda).
pub fn layer_color(layer: &str) -> Rgb {
    match layer {
        "PRESENCE" => hex(0x64748b),
        "ROOT_ENDO" => hex(0x7c3aed),
        "IMPLANT" => hex(0x0d9488),
        "CORONAL_FACE" => hex(0x2563eb),
        "PROSTHESIS" => hex(0xb45309),
        "ORTHO_PERIO" => hex(0x16a34a),
        _ => hex(0x64748b),
    }
}

// ---------------------------------------------------------------------------
// Caminhos e transformações
// ---------------------------------------------------------------------------

fn rotate(x: f32, y: f32, cx: f32, cy: f32, deg: f32) -> Pt {
    if deg == 0.0 {
        return (x, y);
    }
    let r = deg.to_radians();
    let (c, s) = (r.cos(), r.sin());
    let dx = x - cx;
    let dy = y - cy;
    (cx + dx * c - dy * s, cy + dx * s + dy * c)
}

/// Converte pontos em caminho Bézier cúbico (Catmull-Rom), fechado ou aberto.
pub fn smooth(points: &[Pt], closed: bool, tension: f32) -> Vec<PathCmd> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![PathCmd::Move(points[0].0, points[0].1)];
    }
    let at = |i: isize| -> Pt {
        if closed {
            let m = n as isize;
            points[(((i % m) + m) % m) as usize]
        } else {
            points[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let mut cmds = vec![PathCmd::Move(points[0].0, points[0].1)];
    let segs = if closed { n } else { n - 1 } as isize;
    for i in 0..segs {
        let p0 = at(i - 1);
        let p1 = at(i);
        let p2 = at(i + 1);
        let p3 = at(i + 2);
        let c1 = (
            p1.0 + (p2.0 - p0.0) * tension / 6.0,
            p1.1 + (p2.1 - p0.1) * tension / 6.0,
        );
        let c2 = (
            p2.0 - (p3.0 - p1.0) * tension / 6.0,
            p2.1 - (p3.1 - p1.1) * tension / 6.0,
        );
        cmds.push(PathCmd::Curve(c1.0, c1.1, c2.0, c2.1, p2.0, p2.1));
    }
    if closed {
        cmds.push(PathCmd::Close);
    }
    cmds
}

/// Caminho de segmentos retos (polígonos).
pub fn poly(points: &[Pt], closed: bool) -> Vec<PathCmd> {
    if points.is_empty() {
        return Vec::new();
    }
    let mut cmds = vec![PathCmd::Move(points[0].0, points[0].1)];
    for p in &points[1..] {
        cmds.push(PathCmd::Line(p.0, p.1));
    }
    if closed {
        cmds.push(PathCmd::Close);
    }
    cmds
}

/// Aplica uma transformação linear+translação a um caminho.
pub fn map_cmds(cmds: &[PathCmd], f: &impl Fn(f32, f32) -> Pt) -> Vec<PathCmd> {
    cmds.iter()
        .map(|c| match *c {
            PathCmd::Move(x, y) => {
                let p = f(x, y);
                PathCmd::Move(p.0, p.1)
            }
            PathCmd::Line(x, y) => {
                let p = f(x, y);
                PathCmd::Line(p.0, p.1)
            }
            PathCmd::Curve(x1, y1, x2, y2, x3, y3) => {
                let a = f(x1, y1);
                let b = f(x2, y2);
                let c = f(x3, y3);
                PathCmd::Curve(a.0, a.1, b.0, b.1, c.0, c.1)
            }
            PathCmd::Close => PathCmd::Close,
        })
        .collect()
}

/// Círculo aproximado por 4 curvas Bézier.
pub fn circle_cmds(cx: f32, cy: f32, r: f32) -> Vec<PathCmd> {
    let k = 0.5523 * r;
    vec![
        PathCmd::Move(cx + r, cy),
        PathCmd::Curve(cx + r, cy + k, cx + k, cy + r, cx, cy + r),
        PathCmd::Curve(cx - k, cy + r, cx - r, cy + k, cx - r, cy),
        PathCmd::Curve(cx - r, cy - k, cx - k, cy - r, cx, cy - r),
        PathCmd::Curve(cx + k, cy - r, cx + r, cy - k, cx + r, cy),
        PathCmd::Close,
    ]
}

/// Elipse aproximada por 4 curvas Bézier.
pub fn ellipse_cmds(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<PathCmd> {
    let kx = 0.5523 * rx;
    let ky = 0.5523 * ry;
    vec![
        PathCmd::Move(cx + rx, cy),
        PathCmd::Curve(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry),
        PathCmd::Curve(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy),
        PathCmd::Curve(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry),
        PathCmd::Curve(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy),
        PathCmd::Close,
    ]
}

// ---------------------------------------------------------------------------
// Vista bucal (vestibular / palatina / lingual)
// ---------------------------------------------------------------------------

pub fn mirror_of(tooth: &ToothDef) -> f32 {
    if tooth.side == "RIGHT" {
        1.0
    } else {
        -1.0
    }
}

/// Vistas bucais invertidas (raízes para cima / coroa para baixo).
pub fn is_flipped_view(tooth: &ToothDef, view: &str) -> bool {
    match view {
        "VESTIBULAR" => tooth.arch == "UPPER",
        "LINGUAL" => tooth.arch == "LOWER",
        _ => false,
    }
}

#[derive(Clone, Copy)]
pub struct BuccalFrame {
    pub mirror_x: f32,
    pub flipped: bool,
    pub tilt_deg: f32,
    pub h: f32,
    pub base_y: f32,
    pub pivot_y: f32,
    /// Y fixo da linha do arco ortodôntico (mesmo entre dentes vizinhos).
    pub wire_y: f32,
    /// Y fixo da contenção.
    pub retention_y: f32,
    /// Direção do movimento de extrusão no viewBox (+1 para baixo, -1 para cima).
    pub occlusal_dir: f32,
}

impl BuccalFrame {
    /// Converte coordenadas locais canônicas (x mesial+, y para baixo) no viewBox.
    pub fn map(&self, x: f32, y: f32) -> Pt {
        let (rx, ry) = rotate(x, y, 0.0, self.pivot_y, self.tilt_deg);
        (
            AXIS_X + self.mirror_x * rx,
            if self.flipped {
                self.base_y - ry
            } else {
                self.base_y + ry
            },
        )
    }
}

pub fn buccal_frame(tooth: &ToothDef, view: &str, tilt_deg: f32) -> BuccalFrame {
    let flipped = is_flipped_view(tooth, view);
    let h = tooth.crown.h;
    // A vista palatina/lingual é observada de dentro da boca: espelhada em x em
    // relação à vestibular (mesial/distal trocam de lado na tela).
    let mirror_x = if view == "LINGUAL" {
        -mirror_of(tooth)
    } else {
        mirror_of(tooth)
    };
    BuccalFrame {
        mirror_x,
        flipped,
        tilt_deg,
        h,
        base_y: if flipped { 94.0 } else { 6.0 },
        pivot_y: h * 0.86,
        wire_y: if flipped { 80.0 } else { 20.0 },
        retention_y: if flipped { 86.0 } else { 14.0 },
        occlusal_dir: if tooth.arch == "UPPER" { 1.0 } else { -1.0 },
    }
}

fn crown_outline_local(tooth: &ToothDef) -> (Vec<Pt>, f32) {
    let w = tooth.crown.w;
    let h = tooth.crown.h;
    let deciduous = tooth.dentition == "DECIDUOUS";
    match tooth.group.as_str() {
        "INCISOR" => {
            let pts = vec![
                (-0.45 * w, 0.075 * h),
                (-0.21 * w, 0.02 * h),
                (0.05 * w, 0.0),
                (0.29 * w, 0.018 * h),
                (0.46 * w, 0.06 * h),
                (0.5 * w, 0.22 * h),
                (0.48 * w, 0.48 * h),
                (0.41 * w, 0.74 * h),
                (0.34 * w, 0.94 * h),
                (0.27 * w, 1.0 * h),
                (0.08 * w, 0.985 * h),
                (-0.1 * w, 0.985 * h),
                (-0.28 * w, 1.0 * h),
                (-0.35 * w, 0.94 * h),
                (-0.43 * w, 0.72 * h),
                (-0.49 * w, 0.46 * h),
                (-0.5 * w, 0.22 * h),
            ];
            (pts, if deciduous { 0.95 } else { 0.85 })
        }
        "CANINE" => {
            let pts = vec![
                (0.0, 0.0),
                (0.22 * w, 0.11 * h),
                (0.42 * w, 0.22 * h),
                (0.5 * w, 0.44 * h),
                (0.45 * w, 0.7 * h),
                (0.34 * w, 0.93 * h),
                (0.24 * w, 1.0 * h),
                (0.0, 0.985 * h),
                (-0.24 * w, 1.0 * h),
                (-0.34 * w, 0.93 * h),
                (-0.46 * w, 0.7 * h),
                (-0.51 * w, 0.44 * h),
                (-0.42 * w, 0.22 * h),
                (-0.22 * w, 0.11 * h),
            ];
            (pts, 0.82)
        }
        "PREMOLAR" => {
            let pts = vec![
                (0.0, 0.0),
                (0.2 * w, 0.06 * h),
                (0.39 * w, 0.15 * h),
                (0.5 * w, 0.36 * h),
                (0.46 * w, 0.64 * h),
                (0.37 * w, 0.9 * h),
                (0.27 * w, 1.0 * h),
                (0.0, 0.985 * h),
                (-0.27 * w, 1.0 * h),
                (-0.37 * w, 0.9 * h),
                (-0.47 * w, 0.64 * h),
                (-0.51 * w, 0.36 * h),
                (-0.39 * w, 0.15 * h),
                (-0.2 * w, 0.065 * h),
            ];
            (pts, 0.82)
        }
        _ => {
            // MOLAR — borda oclusal com cúspides vestibulares (2 ou 3).
            let three_bumps = !deciduous && tooth.number == 6 && tooth.arch == "LOWER";
            let mut pts: Vec<Pt> = if three_bumps {
                vec![
                    (-0.43 * w, 0.11 * h),
                    (-0.31 * w, 0.03 * h),
                    (-0.15 * w, 0.085 * h),
                    (0.0, 0.03 * h),
                    (0.15 * w, 0.085 * h),
                    (0.31 * w, 0.03 * h),
                    (0.43 * w, 0.11 * h),
                ]
            } else {
                vec![
                    (-0.43 * w, 0.11 * h),
                    (-0.29 * w, 0.03 * h),
                    (-0.13 * w, 0.085 * h),
                    (0.02 * w, 0.085 * h),
                    (0.18 * w, 0.03 * h),
                    (0.32 * w, 0.075 * h),
                    (0.43 * w, 0.11 * h),
                ]
            };
            let bulge = if deciduous { 0.53 } else { 0.5 };
            let bulge_y = if deciduous { 0.46 } else { 0.32 };
            pts.extend([
                (bulge * w, bulge_y * h),
                (0.48 * w, 0.6 * h),
                (0.4 * w, 0.88 * h),
                (0.3 * w, 1.0 * h),
                (0.0, 0.985 * h),
                (-0.3 * w, 1.0 * h),
                (-0.4 * w, 0.88 * h),
                (-0.48 * w, 0.6 * h),
                (-bulge * w, bulge_y * h),
            ]);
            (pts, if deciduous { 0.95 } else { 0.82 })
        }
    }
}

/// Contorno da coroa na vista bucal, em coordenadas do viewBox.
pub fn crown_path_buccal(tooth: &ToothDef, view: &str, tilt_deg: f32) -> Vec<PathCmd> {
    let frame = buccal_frame(tooth, view, tilt_deg);
    let (pts, tension) = crown_outline_local(tooth);
    let mapped: Vec<Pt> = pts.iter().map(|p| frame.map(p.0, p.1)).collect();
    smooth(&mapped, true, tension)
}

/// Zonas coloríveis da coroa na vista bucal (coordenadas do viewBox): M, D, O/I e CERVICAL.
pub fn buccal_zones(tooth: &ToothDef, view: &str, tilt_deg: f32) -> Vec<(String, Vec<PathCmd>)> {
    let frame = buccal_frame(tooth, view, tilt_deg);
    let w = tooth.crown.w;
    let h = tooth.crown.h;
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> Vec<PathCmd> {
        let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let mapped: Vec<Pt> = pts.iter().map(|p| frame.map(p.0, p.1)).collect();
        poly(&mapped, true)
    };
    let half = w / 2.0;
    let occlusal_face = if tooth.number <= 3 { "I" } else { "O" };
    vec![
        ("M".to_string(), rect(half * 0.6, -2.0, half + 2.0, h + 2.0)),
        (
            "D".to_string(),
            rect(-half - 2.0, -2.0, -half * 0.6, h + 2.0),
        ),
        (
            occlusal_face.to_string(),
            rect(-half - 2.0, -2.0, half + 2.0, h * 0.26),
        ),
        (
            "CERVICAL".to_string(),
            rect(-half - 2.0, h * 0.8, half + 2.0, h + 2.0),
        ),
    ]
}

/// Face principal visível na vista bucal (V na vestibular; P/L na lingual/palatina).
pub fn main_buccal_face(tooth: &ToothDef, view: &str) -> &'static str {
    if view == "VESTIBULAR" {
        "V"
    } else if tooth.arch == "UPPER" {
        "P"
    } else {
        "L"
    }
}

// ---------------------------------------------------------------------------
// Raízes — vista bucal
// ---------------------------------------------------------------------------

pub fn root_base_y(tooth: &ToothDef) -> f32 {
    tooth.crown.h - 2.5
}

pub struct RootGeometry<'a> {
    pub root: &'a RootDef,
    /// Contorno da raiz (fechado).
    pub outline: Vec<PathCmd>,
    /// Linha central do canal, do assoalho pulpar ao ápice.
    pub canal: Vec<PathCmd>,
    pub apex: Pt,
    pub mid: Pt,
    frame: BuccalFrame,
    base_y: f32,
}

impl<'a> RootGeometry<'a> {
    fn center_local(&self, t: f32) -> Pt {
        let r = self.root;
        (
            r.x - r.curve * t.powf(2.2),
            self.base_y + r.length * t,
        )
    }
    /// Ponto central da raiz no parâmetro t (0 = CEJ, 1 = ápice), no viewBox.
    pub fn center_at(&self, t: f32) -> Pt {
        let c = self.center_local(t);
        self.frame.map(c.0, c.1)
    }
    /// Meia-largura da raiz no parâmetro t.
    pub fn half_width_at(&self, t: f32) -> f32 {
        let k = (1.0 - t).max(0.0);
        (self.root.w / 2.0) * k.powf(0.7) * (1.0 + 0.1 * (PI * t).sin())
    }
}

pub fn root_geometry<'a>(
    root: &'a RootDef,
    tooth: &ToothDef,
    frame: &BuccalFrame,
) -> RootGeometry<'a> {
    let base_y = root_base_y(tooth);
    let l = root.length;
    let center_local = |t: f32| -> Pt {
        (
            root.x - root.curve * t.powf(2.2),
            base_y + l * t,
        )
    };
    let half_width = |t: f32| -> f32 {
        let k = (1.0 - t).max(0.0);
        (root.w / 2.0) * k.powf(0.7) * (1.0 + 0.1 * (PI * t).sin())
    };
    let ts = [0.0_f32, 0.16, 0.34, 0.54, 0.72, 0.87, 0.96];
    let mut left: Vec<Pt> = Vec::new();
    let mut right: Vec<Pt> = Vec::new();
    for t in ts {
        let (cx, cy) = center_local(t);
        let hw = half_width(t);
        left.push(frame.map(cx - hw, cy));
        right.push(frame.map(cx + hw, cy));
    }
    let apex_local = center_local(1.0);
    let apex = frame.map(apex_local.0, apex_local.1);
    let mut outline_pts = left;
    outline_pts.push(apex);
    outline_pts.extend(right.into_iter().rev());
    let outline = smooth(&outline_pts, true, 0.72);
    let p0 = frame.map(root.x, tooth.crown.h - 1.0);
    let c1 = frame.map(root.x, base_y + l * 0.25);
    let apex_c = center_local(0.985);
    let c2 = frame.map(apex_c.0, base_y + l * 0.62);
    let end = frame.map(apex_c.0, apex_c.1);
    let canal = vec![
        PathCmd::Move(p0.0, p0.1),
        PathCmd::Curve(c1.0, c1.1, c2.0, c2.1, end.0, end.1),
    ];
    let mid_local = center_local(0.5);
    let mid = frame.map(mid_local.0, mid_local.1);
    RootGeometry {
        root,
        outline,
        canal,
        apex,
        mid,
        frame: *frame,
        base_y,
    }
}

/// Base comum das raízes (tronco radicular) para dentes multirradiculares — evita frestas no CEJ.
pub fn root_trunk_path(tooth: &ToothDef, frame: &BuccalFrame) -> Option<Vec<PathCmd>> {
    if tooth.roots.len() <= 1 {
        return None;
    }
    let span = tooth
        .roots
        .iter()
        .map(|r| r.x.abs() + r.w / 2.0)
        .fold(0.0_f32, f32::max);
    let tw = (tooth.crown.w * 0.8).min(span * 2.0 + 0.6);
    let h = tooth.crown.h;
    let min_len = tooth
        .roots
        .iter()
        .map(|r| r.length)
        .fold(f32::MAX, f32::min);
    let depth = 4.4_f32.min(min_len * 0.17);
    let pts: Vec<Pt> = [
        (-tw / 2.0, h - 3.0),
        (tw / 2.0, h - 3.0),
        (tw / 2.0, h + depth * 0.55),
        (tw * 0.3, h + depth),
        (0.0, h + depth * 1.12),
        (-tw * 0.3, h + depth),
        (-tw / 2.0, h + depth * 0.55),
    ]
    .iter()
    .map(|p| frame.map(p.0, p.1))
    .collect();
    Some(smooth(&pts, true, 0.75))
}

/// Ordem de desenho: raiz palatina/lingual ao fundo; vestibulares/mesiais à frente.
pub fn roots_in_draw_order(tooth: &ToothDef) -> Vec<&RootDef> {
    let rank = |id: &str| -> u8 {
        match id {
            "ROOT_P" | "ROOT_L" | "ROOT_V" => 0,
            "ROOT_ALL" => 1,
            _ => 2,
        }
    };
    let mut roots: Vec<&RootDef> = tooth.roots.iter().collect();
    roots.sort_by_key(|r| rank(&r.id));
    roots
}

// ---------------------------------------------------------------------------
// Vista oclusal / incisal (nunca desenha raízes nem parafuso de pé)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct OcclusalFrame {
    pub mirror_x: f32,
    pub y_sign: f32,
    pub hw: f32,
    pub hd: f32,
    pub rot_deg: f32,
}

impl OcclusalFrame {
    pub fn map(&self, x: f32, y: f32) -> Pt {
        let (rx, ry) = rotate(x, y, 0.0, 0.0, self.rot_deg);
        (AXIS_X + self.mirror_x * rx, 50.0 + self.y_sign * ry)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OcclusalKind {
    Anterior,
    Premolar,
    UpperMolar,
    LowerMolar,
}

pub fn occlusal_kind(tooth: &ToothDef) -> OcclusalKind {
    match tooth.group.as_str() {
        "INCISOR" | "CANINE" => OcclusalKind::Anterior,
        "PREMOLAR" => OcclusalKind::Premolar,
        _ => {
            if tooth.arch == "UPPER" {
                OcclusalKind::UpperMolar
            } else {
                OcclusalKind::LowerMolar
            }
        }
    }
}

pub fn occlusal_dims(tooth: &ToothDef) -> (f32, f32) {
    let w = tooth.crown.w;
    let kind = occlusal_kind(tooth);
    let (ow, od) = match kind {
        OcclusalKind::Anterior => {
            let ow = w * if tooth.group == "CANINE" { 1.34 } else { 1.3 };
            let od = 16.0_f32.max(ow * if tooth.group == "CANINE" { 0.95 } else { 0.78 });
            (ow, od)
        }
        OcclusalKind::Premolar => {
            let ow = w * 1.35;
            (ow, ow * 1.08)
        }
        OcclusalKind::UpperMolar => {
            let ow = w * 1.25;
            (ow, ow * 0.92)
        }
        OcclusalKind::LowerMolar => {
            let ow = w * 1.2;
            (ow, ow * 0.86)
        }
    };
    let scale = 1.08;
    (ow * scale, od * scale)
}

pub fn occlusal_frame(tooth: &ToothDef, rot_deg: f32) -> OcclusalFrame {
    let (ow, od) = occlusal_dims(tooth);
    OcclusalFrame {
        mirror_x: mirror_of(tooth),
        y_sign: if tooth.arch == "UPPER" { 1.0 } else { -1.0 },
        hw: ow / 2.0,
        hd: od / 2.0,
        rot_deg,
    }
}

fn occlusal_outline_local(tooth: &ToothDef) -> (Vec<Pt>, f32) {
    let kind = occlusal_kind(tooth);
    match kind {
        OcclusalKind::Anterior => (
            vec![
                (-0.34, -0.9),
                (-0.06, -1.0),
                (0.28, -0.92),
                (0.48, -0.62),
                (0.5, -0.18),
                (0.44, 0.34),
                (0.26, 0.82),
                (0.0, 1.0),
                (-0.24, 0.86),
                (-0.42, 0.4),
                (-0.5, -0.14),
                (-0.48, -0.6),
            ],
            0.85,
        ),
        OcclusalKind::Premolar => (
            vec![
                (-0.36, -0.92),
                (0.0, -1.0),
                (0.36, -0.92),
                (0.5, -0.5),
                (0.48, 0.1),
                (0.36, 0.8),
                (0.0, 1.0),
                (-0.36, 0.8),
                (-0.48, 0.1),
                (-0.5, -0.5),
            ],
            0.6,
        ),
        OcclusalKind::UpperMolar => (
            vec![
                (-0.46, -0.7),
                (-0.18, -0.98),
                (0.18, -1.0),
                (0.48, -0.7),
                (0.44, -0.1),
                (0.34, 0.6),
                (0.16, 0.94),
                (-0.16, 0.96),
                (-0.38, 0.52),
                (-0.48, -0.18),
            ],
            0.62,
        ),
        OcclusalKind::LowerMolar => {
            if tooth.number >= 7 {
                (
                    vec![
                        (-0.46, -0.86),
                        (-0.16, -0.98),
                        (0.16, -0.98),
                        (0.46, -0.86),
                        (0.5, -0.28),
                        (0.48, 0.46),
                        (0.3, 0.9),
                        (0.0, 1.0),
                        (-0.3, 0.9),
                        (-0.48, 0.46),
                        (-0.5, -0.28),
                    ],
                    0.72,
                )
            } else {
                (
                    vec![
                        (-0.4, -0.88),
                        (0.0, -1.0),
                        (0.4, -0.88),
                        (0.52, -0.3),
                        (0.4, 0.62),
                        (0.0, 1.0),
                        (-0.4, 0.62),
                        (-0.52, -0.3),
                    ],
                    0.55,
                )
            }
        }
    }
}

/// Contorno oclusal/incisal em coordenadas do viewBox.
pub fn occlusal_crown_path(tooth: &ToothDef, rot_deg: f32) -> Vec<PathCmd> {
    let frame = occlusal_frame(tooth, rot_deg);
    let (pts, tension) = occlusal_outline_local(tooth);
    let mapped: Vec<Pt> = pts
        .iter()
        .map(|p| frame.map(p.0 * frame.hw, p.1 * frame.hd))
        .collect();
    smooth(&mapped, true, tension)
}

/// Cinco zonas da vista oclusal/incisal: V, P/L, M, D e O/I (partição sem sobreposição).
pub fn occlusal_zones(tooth: &ToothDef, rot_deg: f32) -> Vec<(String, Vec<PathCmd>)> {
    let frame = occlusal_frame(tooth, rot_deg);
    let (hw, hd) = (frame.hw, frame.hd);
    let kind = occlusal_kind(tooth);
    let inner = if tooth.arch == "UPPER" { "P" } else { "L" };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> Vec<PathCmd> {
        let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let mapped: Vec<Pt> = pts
            .iter()
            .map(|p| frame.map(p.0 * hw, p.1 * hd))
            .collect();
        poly(&mapped, true)
    };
    let side = match kind {
        OcclusalKind::LowerMolar => 0.62,
        OcclusalKind::UpperMolar => 0.6,
        _ => 0.58,
    };
    let mut zones = vec![
        ("M".to_string(), rect(side, -1.12, 1.12, 1.12)),
        ("D".to_string(), rect(-1.12, -1.12, -side, 1.12)),
    ];
    match kind {
        OcclusalKind::Anterior => {
            zones.push(("I".to_string(), rect(-side, -1.12, side, -0.6)));
            zones.push(("V".to_string(), rect(-side, -0.6, side, -0.12)));
            zones.push((inner.to_string(), rect(-side, -0.12, side, 1.12)));
        }
        OcclusalKind::Premolar => {
            zones.push(("V".to_string(), rect(-side, -1.12, side, -0.26)));
            zones.push(("O".to_string(), rect(-side, -0.26, side, 0.26)));
            zones.push((inner.to_string(), rect(-side, 0.26, side, 1.12)));
        }
        _ => {
            zones.push(("V".to_string(), rect(-side, -1.12, side, -0.36)));
            zones.push(("O".to_string(), rect(-side, -0.36, side, 0.36)));
            zones.push((inner.to_string(), rect(-side, 0.36, side, 1.12)));
        }
    }
    zones
}

pub struct Cusp {
    pub x: f32,
    pub y: f32,
    pub rx: f32,
    pub ry: f32,
}

pub struct OcclusalDetail {
    pub cusps: Vec<Cusp>,
    pub grooves: Vec<Vec<PathCmd>>,
    pub ridges: Vec<Vec<PathCmd>>,
    pub cingulum: Option<Vec<PathCmd>>,
}

/// Detalhes anatômicos decorativos da oclusal (cúspides, sulcos, ponte oblíqua, cíngulo).
pub fn occlusal_details(tooth: &ToothDef, rot_deg: f32) -> OcclusalDetail {
    let frame = occlusal_frame(tooth, rot_deg);
    let (hw, hd) = (frame.hw, frame.hd);
    let l = |x: f32, y: f32| frame.map(x * hw, y * hd);
    let kind = occlusal_kind(tooth);
    let mut cusps: Vec<Cusp> = Vec::new();
    let mut grooves: Vec<Vec<PathCmd>> = Vec::new();
    let mut ridges: Vec<Vec<PathCmd>> = Vec::new();
    let mut cingulum: Option<Vec<PathCmd>> = None;

    let line = |pts: &[(f32, f32)], closed: bool| -> Vec<PathCmd> {
        let mapped: Vec<Pt> = pts.iter().map(|p| l(p.0, p.1)).collect();
        smooth(&mapped, closed, 0.8)
    };
    let mut cusp = |x: f32, y: f32, r: f32| {
        let p = l(x, y);
        let edge = l(x + r, y);
        let edge_y = l(x, y + r * (hw / hd));
        cusps.push(Cusp {
            x: p.0,
            y: p.1,
            rx: (edge.0 - p.0).abs(),
            ry: (edge_y.1 - p.1).abs(),
        });
    };

    match kind {
        OcclusalKind::Anterior => {
            cingulum = Some(line(
                &[(-0.34, 0.5), (-0.16, 0.66), (0.02, 0.7), (0.2, 0.64), (0.34, 0.48)],
                false,
            ));
            ridges.push(line(
                &[(-0.36, -0.42), (-0.1, -0.34), (0.16, -0.34), (0.38, -0.42)],
                false,
            ));
        }
        OcclusalKind::Premolar => {
            cusp(0.0, -0.55, 0.17);
            cusp(0.0, 0.55, 0.17);
            grooves.push(line(&[(0.0, -0.92), (0.0, -0.3)], false));
            grooves.push(line(&[(0.0, 0.3), (0.0, 0.92)], false));
            grooves.push(line(&[(-0.34, 0.0), (-0.08, 0.0)], false));
            grooves.push(line(&[(0.08, 0.0), (0.34, 0.0)], false));
            ridges.push(line(
                &[(-0.36, -0.16), (-0.12, -0.08), (0.12, -0.08), (0.36, -0.16)],
                false,
            ));
            ridges.push(line(
                &[(-0.36, 0.16), (-0.12, 0.08), (0.12, 0.08), (0.36, 0.16)],
                false,
            ));
        }
        OcclusalKind::UpperMolar => {
            cusp(0.26, -0.56, 0.16);
            cusp(-0.26, -0.56, 0.16);
            cusp(0.22, 0.56, 0.15);
            cusp(-0.24, 0.56, 0.15);
            grooves.push(line(
                &[(-0.34, -0.06), (-0.12, 0.04), (0.12, 0.02), (0.34, -0.04)],
                false,
            ));
            grooves.push(line(&[(0.02, -0.92), (0.02, -0.2)], false));
            grooves.push(line(&[(0.0, 0.2), (0.02, 0.9)], false));
            grooves.push(line(&[(-0.38, 0.26), (-0.2, 0.12)], false));
            grooves.push(line(&[(0.2, 0.12), (0.36, 0.24)], false));
            if tooth.number == 6 {
                // Ponte de esmalte oblíqua (crista oblíqua) — 16/26 e primeiros molares decíduos.
                ridges.push(line(
                    &[(0.24, 0.5), (0.06, 0.18), (-0.08, -0.18), (-0.24, -0.5)],
                    false,
                ));
                ridges.push(line(
                    &[(0.16, 0.46), (0.0, 0.16), (-0.12, -0.16), (-0.28, -0.44)],
                    false,
                ));
            }
        }
        OcclusalKind::LowerMolar => {
            if tooth.number == 6 {
                // 36/46: 5 cúspides (3 vestibulares + 2 linguais), sulcos em Y.
                cusp(0.32, -0.55, 0.15);
                cusp(0.0, -0.62, 0.15);
                cusp(-0.32, -0.55, 0.15);
                cusp(0.25, 0.55, 0.16);
                cusp(-0.25, 0.55, 0.16);
                grooves.push(line(
                    &[(-0.34, 0.0), (-0.1, 0.06), (0.1, 0.06), (0.34, 0.0)],
                    false,
                ));
                grooves.push(line(&[(-0.16, 0.06), (-0.18, -0.5)], false));
                grooves.push(line(&[(0.16, 0.06), (0.18, -0.5)], false));
                grooves.push(line(&[(0.0, 0.06), (0.0, 0.9)], false));
            } else {
                // 37/47 e 38/48: 4 cúspides em cruz.
                cusp(0.26, -0.54, 0.16);
                cusp(-0.26, -0.54, 0.16);
                cusp(0.24, 0.54, 0.16);
                cusp(-0.24, 0.54, 0.16);
                grooves.push(line(&[(-0.38, 0.0), (0.0, 0.02), (0.38, 0.0)], false));
                grooves.push(line(&[(0.0, -0.9), (0.0, 0.0), (0.0, 0.9)], false));
            }
        }
    }
    OcclusalDetail {
        cusps,
        grooves,
        ridges,
        cingulum,
    }
}

/// Posição do hexágono/plataforma do implante na vista oclusal (coordenadas do viewBox).
pub fn occlusal_implant_cap(tooth: &ToothDef, rot_deg: f32) -> (f32, f32, f32) {
    let p = occlusal_frame(tooth, rot_deg).map(0.0, 0.0);
    (p.0, p.1, 8.0)
}

// ---------------------------------------------------------------------------
// Pincel: converte coordenadas do viewBox (64×100) para a página do PDF
// ---------------------------------------------------------------------------

struct Pen<'a> {
    doc: &'a mut PdfBuilder,
    ox: f32,
    oy: f32,
    scale: f32,
}

impl<'a> Pen<'a> {
    fn s(&self, v: f32) -> f32 {
        (v * self.scale).max(0.2)
    }
    fn mapped(&self, cmds: &[PathCmd]) -> Vec<PathCmd> {
        let (ox, oy, sc) = (self.ox, self.oy, self.scale);
        map_cmds(cmds, &|x, y| (ox + x * sc, oy + y * sc))
    }
    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        cmds: &[PathCmd],
        fill: Option<Rgb>,
        fill_op: f32,
        stroke: Option<Rgb>,
        lw: f32,
        dash: Option<(f32, f32)>,
        stroke_op: f32,
        clip: Option<&[PathCmd]>,
    ) {
        if fill.is_none() && stroke.is_none() {
            return;
        }
        let mapped = self.mapped(cmds);
        let clip_mapped = clip.map(|c| self.mapped(c));
        let style = PdfPathStyle {
            fill_opacity: fill_op,
            stroke_opacity: stroke_op,
            dash: dash.map(|(a, b)| (self.s(a), self.s(b))),
            clip: clip_mapped,
        };
        self.doc
            .draw_path_styled(&mapped, fill, stroke, self.s(lw), &style);
    }
    #[allow(clippy::too_many_arguments)]
    fn line(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Rgb,
        lw: f32,
        dash: Option<(f32, f32)>,
        opacity: f32,
        clip: Option<&[PathCmd]>,
    ) {
        // `paint` já aplica a transformação do viewBox para a página; aqui os pontos
        // ficam nas coordenadas do viewBox (mapear duas vezes deslocava/reduzia o traço).
        let cmds = [PathCmd::Move(x1, y1), PathCmd::Line(x2, y2)];
        self.paint(&cmds, None, 1.0, Some(color), lw, dash, opacity, clip);
    }
    #[allow(clippy::too_many_arguments)]
    fn rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill: Option<Rgb>,
        fill_op: f32,
        stroke: Option<Rgb>,
        lw: f32,
        dash: Option<(f32, f32)>,
        opacity: f32,
    ) {
        let cmds = poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], true);
        self.paint(&cmds, fill, fill_op, stroke, lw, dash, opacity, None);
    }
    #[allow(clippy::too_many_arguments)]
    fn circle(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<Rgb>,
        fill_op: f32,
        stroke: Option<Rgb>,
        lw: f32,
        dash: Option<(f32, f32)>,
        opacity: f32,
    ) {
        let cmds = circle_cmds(cx, cy, r);
        self.paint(&cmds, fill, fill_op, stroke, lw, dash, opacity, None);
    }
    /// Hachura diagonal (45°) recortada pelo caminho informado (coordenadas do viewBox).
    fn hatch(&mut self, clip: &[PathCmd], color: Rgb, spacing: f32, lw: f32) {
        let mut y = -70.0_f32;
        while y < 180.0 {
            let cmds = [PathCmd::Move(0.0, y), PathCmd::Line(120.0, y - 120.0)];
            self.paint(&cmds, None, 1.0, Some(color), lw, None, 0.9, Some(clip));
            y += spacing;
        }
    }
}

pub fn quad_cmds(p0: Pt, q: Pt, p2: Pt) -> Vec<PathCmd> {
    let c1 = (
        p0.0 + (q.0 - p0.0) * 2.0 / 3.0,
        p0.1 + (q.1 - p0.1) * 2.0 / 3.0,
    );
    let c2 = (
        p2.0 + (q.0 - p2.0) * 2.0 / 3.0,
        p2.1 + (q.1 - p2.1) * 2.0 / 3.0,
    );
    vec![
        PathCmd::Move(p0.0, p0.1),
        PathCmd::Curve(c1.0, c1.1, c2.0, c2.1, p2.0, p2.1),
    ]
}

// ---------------------------------------------------------------------------
// Pintura das faces coronárias (mesma lógica de `facePaint` do ToothSvg)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Paint {
    fill: Rgb,
    fill_opacity: f32,
    stroke: Rgb,
    stroke_width: f32,
    dash: Option<(f32, f32)>,
    hatch: Option<Rgb>,
}

fn restoration_palette(material: &str) -> (Rgb, Rgb, Option<Rgb>) {
    let m = material.to_lowercase();
    if m.contains("amalg") {
        (hex(0x94a3b8), hex(0x334155), Some(hex(0x475569)))
    } else if m.contains("civ") || m.contains("ionômero") || m.contains("ionomero") || m.contains("vidro")
    {
        (hex(0xe7e5e4), hex(0x78716c), None)
    } else if m.contains("inlay")
        || m.contains("onlay")
        || m.contains("cerâm")
        || m.contains("ceram")
        || m.contains("ouro")
        || m.contains("metal")
    {
        (hex(0xfbbf24), hex(0xb45309), Some(hex(0xd97706)))
    } else {
        (hex(0x60a5fa), hex(0x1d4ed8), None)
    }
}

fn face_paint(e: &OdontogramEntryDto) -> Paint {
    let cond = e.condition.as_str();
    let material = e.material.as_deref().unwrap_or("");
    let mut p = match cond {
        "RESTAURACAO" => {
            let (f, s, h) = restoration_palette(material);
            Paint {
                fill: f,
                fill_opacity: 0.9,
                stroke: s,
                stroke_width: 0.9,
                dash: None,
                hatch: h,
            }
        }
        "RESTAURACAO_PROVISORIA" => Paint {
            fill: hex(0x93c5fd),
            fill_opacity: 0.72,
            stroke: hex(0x2563eb),
            stroke_width: 0.9,
            dash: Some((3.0, 2.0)),
            hatch: None,
        },
        "RESTAURACAO_PLANEJADA" => Paint {
            fill: hex(0xdbeafe),
            fill_opacity: 0.7,
            stroke: C_PLANNED,
            stroke_width: 0.9,
            dash: Some((3.0, 2.0)),
            hatch: Some(C_PLANNED),
        },
        "RESTAURACAO_DEFICIENTE" => Paint {
            fill: hex(0xfdba74),
            fill_opacity: 0.88,
            stroke: hex(0xdc2626),
            stroke_width: 1.35,
            dash: Some((2.4, 1.8)),
            hatch: None,
        },
        "SELANTE" => Paint {
            fill: hex(0x22d3ee),
            fill_opacity: 0.36,
            stroke: hex(0x0891b2),
            stroke_width: 0.9,
            dash: Some((2.0, 1.6)),
            hatch: None,
        },
        "FACETA" => Paint {
            fill: hex(0xfde68a),
            fill_opacity: 0.58,
            stroke: hex(0xd97706),
            stroke_width: 0.9,
            dash: None,
            hatch: None,
        },
        "FRATURA" => Paint {
            fill: hex(0xbe123c),
            fill_opacity: 0.2,
            stroke: hex(0xbe123c),
            stroke_width: 0.9,
            dash: None,
            hatch: None,
        },
        "DESGASTE" => Paint {
            fill: C_CERVICAL,
            fill_opacity: 0.8,
            stroke: hex(0xe11d48),
            stroke_width: 0.9,
            dash: None,
            hatch: None,
        },
        "CARIE_CERVICAL" => Paint {
            fill: hex(0xdc2626),
            fill_opacity: 0.62,
            stroke: hex(0xb91c1c),
            stroke_width: 0.9,
            dash: None,
            hatch: None,
        },
        "CARIE" | "CARIE_RECIDIVANTE" => Paint {
            fill: hex(0xdc2626),
            fill_opacity: 0.6,
            stroke: hex(0xb91c1c),
            stroke_width: 0.9,
            dash: None,
            hatch: None,
        },
        "OUTRO" => Paint {
            fill: hex(0xa855f7),
            fill_opacity: 0.45,
            stroke: hex(0x7e22ce),
            stroke_width: 0.9,
            dash: None,
            hatch: None,
        },
        _ => {
            let c = condition_color(cond);
            Paint {
                fill: c,
                fill_opacity: 0.5,
                stroke: c,
                stroke_width: 0.9,
                dash: None,
                hatch: None,
            }
        }
    };
    if e.phase == "PLANNED" {
        p.fill = hex(0xdbeafe);
        p.fill_opacity = 0.5;
        p.hatch = Some(C_PLANNED);
        p.stroke = C_PLANNED;
        p.dash = Some((3.0, 2.0));
        p.stroke_width = 1.15;
    }
    if e.phase == "EXECUTED" {
        p.stroke = C_EXECUTED;
        p.stroke_width = p.stroke_width.max(1.3);
        p.dash = None;
    }
    p
}

/// (fill, stroke, tem colar metálico) — mesma tabela de `CROWN_MATERIALS`.
fn crown_palette(material: &str, condition: &str) -> (Rgb, Rgb, bool) {
    let m = material.to_lowercase();
    let kind = if condition == "COROA_PROVISORIA"
        || m.contains("prov")
        || m.contains("acríl")
        || m.contains("acril")
    {
        "PROV"
    } else if m.contains("zirc") {
        "ZIRC"
    } else if m.contains("e-max")
        || m.contains("emax")
        || m.contains("dissilicato")
        || m.contains("lítio")
        || m.contains("litio")
    {
        "EMAX"
    } else if m.contains("metal") {
        "METALO"
    } else {
        "CERAMICA"
    };
    match kind {
        "ZIRC" => (hex(0xf0f9ff), hex(0x0369a1), false),
        "EMAX" => (hex(0xfff7ed), hex(0xc2410c), false),
        "METALO" => (hex(0xfef9ef), hex(0x92400e), true),
        "PROV" => (hex(0xfde68a), hex(0xb45309), false),
        _ => (hex(0xfefce8), hex(0xa16207), false),
    }
}

fn is_cervical_band(e: &OdontogramEntryDto) -> bool {
    e.condition == "DESGASTE" || e.condition == "CARIE_CERVICAL" || e.target_part == "CERVICAL"
}

fn match_face(target: &str, face: &str) -> bool {
    if target == face {
        return true;
    }
    if (target == "O" || target == "I") && (face == "O" || face == "I") {
        return true;
    }
    if (target == "P" || target == "L") && (face == "P" || face == "L") {
        return true;
    }
    false
}

fn hits_root(e: &OdontogramEntryDto, root_id: &str) -> bool {
    e.target_part == "ROOT_ALL" || e.target_part == root_id
}

fn mobility_degree(e: &OdontogramEntryDto) -> usize {
    let txt = format!(
        "{} {}",
        e.notes.as_deref().unwrap_or(""),
        e.material.as_deref().unwrap_or("")
    )
    .to_uppercase();
    let tokens: Vec<&str> = txt
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.iter().any(|t| *t == "III" || *t == "3") {
        3
    } else if tokens.iter().any(|t| *t == "II" || *t == "2") {
        2
    } else {
        1
    }
}

const IMPLANT_STATES: [&str; 6] = [
    "PLANNED",
    "SUBMERGED",
    "HEALING_ABUTMENT",
    "PROVISIONAL_CROWN",
    "FINAL_CROWN",
    "PROTOCOL",
];

fn resolve_implant_state(e: &OdontogramEntryDto, has_crown: bool, has_provisional: bool) -> String {
    if let Some(s) = e.implant_state.as_deref() {
        if IMPLANT_STATES.contains(&s) {
            return s.to_string();
        }
    }
    if e.phase == "PLANNED" {
        return "PLANNED".to_string();
    }
    if has_crown {
        return if has_provisional {
            "PROVISIONAL_CROWN"
        } else {
            "FINAL_CROWN"
        }
        .to_string();
    }
    "SUBMERGED".to_string()
}

fn is_bridge_cond(cond: &str) -> bool {
    matches!(cond, "PONTE_PILAR" | "PONTICO" | "CONECTOR" | "PPR" | "PT")
}

fn circle_arrow_head(pen: &mut Pen, x2: f32, y2: f32, from_x: f32, from_y: f32, color: Rgb, lw: f32) {
    let ang = (y2 - from_y).atan2(x2 - from_x);
    let hx = |a: f32| x2 - 4.4 * (ang + a).cos();
    let hy = |a: f32| y2 - 4.4 * (ang + a).sin();
    let cmds = [
        PathCmd::Move(hx(0.5), hy(0.5)),
        PathCmd::Line(x2, y2),
        PathCmd::Line(hx(-0.5), hy(-0.5)),
    ];
    pen.paint(&cmds, None, 1.0, Some(color), lw, None, 1.0, None);
}

fn arrow(pen: &mut Pen, x1: f32, y1: f32, x2: f32, y2: f32) {
    pen.line(x1, y1, x2, y2, C_PERIO, 1.6, None, 1.0, None);
    circle_arrow_head(pen, x2, y2, x1, y1, C_PERIO, 1.6);
}

// ---------------------------------------------------------------------------
// Estado clínico do dente na vista (camadas 1–6)
// ---------------------------------------------------------------------------

struct ToothState<'a> {
    root_endo: Vec<&'a OdontogramEntryDto>,
    coronal: Vec<&'a OdontogramEntryDto>,
    crown_prosth: Vec<&'a OdontogramEntryDto>,
    ortho: Vec<&'a OdontogramEntryDto>,
    absent: bool,
    residual: bool,
    included: bool,
    exodontia: bool,
    has_implant: bool,
    implant_planned: bool,
    implant_has_crown: bool,
    implant_state: String,
    pontic: bool,
    bridge_pillar: bool,
    connector_only: bool,
    ppr: bool,
    pt: bool,
    crown_visible: bool,
    draw_prosth_crown: bool,
    draw_bracket: bool,
    draw_retention: bool,
    giro: bool,
    tilt_deg: f32,
    occlusal_rot: f32,
}

impl<'a> ToothState<'a> {
    fn new(tooth: &ToothDef, entries: &[&'a OdontogramEntryDto], view: &str) -> Self {
        let by_layer = |layer: &str| -> Vec<&'a OdontogramEntryDto> {
            entries
                .iter()
                .copied()
                .filter(|e| {
                    let l = if e.layer.is_empty() {
                        "PRESENCE"
                    } else {
                        e.layer.as_str()
                    };
                    l == layer
                })
                .collect()
        };
        let presence = by_layer("PRESENCE");
        let root_endo = by_layer("ROOT_ENDO");
        let implants = by_layer("IMPLANT");
        let coronal = by_layer("CORONAL_FACE");
        let prosth = by_layer("PROSTHESIS");
        let ortho = by_layer("ORTHO_PERIO");

        let absent = presence
            .iter()
            .any(|e| e.condition == "AUSENTE" || e.condition == "EXODONTIA");
        let residual = presence.iter().any(|e| e.condition == "RAIZ_RESIDUAL");
        let included = presence
            .iter()
            .any(|e| e.condition == "INCLUSO" || e.condition == "SEMI_INCLUSO");
        let exodontia = entries.iter().any(|e| e.condition == "EXODONTIA_INDICADA");

        let has_implant = !implants.is_empty();
        let crown_prosth: Vec<&'a OdontogramEntryDto> = prosth
            .iter()
            .copied()
            .filter(|e| !is_bridge_cond(&e.condition))
            .collect();
        let has_crown_prosth = !crown_prosth.is_empty();
        let has_provisional = crown_prosth
            .iter()
            .any(|e| e.condition == "COROA_PROVISORIA");
        // Entre várias entradas de implante do mesmo dente (ex.: submerso na fase inicial e coroa
        // final na executada), o desenho mostra sempre o estágio mais avançado — o mesmo critério
        // do ToothSvg no frontend, para grade, drawer e PDF exibirem o mesmo estado.
        let implant_pick = if has_implant {
            implants
                .iter()
                .copied()
                .max_by_key(|e| {
                    let st = resolve_implant_state(e, has_crown_prosth, has_provisional);
                    let rank = IMPLANT_STATES.iter().position(|s| *s == st).unwrap_or(0) as u8;
                    let executed = if e.phase == "PLANNED" { 0u8 } else { 1u8 };
                    rank * 2 + executed
                })
        } else {
            None
        };
        let implant_state = match implant_pick {
            Some(e) => resolve_implant_state(e, has_crown_prosth, has_provisional),
            None => String::new(),
        };
        let implant_planned = matches!(implant_pick, Some(e) if e.phase == "PLANNED" || implant_state == "PLANNED");
        let implant_has_crown = matches!(
            implant_state.as_str(),
            "PROVISIONAL_CROWN" | "FINAL_CROWN" | "PROTOCOL"
        );
        let pontic = prosth.iter().any(|e| e.condition == "PONTICO");
        let bridge_pillar = prosth.iter().any(|e| e.condition == "PONTE_PILAR");
        let connector_only = prosth.iter().any(|e| e.condition == "CONECTOR");
        let ppr = prosth.iter().any(|e| e.condition == "PPR");
        let pt = prosth.iter().any(|e| e.condition == "PT");

        let crown_visible = !absent && !residual && (!has_implant || implant_has_crown);
        let draw_prosth_crown = has_crown_prosth || implant_has_crown || pontic;
        let draw_bracket =
            ortho.iter().any(|e| e.condition == "ORTODONTIA") && crown_visible;
        let draw_retention = ortho.iter().any(|e| e.condition == "CONTENCAO") && crown_visible;
        let giro = ortho.iter().any(|e| e.condition == "GIROVERSIA");
        let incl_mesial = ortho.iter().any(|e| e.condition == "INCLINACAO_MESIAL");
        let incl_distal = ortho.iter().any(|e| e.condition == "INCLINACAO_DISTAL");
        let tilt_deg = if view == "OCLUSAL" {
            0.0
        } else if incl_mesial {
            14.0
        } else if incl_distal {
            -14.0
        } else if included {
            17.0
        } else {
            0.0
        };
        let occlusal_rot = if view == "OCLUSAL" && giro { 24.0 } else { 0.0 };
        let _ = tooth;
        ToothState {
            root_endo,
            coronal,
            crown_prosth,
            ortho,
            absent,
            residual,
            included,
            exodontia,
            has_implant,
            implant_planned,
            implant_has_crown,
            implant_state,
            pontic,
            bridge_pillar,
            connector_only,
            ppr,
            pt,
            crown_visible,
            draw_prosth_crown,
            draw_bracket,
            draw_retention,
            giro,
            tilt_deg,
            occlusal_rot,
        }
    }
}

// ---------------------------------------------------------------------------
// 1/2. Raízes naturais + endodontia
// ---------------------------------------------------------------------------

fn draw_natural_roots(pen: &mut Pen, tooth: &ToothDef, frame: &BuccalFrame, st: &ToothState) {
    let root_fill = if st.residual {
        C_RESIDUAL_FILL
    } else {
        C_ROOT_FILL
    };
    let root_stroke = if st.residual {
        C_RESIDUAL_STROKE
    } else {
        C_ROOT_STROKE
    };
    let dash = if st.included {
        Some((3.0, 2.0))
    } else {
        None
    };
    if let Some(trunk) = root_trunk_path(tooth, frame) {
        pen.paint(&trunk, Some(root_fill), 1.0, Some(root_stroke), 1.0, dash, 1.0, None);
    }
    for root in roots_in_draw_order(tooth) {
        let geo = root_geometry(root, tooth, frame);
        let root_id = root.id.as_str();
        let hits: Vec<&OdontogramEntryDto> = st
            .root_endo
            .iter()
            .copied()
            .filter(|e| hits_root(e, root_id))
            .collect();
        let endo_conds = [
            "RETRATAMENTO_ENDODONTICO",
            "ENDODONTIA",
            "NECROSE_PULPAR",
            "ENDODONTIA_INDICADA",
        ];
        let endo_cond = hits
            .iter()
            .find(|e| endo_conds.contains(&e.condition.as_str()))
            .copied();
        pen.paint(
            &geo.outline,
            Some(root_fill),
            1.0,
            Some(root_stroke),
            1.0,
            dash,
            1.0,
            None,
        );
        if let Some(ec) = endo_cond {
            if !st.residual {
                let c = condition_color(&ec.condition);
                pen.paint(
                    &geo.outline,
                    Some(c),
                    0.24,
                    Some(c),
                    0.7,
                    None,
                    0.6,
                    None,
                );
            }
        }
        if st.residual {
            let base = geo.center_at(0.0);
            let hw = root.w * 0.42;
            pen.line(
                base.0 - hw,
                base.1,
                base.0 + hw,
                base.1,
                C_RESIDUAL_CAP,
                2.6,
                None,
                0.85,
                None,
            );
        }
        for e in &hits {
            match e.condition.as_str() {
                "ENDODONTIA" => {
                    if e.phase == "PLANNED" {
                        pen.paint(
                            &geo.canal,
                            None,
                            1.0,
                            Some(C_PLANNED),
                            1.7,
                            Some((3.0, 2.2)),
                            1.0,
                            None,
                        );
                    } else {
                        pen.paint(&geo.canal, None, 1.0, Some(C_ENDO), 1.9, None, 1.0, None);
                    }
                }
                "ENDODONTIA_INDICADA" | "NECROSE_PULPAR" => {
                    pen.paint(
                        &geo.canal,
                        None,
                        1.0,
                        Some(C_ENDO_INDICATED),
                        1.7,
                        Some((2.6, 2.0)),
                        1.0,
                        None,
                    );
                }
                "RETRATAMENTO_ENDODONTICO" => {
                    pen.paint(&geo.canal, None, 1.0, Some(C_RETREATMENT), 1.5, None, 1.0, None);
                    let shifted = map_cmds(&geo.canal, &|x, y| (x + 1.5, y));
                    pen.paint(
                        &shifted,
                        None,
                        1.0,
                        Some(C_RETREATMENT),
                        1.2,
                        Some((1.5, 1.4)),
                        1.0,
                        None,
                    );
                }
                "PINO" => {
                    let p0 = frame.map(0.0, tooth.crown.h * 0.42);
                    let p1 = geo.center_at(0.58);
                    pen.line(p0.0, p0.1, p1.0, p1.1, C_METAL_DARK, 3.0, None, 1.0, None);
                    pen.line(
                        p0.0,
                        p0.1,
                        p1.0,
                        p1.1,
                        hex(0xe2e8f0),
                        1.3,
                        None,
                        1.0,
                        None,
                    );
                    pen.paint(&geo.canal, None, 1.0, Some(C_ENDO), 1.5, None, 1.0, None);
                    let c0 = frame.map(-4.5, tooth.crown.h - 9.0);
                    let c1 = frame.map(4.5, tooth.crown.h - 3.5);
                    let x = c0.0.min(c1.0);
                    let y = c0.1.min(c1.1);
                    pen.rect(
                        x,
                        y,
                        x + (c1.0 - c0.0).abs(),
                        y + (c1.1 - c0.1).abs(),
                        Some(C_METAL),
                        1.0,
                        Some(C_METAL_DARK),
                        0.8,
                        None,
                        1.0,
                    );
                }
                "LESAO_PERIAPICAL" | "FISTULA" | "ABSCESSO" => {
                    let apex = geo.apex;
                    pen.circle(
                        apex.0,
                        apex.1,
                        5.2,
                        Some(C_LESION_FILL),
                        0.62,
                        Some(C_LESION),
                        1.0,
                        Some((2.0, 1.5)),
                        1.0,
                    );
                    if e.condition == "FISTULA" {
                        let dir = if frame.flipped { -1.0 } else { 1.0 };
                        let cmds = quad_cmds(
                            apex,
                            (apex.0 + 6.0, apex.1 + dir * 6.0),
                            (apex.0 + 3.0, apex.1 + dir * 13.0),
                        );
                        pen.paint(
                            &cmds,
                            None,
                            1.0,
                            Some(C_LESION),
                            1.3,
                            Some((2.0, 1.4)),
                            1.0,
                            None,
                        );
                    }
                }
                "FRATURA_RADICULAR" => {
                    let c = geo.center_at(0.46);
                    let cmds = poly(
                        &[
                            (c.0 - 5.0, c.1 + 1.0),
                            (c.0 - 2.6, c.1 - 1.3),
                            (c.0 - 0.4, c.1 + 1.2),
                            (c.0 + 2.0, c.1 - 1.3),
                            (c.0 + 5.0, c.1 + 0.8),
                        ],
                        false,
                    );
                    pen.paint(&cmds, None, 1.0, Some(hex(0xbe123c)), 1.5, None, 1.0, None);
                }
                "APICECTOMIA" => {
                    let apex = geo.apex;
                    let el = ellipse_cmds(apex.0, apex.1, 4.2, 2.2);
                    pen.paint(&el, Some(hex(0xede9fe)), 1.0, Some(C_ENDO), 1.2, None, 1.0, None);
                    pen.line(
                        apex.0 - 4.6,
                        apex.1,
                        apex.0 + 4.6,
                        apex.1,
                        C_ENDO,
                        1.6,
                        None,
                        1.0,
                        None,
                    );
                }
                _ => {}
            }
        }
    }
}

fn draw_pulpotomia(pen: &mut Pen, tooth: &ToothDef, frame: &BuccalFrame, o_frame: &OcclusalFrame, st: &ToothState, is_occlusal: bool) {
    if st.absent || st.has_implant || st.root_endo.is_empty() {
        return;
    }
    let has_pulpo = st.root_endo.iter().any(|e| e.condition == "PULPOTOMIA");
    if !has_pulpo {
        return;
    }
    if is_occlusal {
        let p = o_frame.map(0.0, 0.0);
        pen.circle(p.0, p.1, 4.2, Some(C_ENDO), 0.72, Some(C_ENDO_DARK), 1.0, None, 1.0);
    } else {
        let c = frame.map(0.0, tooth.crown.h - 6.0);
        let el = ellipse_cmds(c.0, c.1, 4.6, 3.2);
        pen.paint(&el, Some(C_ENDO), 0.72, Some(C_ENDO_DARK), 1.0, None, 1.0, None);
    }
}

// ---------------------------------------------------------------------------
// 3. Implante (na oclusal sem coroa: apenas hexágono/tampa metálica — nunca parafuso de pé)
// ---------------------------------------------------------------------------

fn draw_implant(pen: &mut Pen, tooth: &ToothDef, frame: &BuccalFrame, st: &ToothState, is_occlusal: bool) {
    if !st.has_implant {
        return;
    }
    let planned = st.implant_planned;
    if is_occlusal {
        if st.implant_has_crown {
            return;
        }
        let (cx, cy, r) = occlusal_implant_cap(tooth, st.occlusal_rot);
        let hex_pts: Vec<Pt> = (0..6)
            .map(|i| {
                let a = PI / 3.0 * i as f32 + PI / 6.0;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        let hex_d = poly(&hex_pts, true);
        pen.paint(
            &hex_d,
            Some(if planned { C_IMPLANT_PLANNED_FILL } else { C_METAL }),
            if planned { 0.55 } else { 1.0 },
            Some(if planned { C_IMPLANT_PLANNED } else { C_METAL_STROKE }),
            1.6,
            if planned { Some((3.0, 2.0)) } else { None },
            1.0,
            None,
        );
        pen.circle(
            cx,
            cy,
            3.4,
            Some(if planned { hex(0xe0f2fe) } else { C_GHOST }),
            1.0,
            Some(if planned { C_IMPLANT_PLANNED } else { C_METAL_STROKE }),
            1.1,
            None,
            1.0,
        );
        pen.circle(cx, cy, 1.2, Some(C_METAL_DARK), 1.0, None, 0.0, None, 1.0);
        return;
    }
    let h = tooth.crown.h;
    let l = (tooth.crown.w * 1.12).clamp(24.0, 34.0);
    let y0 = h - 2.0;
    let m = |x: f32, y: f32| frame.map(x, y);
    let stroke = if planned { C_IMPLANT_PLANNED } else { C_IMPLANT_DARK };
    let body = poly(
        &[
            m(-4.7, y0),
            m(4.7, y0),
            m(3.5, y0 + l * 0.55),
            m(2.2, y0 + l * 0.9),
            m(0.0, y0 + l),
            m(-2.2, y0 + l * 0.9),
            m(-3.5, y0 + l * 0.55),
        ],
        true,
    );
    pen.paint(
        &body,
        Some(if planned { C_IMPLANT_PLANNED_FILL } else { C_METAL }),
        if planned { 0.4 } else { 1.0 },
        Some(stroke),
        1.3,
        if planned { Some((3.0, 2.0)) } else { None },
        1.0,
        None,
    );
    // Espiras/rosca
    for t in [0.14_f32, 0.27, 0.4, 0.53, 0.66, 0.79] {
        let hw = 4.5 - 2.1 * t;
        let yy = y0 + l * t;
        let a = m(-hw, yy);
        let b = m(hw, yy + 1.3);
        pen.line(
            a.0,
            a.1,
            b.0,
            b.1,
            stroke,
            0.95,
            None,
            if planned { 0.75 } else { 0.95 },
            None,
        );
    }
    // Plataforma
    let platform = poly(
        &[
            m(-6.2, y0 - 2.4),
            m(6.2, y0 - 2.4),
            m(6.2, y0 + 0.6),
            m(-6.2, y0 + 0.6),
        ],
        true,
    );
    pen.paint(
        &platform,
        Some(if planned { hex(0xe0f2fe) } else { C_METAL }),
        1.0,
        Some(stroke),
        1.1,
        if planned { Some((3.0, 2.0)) } else { None },
        1.0,
        None,
    );
    match st.implant_state.as_str() {
        "SUBMERGED" => {
            let cap = poly(
                &[
                    m(-3.3, y0 - 6.4),
                    m(3.3, y0 - 6.4),
                    m(3.3, y0 - 2.2),
                    m(-3.3, y0 - 2.2),
                ],
                true,
            );
            pen.paint(&cap, Some(C_GHOST), 1.0, Some(C_METAL_STROKE), 1.0, None, 1.0, None);
        }
        "HEALING_ABUTMENT" => {
            let ab = poly(
                &[
                    m(-3.1, y0 - 10.5),
                    m(3.1, y0 - 10.5),
                    m(3.1, y0 - 2.2),
                    m(-3.1, y0 - 2.2),
                ],
                true,
            );
            pen.paint(&ab, Some(C_METAL), 1.0, Some(C_METAL_STROKE), 1.05, None, 1.0, None);
            let a = m(-3.1, y0 - 6.5);
            let b = m(3.1, y0 - 6.5);
            pen.line(a.0, a.1, b.0, b.1, C_METAL_DARK, 0.8, None, 1.0, None);
        }
        _ => {}
    }
    if st.implant_has_crown {
        let ab = poly(
            &[
                m(-3.4, y0 - 13.0),
                m(3.4, y0 - 13.0),
                m(3.6, y0 - 2.2),
                m(-3.6, y0 - 2.2),
            ],
            true,
        );
        pen.paint(&ab, Some(C_METAL), 1.0, Some(C_METAL_STROKE), 1.05, None, 1.0, None);
    }
}

fn draw_residual_stump(pen: &mut Pen, st: &ToothState, is_occlusal: bool) {
    if !(st.residual && is_occlusal) {
        return;
    }
    pen.circle(
        AXIS_X,
        50.0,
        10.0,
        Some(C_RESIDUAL_FILL),
        1.0,
        Some(C_RESIDUAL_STROKE),
        1.4,
        None,
        1.0,
    );
    pen.circle(
        AXIS_X,
        50.0,
        4.2,
        Some(C_RESIDUAL_STROKE),
        0.6,
        Some(C_RESIDUAL_FILL),
        0.8,
        None,
        1.0,
    );
}

// ---------------------------------------------------------------------------
// 4. Faces coronárias (recortadas pela coroa; nada vaza para fora do esmalte)
// ---------------------------------------------------------------------------

fn draw_coronal(
    pen: &mut Pen,
    tooth: &ToothDef,
    frame: &BuccalFrame,
    o_frame: &OcclusalFrame,
    st: &ToothState,
    is_occlusal: bool,
    view: &str,
    crown_d: &[PathCmd],
) {
    if !st.crown_visible {
        return;
    }
    let w = tooth.crown.w;
    let h = tooth.crown.h;
    let half = w / 2.0;
    if is_occlusal {
        let zones = occlusal_zones(tooth, st.occlusal_rot);
        let whole_entries: Vec<&OdontogramEntryDto> = st
            .coronal
            .iter()
            .copied()
            .filter(|e| e.target_part == "WHOLE" && !is_cervical_band(e))
            .collect();
        let ring_entries: Vec<&OdontogramEntryDto> = st
            .coronal
            .iter()
            .copied()
            .filter(|e| is_cervical_band(e))
            .collect();
        for e in &whole_entries {
            let p = face_paint(e);
            pen.paint(
                crown_d,
                Some(p.fill),
                p.fill_opacity,
                None,
                0.0,
                None,
                1.0,
                Some(crown_d),
            );
            if let Some(hc) = p.hatch {
                pen.hatch(crown_d, hc, 4.4, 1.25);
            }
            if e.phase == "PLANNED" {
                pen.paint(
                    crown_d,
                    None,
                    1.0,
                    Some(C_PLANNED),
                    1.6,
                    Some((3.0, 2.0)),
                    1.0,
                    Some(crown_d),
                );
            }
        }
        for e in &ring_entries {
            let p = face_paint(e);
            pen.paint(
                crown_d,
                None,
                1.0,
                Some(p.fill),
                4.2,
                None,
                0.85,
                Some(crown_d),
            );
        }
        for (face, zd) in &zones {
            let hits: Vec<&OdontogramEntryDto> = st
                .coronal
                .iter()
                .copied()
                .filter(|e| !is_cervical_band(e) && match_face(&e.target_part, face))
                .collect();
            for e in hits {
                let p = face_paint(e);
                pen.paint(
                    zd,
                    Some(p.fill),
                    p.fill_opacity,
                    None,
                    0.0,
                    None,
                    1.0,
                    Some(crown_d),
                );
                if let Some(hc) = p.hatch {
                    pen.hatch(zd, hc, 4.4, 1.25);
                }
                pen.paint(
                    zd,
                    None,
                    1.0,
                    Some(p.stroke),
                    p.stroke_width,
                    p.dash,
                    1.0,
                    Some(crown_d),
                );
                if e.condition == "SELANTE" {
                    let c = o_frame.map(0.0, 0.0);
                    for dy in [-5.0_f32, 0.0, 5.0] {
                        pen.circle(
                            c.0,
                            c.1 + dy,
                            1.2,
                            Some(hex(0x0e7490)),
                            0.85,
                            None,
                            0.0,
                            None,
                            1.0,
                        );
                    }
                }
            }
        }
        // Detalhes anatômicos (cúspides, sulcos, ponte oblíqua, cíngulo)
        let det = occlusal_details(tooth, st.occlusal_rot);
        for c in &det.cusps {
            let el = ellipse_cmds(c.x, c.y, c.rx, c.ry);
            pen.paint(
                &el,
                Some(C_WHITE),
                0.28,
                Some(C_ENAMEL_STROKE),
                0.8,
                None,
                0.22,
                None,
            );
        }
        for d in &det.ridges {
            pen.paint(d, None, 1.0, Some(C_ENAMEL_STROKE), 2.6, None, 0.32, None);
        }
        for d in &det.grooves {
            pen.paint(d, None, 1.0, Some(C_ENAMEL_STROKE), 1.15, None, 0.55, None);
        }
        if let Some(cg) = &det.cingulum {
            pen.paint(cg, None, 1.0, Some(C_ENAMEL_STROKE), 1.3, None, 0.42, None);
        }
        // Trinca de fratura coronária (oclusal)
        for _e in st.coronal.iter().filter(|e| e.condition == "FRATURA") {
            let c = o_frame.map(0.0, 0.0);
            let cmds = poly(
                &[
                    (c.0 - 11.0, c.1 - 3.0),
                    (c.0 - 4.0, c.1 + 1.0),
                    (c.0 + 1.0, c.1 - 2.0),
                    (c.0 + 6.0, c.1 + 2.0),
                    (c.0 + 12.0, c.1 - 1.0),
                ],
                false,
            );
            pen.paint(&cmds, None, 1.0, Some(hex(0xbe123c)), 1.5, None, 1.0, None);
        }
        for _e in st.coronal.iter().filter(|e| e.condition == "FACETA") {
            let c = o_frame.map(0.0, -o_frame.hd * 0.5);
            let cmds = quad_cmds(
                (c.0 - 8.0, c.1 + 1.0),
                (c.0, c.1 - 3.0),
                (c.0 + 8.0, c.1 + 1.0),
            );
            pen.paint(&cmds, None, 1.0, Some(C_WHITE), 1.6, None, 0.85, None);
        }
        return;
    }

    // ---- Vista bucal (vestibular / palatina / lingual) ----------------------
    let main = main_buccal_face(tooth, view);
    let whole_or_main: Vec<&OdontogramEntryDto> = st
        .coronal
        .iter()
        .copied()
        .filter(|e| {
            if is_cervical_band(e) {
                return false;
            }
            if e.target_part == "WHOLE" {
                return true;
            }
            if main == "V" {
                e.target_part == "V"
            } else {
                e.target_part == "P" || e.target_part == "L"
            }
        })
        .collect();
    for e in whole_or_main {
        let p = face_paint(e);
        pen.paint(
            crown_d,
            Some(p.fill),
            p.fill_opacity,
            None,
            0.0,
            None,
            1.0,
            Some(crown_d),
        );
        if let Some(hc) = p.hatch {
            pen.hatch(crown_d, hc, 4.4, 1.25);
        }
        if e.phase == "PLANNED"
            || e.condition == "RESTAURACAO_PLANEJADA"
            || e.condition == "RESTAURACAO_PROVISORIA"
        {
            pen.paint(
                crown_d,
                None,
                1.0,
                Some(p.stroke),
                1.4,
                Some(p.dash.unwrap_or((3.0, 2.0))),
                1.0,
                Some(crown_d),
            );
        }
        if e.condition == "FACETA" {
            let a = frame.map(-half * 0.55, h * 0.28);
            let b = frame.map(0.0, h * 0.16);
            let c = frame.map(half * 0.4, h * 0.26);
            pen.paint(
                &quad_cmds(a, b, c),
                None,
                1.0,
                Some(C_WHITE),
                1.7,
                None,
                0.85,
                None,
            );
        }
        if e.condition == "FRATURA" {
            let pts = [
                frame.map(-w * 0.1, h * 0.1),
                frame.map(w * 0.06, h * 0.3),
                frame.map(-w * 0.03, h * 0.48),
                frame.map(w * 0.14, h * 0.72),
            ];
            pen.paint(
                &poly(&pts, false),
                None,
                1.0,
                Some(hex(0xbe123c)),
                1.5,
                None,
                1.0,
                None,
            );
        }
    }
    // Zonas: face principal (já pintada acima), M, D, O/I e CERVICAL (faixas de desgaste/cárie cervical)
    let mut face_list: Vec<(String, Vec<PathCmd>)> = vec![(main.to_string(), crown_d.to_vec())];
    face_list.extend(buccal_zones(tooth, view, st.tilt_deg));
    for (face, zd) in &face_list {
        let hits: Vec<&OdontogramEntryDto> = st
            .coronal
            .iter()
            .copied()
            .filter(|e| {
                if is_cervical_band(e) {
                    return face == "CERVICAL";
                }
                if face.as_str() == main {
                    return false;
                }
                match_face(&e.target_part, face)
            })
            .collect();
        for e in hits {
            let p = face_paint(e);
            pen.paint(
                zd,
                Some(p.fill),
                p.fill_opacity,
                None,
                0.0,
                None,
                1.0,
                Some(crown_d),
            );
            if let Some(hc) = p.hatch {
                pen.hatch(zd, hc, 4.4, 1.25);
            }
            pen.paint(
                zd,
                None,
                1.0,
                Some(p.stroke),
                p.stroke_width,
                p.dash,
                1.0,
                Some(crown_d),
            );
        }
    }
    // Detalhe palatino/lingual: cíngulo (anteriores) ou sulco palatino (posteriores)
    if view == "LINGUAL" {
        let (a, b, c, lw, op) = if tooth.group == "INCISOR" || tooth.group == "CANINE" {
            (
                frame.map(-half * 0.5, h * 0.72),
                frame.map(0.0, h * 0.84),
                frame.map(half * 0.5, h * 0.72),
                1.3,
                0.4,
            )
        } else {
            (
                frame.map(0.0, h * 0.22),
                frame.map(-half * 0.14, h * 0.5),
                frame.map(half * 0.1, h * 0.8),
                1.2,
                0.38,
            )
        };
        pen.paint(
            &quad_cmds(a, b, c),
            None,
            1.0,
            Some(C_ENAMEL_STROKE),
            lw,
            None,
            op,
            None,
        );
    }
}

// ---------------------------------------------------------------------------
// 5. Prótese / coroa unitária, pôntico, conectores, PPR/PT
// ---------------------------------------------------------------------------

fn draw_prosthesis(
    pen: &mut Pen,
    tooth: &ToothDef,
    frame: &BuccalFrame,
    o_frame: &OcclusalFrame,
    st: &ToothState,
    is_occlusal: bool,
    crown_d: &[PathCmd],
) {
    let h = tooth.crown.h;
    let half = tooth.crown.w / 2.0;
    if st.draw_prosth_crown && (st.crown_visible || st.pontic) {
        let base = st.crown_prosth.last().copied();
        let material = base.and_then(|e| e.material.as_deref()).unwrap_or("");
        let condition = base.map(|e| e.condition.as_str()).unwrap_or(
            if st.implant_state == "PROVISIONAL_CROWN" {
                "COROA_PROVISORIA"
            } else {
                "COROA"
            },
        );
        let (fill, stroke, collar) = crown_palette(material, condition);
        let provisional =
            condition == "COROA_PROVISORIA" || st.implant_state == "PROVISIONAL_CROWN";
        let planned = base.map(|e| e.phase == "PLANNED").unwrap_or(false);
        let opacity = if provisional { 0.5 } else { 0.52 };
        if planned {
            pen.paint(
                crown_d,
                Some(hex(0xdbeafe)),
                0.32,
                None,
                0.0,
                None,
                1.0,
                Some(crown_d),
            );
            pen.hatch(crown_d, C_PLANNED, 4.4, 1.25);
        } else {
            pen.paint(
                crown_d,
                Some(fill),
                opacity,
                None,
                0.0,
                None,
                1.0,
                Some(crown_d),
            );
        }
        if collar && !is_occlusal {
            let pts = [
                frame.map(-half, h * 0.84),
                frame.map(half, h * 0.84),
                frame.map(half, h + 2.0),
                frame.map(-half, h + 2.0),
            ];
            pen.paint(
                &poly(&pts, true),
                Some(C_GHOST),
                0.75,
                None,
                0.0,
                None,
                1.0,
                Some(crown_d),
            );
        }
        pen.paint(
            crown_d,
            None,
            1.0,
            Some(if planned {
                C_PLANNED
            } else if provisional {
                hex(0xb45309)
            } else {
                stroke
            }),
            2.1,
            if planned {
                Some((3.4, 2.2))
            } else if provisional {
                Some((4.0, 2.4))
            } else {
                None
            },
            1.0,
            Some(crown_d),
        );
        // Brilho da coroa (dá volume sem esconder canal/pino/implante)
        let highlight: Vec<PathCmd> = if is_occlusal {
            let c = o_frame.map(-o_frame.hw * 0.36, -o_frame.hd * 0.42);
            let c2 = o_frame.map(o_frame.hw * 0.1, -o_frame.hd * 0.56);
            quad_cmds(c, ((c.0 + c2.0) / 2.0, c.1 - 2.2), c2)
        } else {
            let a = frame.map(-half * 0.62, h * 0.3);
            let b = frame.map(-half * 0.36, h * 0.12);
            let c = frame.map(half * 0.05, h * 0.09);
            quad_cmds(a, b, c)
        };
        pen.paint(
            &highlight,
            None,
            1.0,
            Some(C_WHITE),
            1.5,
            None,
            0.8,
            Some(crown_d),
        );
        if is_occlusal && st.implant_has_crown {
            let (cx, cy, _) = occlusal_implant_cap(tooth, st.occlusal_rot);
            pen.circle(
                cx,
                cy,
                2.9,
                Some(C_BRACKET),
                0.85,
                Some(hex(0xe2e8f0)),
                0.9,
                None,
                1.0,
            );
            pen.circle(cx, cy, 1.1, Some(hex(0x1e293b)), 1.0, None, 0.0, None, 1.0);
        }
    }
    let (pf, ps, _) = {
        let first = st.crown_prosth.first().copied();
        let material = first.and_then(|e| e.material.as_deref()).unwrap_or("");
        crown_palette(material, "COROA")
    };
    if st.pontic {
        pen.paint(crown_d, Some(pf), 0.58, Some(ps), 2.0, None, 1.0, None);
        if !is_occlusal {
            let p0 = frame.map(-half * 0.72, h - 2.0);
            let q = frame.map(0.0, h + 3.6);
            let p2 = frame.map(half * 0.72, h - 2.0);
            pen.paint(
                &quad_cmds(p0, q, p2),
                None,
                1.0,
                Some(ps),
                1.8,
                None,
                1.0,
                None,
            );
        }
    }
    if (st.pontic || st.bridge_pillar || st.connector_only) && !is_occlusal {
        for side in [1.0_f32, -1.0] {
            let pts = [
                frame.map(side * half * 0.84, h * 0.36),
                frame.map(side * (half + 3.2), h * 0.36),
                frame.map(side * (half + 3.2), h * 0.62),
                frame.map(side * half * 0.84, h * 0.62),
            ];
            pen.paint(
                &poly(&pts, true),
                Some(pf),
                0.8,
                Some(ps),
                1.4,
                None,
                1.0,
                None,
            );
        }
    }
    if st.connector_only && is_occlusal {
        for side in [1.0_f32, -1.0] {
            let pts = [
                o_frame.map(side * o_frame.hw * 0.8, -3.0),
                o_frame.map(side * (o_frame.hw + 3.4), -3.0),
                o_frame.map(side * (o_frame.hw + 3.4), 3.0),
                o_frame.map(side * o_frame.hw * 0.8, 3.0),
            ];
            pen.paint(
                &poly(&pts, true),
                Some(pf),
                0.85,
                Some(ps),
                1.3,
                None,
                1.0,
                None,
            );
        }
    }
    if st.ppr {
        if is_occlusal {
            let a = o_frame.map(-o_frame.hw * 0.72, o_frame.hd * 0.52);
            let b = o_frame.map(0.0, o_frame.hd * 0.98);
            let c = o_frame.map(o_frame.hw * 0.72, o_frame.hd * 0.52);
            pen.paint(
                &quad_cmds(a, b, c),
                None,
                1.0,
                Some(C_METAL_DARK),
                2.0,
                None,
                1.0,
                None,
            );
        } else {
            let a = frame.map(-half - 1.5, h * 0.66);
            let b = frame.map(0.0, h * 0.82);
            let c = frame.map(half + 1.5, h * 0.66);
            pen.paint(
                &quad_cmds(a, b, c),
                None,
                1.0,
                Some(C_METAL_DARK),
                2.0,
                None,
                1.0,
                None,
            );
            pen.circle(a.0, a.1, 1.8, Some(C_BRACKET), 1.0, None, 0.0, None, 1.0);
        }
    }
    if st.pt {
        if is_occlusal {
            pen.paint(
                crown_d,
                None,
                1.0,
                Some(hex(0xf472b6)),
                4.4,
                None,
                0.6,
                None,
            );
        } else {
            let pts = [
                frame.map(-half - 2.0, h - 4.0),
                frame.map(half + 2.0, h - 4.0),
                frame.map(half + 1.0, h + 6.0),
                frame.map(0.0, h + 8.5),
                frame.map(-half - 1.0, h + 6.0),
            ];
            pen.paint(
                &poly(&pts, true),
                Some(hex(0xf9a8d4)),
                0.55,
                Some(hex(0xdb2777)),
                1.1,
                None,
                1.0,
                None,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Ortodontia / periodontal / posição
// ---------------------------------------------------------------------------

fn draw_ortho(
    pen: &mut Pen,
    tooth: &ToothDef,
    frame: &BuccalFrame,
    o_frame: &OcclusalFrame,
    st: &ToothState,
    is_occlusal: bool,
) {
    if st.ortho.is_empty() {
        return;
    }
    let h = tooth.crown.h;
    let has = |c: &str| st.ortho.iter().any(|e| e.condition == c);
    if st.draw_bracket {
        if is_occlusal {
            let c = o_frame.map(0.0, -o_frame.hd * 0.86);
            pen.rect(
                c.0 - 4.0,
                c.1 - 2.6,
                c.0 + 4.0,
                c.1 + 2.6,
                Some(C_WHITE),
                1.0,
                Some(C_BRACKET),
                1.3,
                None,
                1.0,
            );
            pen.line(c.0 - 2.2, c.1, c.0 + 2.2, c.1, C_BRACKET, 0.9, None, 1.0, None);
        } else {
            let c = frame.map(0.0, h * 0.46);
            pen.line(0.0, frame.wire_y, VB_W, frame.wire_y, C_WIRE, 1.5, None, 1.0, None);
            pen.rect(
                c.0 - 4.6,
                frame.wire_y - 3.2,
                c.0 + 4.6,
                frame.wire_y + 3.2,
                Some(C_WHITE),
                1.0,
                Some(C_BRACKET),
                1.4,
                None,
                1.0,
            );
            pen.line(
                c.0 - 2.6,
                frame.wire_y,
                c.0 + 2.6,
                frame.wire_y,
                C_BRACKET,
                1.0,
                None,
                1.0,
                None,
            );
        }
    }
    if st.draw_retention {
        if is_occlusal {
            let a = o_frame.map(-o_frame.hw * 0.5, o_frame.hd * 0.72);
            let b = o_frame.map(o_frame.hw * 0.5, o_frame.hd * 0.72);
            pen.line(a.0, a.1, b.0, b.1, C_WIRE, 1.3, None, 1.0, None);
        } else {
            let y = frame.retention_y;
            pen.line(0.0, y, VB_W, y, C_WIRE, 1.3, None, 1.0, None);
            for (x0, x1) in [(AXIS_X - 6.5, AXIS_X - 3.1), (AXIS_X + 3.1, AXIS_X + 6.5)] {
                pen.rect(
                    x0,
                    y - 1.6,
                    x1,
                    y + 1.6,
                    Some(hex(0xe2e8f0)),
                    1.0,
                    Some(C_WIRE),
                    0.7,
                    None,
                    1.0,
                );
            }
        }
    }
    // Giroversão (vista bucal): seta curva
    if st.giro && !is_occlusal {
        let cx = AXIS_X;
        let cy = frame.map(0.0, h * 0.5).1;
        let arc = quad_cmds((cx - 11.0, cy - 7.0), (cx, cy - 15.0), (cx + 11.0, cy - 7.0));
        pen.paint(&arc, None, 1.0, Some(C_PERIO), 1.5, None, 1.0, None);
        pen.line(
            cx + 11.0,
            cy - 7.0,
            cx + 7.4,
            cy - 7.6,
            C_PERIO,
            1.5,
            None,
            1.0,
            None,
        );
        pen.line(
            cx + 11.0,
            cy - 7.0,
            cx + 10.2,
            cy - 10.4,
            C_PERIO,
            1.5,
            None,
            1.0,
            None,
        );
    }
    // Extrusão / intrusão / diastema / apinhamento: setas verdes
    if !is_occlusal {
        let dir = frame.occlusal_dir;
        if has("EXTRUSAO") {
            arrow(pen, 8.0, 50.0 - 9.0 * dir, 8.0, 50.0 + 9.0 * dir);
        }
        if has("INTRUSAO") {
            arrow(pen, 8.0, 50.0 + 9.0 * dir, 8.0, 50.0 - 9.0 * dir);
        }
    }
    if has("DIASTEMA") {
        arrow(pen, 17.0, 50.0, 9.0, 50.0);
        arrow(pen, 47.0, 50.0, 55.0, 50.0);
    }
    if has("APINHAMENTO") {
        arrow(pen, 9.0, 50.0, 17.0, 50.0);
        arrow(pen, 55.0, 50.0, 47.0, 50.0);
    }
    // Mobilidade I–III: arcos ao lado da raiz
    for e in st.ortho.iter().filter(|e| e.condition == "MOBILIDADE") {
        let n = mobility_degree(e);
        let base_y = if is_occlusal {
            64.0
        } else if frame.flipped {
            24.0
        } else {
            74.0
        };
        for i in 0..n {
            let i = i as f32;
            let cmds = quad_cmds(
                (47.0 + i * 4.6, base_y - 6.0),
                (52.0 + i * 4.6, base_y),
                (47.0 + i * 4.6, base_y + 6.0),
            );
            pen.paint(&cmds, None, 1.0, Some(C_PERIO), 1.5, None, 1.0, None);
        }
    }
    if !is_occlusal {
        // Recessão gengival: linha/seta no terço cervical da raiz
        if has("RECESSAO_GENGIVAL") {
            let cej = frame.map(0.0, h).1;
            let y = if frame.flipped { cej - 7.0 } else { cej + 7.0 };
            let dir = if frame.flipped { -1.0 } else { 1.0 };
            pen.line(16.0, y, 48.0, y, C_PERIO, 1.8, None, 1.0, None);
            pen.line(
                AXIS_X,
                y - 4.0 * dir,
                AXIS_X,
                y + 3.0 * dir,
                C_PERIO,
                1.8,
                None,
                1.0,
                None,
            );
            let cmds = poly(
                &[
                    (AXIS_X - 2.4, y + 0.6 * dir),
                    (AXIS_X, y + 3.0 * dir),
                    (AXIS_X + 2.4, y + 0.6 * dir),
                ],
                false,
            );
            pen.paint(&cmds, None, 1.0, Some(C_PERIO), 1.8, None, 1.0, None);
        }
        // Lesão de furca: marca na região de furca
        if has("LESAO_FURCA") {
            let f = frame.map(0.0, h + 4.0);
            pen.circle(
                f.0,
                f.1,
                3.2,
                Some(hex(0xfed7aa)),
                1.0,
                Some(C_FURCA),
                1.3,
                None,
                1.0,
            );
        }
        // Sangramento periodontal: gotas na margem gengival
        if has("SANGRAMENTO_PERIODONTAL") {
            let y = frame.map(0.0, h).1;
            pen.circle(AXIS_X - 9.0, y, 1.7, Some(C_BLEEDING), 1.0, None, 0.0, None, 1.0);
            pen.circle(AXIS_X, y + 0.8, 1.9, Some(C_BLEEDING), 1.0, None, 0.0, None, 1.0);
            pen.circle(AXIS_X + 9.0, y, 1.7, Some(C_BLEEDING), 1.0, None, 0.0, None, 1.0);
        }
    }
}

// ---------------------------------------------------------------------------
// Desenho completo de um dente (camadas 1–6 na ordem exata)
// ---------------------------------------------------------------------------

/// Desenha um dente nas coordenadas `(ox, oy)` da página com fator `scale`
/// (o viewBox 64×100 ocupa `64*scale` × `100*scale` pontos).
/// `show_ghost` desenha o contorno tracejado de dentes ausentes (ligado no PDF para documentar a ausência).
pub fn draw_tooth(
    doc: &mut PdfBuilder,
    tooth: &ToothDef,
    entries: &[&OdontogramEntryDto],
    view: &str,
    ox: f32,
    oy: f32,
    scale: f32,
    show_ghost: bool,
) {
    let st = ToothState::new(tooth, entries, view);
    let is_occlusal = view == "OCLUSAL";
    let frame = buccal_frame(tooth, view, st.tilt_deg);
    let o_frame = occlusal_frame(tooth, st.occlusal_rot);
    let crown_d = if is_occlusal {
        occlusal_crown_path(tooth, st.occlusal_rot)
    } else {
        crown_path_buccal(tooth, view, st.tilt_deg)
    };
    let mut pen = Pen {
        doc,
        ox,
        oy,
        scale,
    };

    // ---- 1. Presença: contorno fantasma (ausente) --------------------------
    if st.absent && show_ghost {
        if !is_occlusal {
            for root in roots_in_draw_order(tooth) {
                let geo = root_geometry(root, tooth, &frame);
                pen.paint(
                    &geo.outline,
                    None,
                    1.0,
                    Some(C_GHOST),
                    1.3,
                    Some((3.2, 2.4)),
                    0.8,
                    None,
                );
            }
        }
        pen.paint(
            &crown_d,
            None,
            1.0,
            Some(C_GHOST),
            1.3,
            Some((3.2, 2.4)),
            0.8,
            None,
        );
    }

    // ---- 2. Raízes naturais + endodontia -----------------------------------
    let show_natural_roots = !st.absent && !st.has_implant && !is_occlusal;
    if show_natural_roots {
        draw_natural_roots(&mut pen, tooth, &frame, &st);
    }
    draw_pulpotomia(&mut pen, tooth, &frame, &o_frame, &st, is_occlusal);

    // ---- 3. Implante ---------------------------------------------------------
    draw_implant(&mut pen, tooth, &frame, &st, is_occlusal);
    draw_residual_stump(&mut pen, &st, is_occlusal);

    // ---- Coroa base (natural ou de implante) --------------------------------
    if st.crown_visible {
        pen.paint(
            &crown_d,
            Some(C_ENAMEL_FILL),
            1.0,
            Some(C_ENAMEL_STROKE),
            if st.included { 1.3 } else { 1.1 },
            if st.included { Some((3.0, 2.0)) } else { None },
            1.0,
            None,
        );
    }

    // ---- 4. Faces coronárias -------------------------------------------------
    draw_coronal(
        &mut pen,
        tooth,
        &frame,
        &o_frame,
        &st,
        is_occlusal,
        view,
        &crown_d,
    );

    // ---- 5. Prótese / coroa --------------------------------------------------
    draw_prosthesis(&mut pen, tooth, &frame, &o_frame, &st, is_occlusal, &crown_d);

    // ---- 6. Ortodontia / periodontal / posição -------------------------------
    draw_ortho(&mut pen, tooth, &frame, &o_frame, &st, is_occlusal);

    // ---- Exodontia indicada: X vermelho forte sobre coroa + raiz ------------
    if st.exodontia {
        if is_occlusal {
            pen.line(13.0, 31.0, 51.0, 69.0, C_ABSENT_X, 3.4, None, 0.92, None);
            pen.line(51.0, 31.0, 13.0, 69.0, C_ABSENT_X, 3.4, None, 0.92, None);
        } else {
            pen.line(9.0, 9.0, 55.0, 91.0, C_ABSENT_X, 3.4, None, 0.92, None);
            pen.line(55.0, 9.0, 9.0, 91.0, C_ABSENT_X, 3.4, None, 0.92, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tooth(code: &str) -> &'static ToothDef {
        anatomy().teeth.get(code).expect("dente do catálogo")
    }

    #[test]
    fn catalog_has_52_teeth_with_axial_roots() {
        assert_eq!(anatomy().teeth.len(), 52);
        for (code, t) in &anatomy().teeth {
            assert!(!t.roots.is_empty(), "{code}");
        }
        assert_eq!(tooth("16").roots.len(), 3);
        assert_eq!(tooth("27").roots.len(), 3);
        assert_eq!(tooth("14").roots.len(), 2);
        assert_eq!(tooth("15").roots.len(), 1);
        assert_eq!(tooth("36").roots.len(), 2);
        assert_eq!(tooth("13").roots.len(), 1);
    }

    #[test]
    fn view_orientation_follows_arch_and_side() {
        assert!(is_flipped_view(tooth("11"), "VESTIBULAR"));
        assert!(!is_flipped_view(tooth("41"), "VESTIBULAR"));
        assert!(!is_flipped_view(tooth("11"), "LINGUAL"));
        assert!(is_flipped_view(tooth("41"), "LINGUAL"));
        assert!(!is_flipped_view(tooth("27"), "OCLUSAL"));
        assert!(is_flipped_view(tooth("27"), "VESTIBULAR"));
        assert!(!is_flipped_view(tooth("37"), "VESTIBULAR"));
        // Vestibular superior: raízes para cima (y menor), coroa para baixo (y maior).
        let f = buccal_frame(tooth("11"), "VESTIBULAR", 0.0);
        let top = f.map(0.0, 0.0).1;
        let cej = f.map(0.0, tooth("11").crown.h).1;
        assert!(top > cej, "coroa deve ficar abaixo da raiz no arco superior");
        assert!((top - 94.0).abs() < 1e-3);
        // Vestibular inferior: coroa em cima, raízes embaixo.
        let f = buccal_frame(tooth("41"), "VESTIBULAR", 0.0);
        assert!((f.map(0.0, 0.0).1 - 6.0).abs() < 1e-3);
        assert!(f.map(0.0, tooth("41").crown.h).1 > 6.0);
        // Espelhamento: quadrante 1 (direito do paciente) tem mesial para +x; quadrante 2 para -x.
        let f1 = buccal_frame(tooth("11"), "VESTIBULAR", 0.0);
        let f2 = buccal_frame(tooth("21"), "VESTIBULAR", 0.0);
        assert!(f1.map(5.0, 0.0).0 > AXIS_X);
        assert!(f2.map(5.0, 0.0).0 < AXIS_X);
        // Palatina superior: coroa em cima / raízes para baixo; lingual inferior: invertida.
        let fp = buccal_frame(tooth("27"), "LINGUAL", 0.0);
        assert!(!fp.flipped);
        assert!(fp.map(0.0, tooth("27").crown.h).1 > 6.0);
        // Palatina/lingual é espelhada em x em relação à vestibular (observada de dentro da boca):
        // no 27 (lado esquerdo do paciente) a mesial fica à direita da tela; no 17, à esquerda.
        assert!(fp.map(5.0, 0.0).0 > AXIS_X);
        let fp17 = buccal_frame(tooth("17"), "LINGUAL", 0.0);
        assert!(fp17.map(5.0, 0.0).0 < AXIS_X);
        let fl = buccal_frame(tooth("37"), "LINGUAL", 0.0);
        assert!(fl.flipped);
        assert!((fl.map(0.0, 0.0).1 - 94.0).abs() < 1e-3);
    }

    #[test]
    fn roots_grow_from_the_cementoenamel_junction_on_the_axis() {
        for code in [
            "11", "13", "14", "16", "27", "36", "37", "46", "55", "74", "85",
        ] {
            let t = tooth(code);
            for view in ["VESTIBULAR", "LINGUAL"] {
                let f = buccal_frame(t, view, 0.0);
                for root in &t.roots {
                    let geo = root_geometry(root, t, &f);
                    // Base da raiz no colo anatômico (CEJ), sem deslocamento lateral.
                    let base = geo.center_at(0.0);
                    let expected_x = AXIS_X + f.mirror_x * root.x;
                    assert!((base.0 - expected_x).abs() < 1e-3, "{code} {view} base x");
                    let cej_y = f.map(0.0, root_base_y(t)).1;
                    assert!((base.1 - cej_y).abs() < 1e-3, "{code} {view} base y");
                    // Ápice dentro do viewBox e distante do colo.
                    let apex = geo.center_at(1.0);
                    assert!(apex.1 > 0.0 && apex.1 < VB_H, "{code} ápice y {}", apex.1);
                    let dist = ((apex.0 - base.0).powi(2) + (apex.1 - base.1).powi(2)).sqrt();
                    assert!(dist > 20.0, "{code} raiz curta {dist}");
                }
                // Tronco radicular existe apenas em multirradiculares.
                if t.roots.len() > 1 {
                    assert!(root_trunk_path(t, &f).is_some(), "{code}");
                } else {
                    assert!(root_trunk_path(t, &f).is_none(), "{code}");
                }
            }
        }
    }

    #[test]
    fn occlusal_has_five_zones_and_never_draws_roots_or_screw() {
        // 27: 5 zonas (M, D, V, O, P); mesial aponta para a linha média (lado esquerdo do paciente → -x).
        let zones = occlusal_zones(tooth("27"), 0.0);
        let faces: Vec<&str> = zones.iter().map(|z| z.0.as_str()).collect();
        assert_eq!(faces, vec!["M", "D", "V", "O", "P"]);
        let f = occlusal_frame(tooth("27"), 0.0);
        assert!(f.map(1.0, 0.0).0 < AXIS_X);
        assert!(f.map(0.0, 1.0).1 > 50.0, "face vestibular para fora (topo no superior)");
        // 17 (lado direito do paciente): mesial para +x.
        let f = occlusal_frame(tooth("17"), 0.0);
        assert!(f.map(1.0, 0.0).0 > AXIS_X);
        // 36/46: 5 zonas (M, D, V, O, L); 36 tem 5 cúspides, 37 tem 4 em cruz.
        let faces36: Vec<String> = occlusal_zones(tooth("36"), 0.0).into_iter().map(|z| z.0).collect();
        assert_eq!(faces36, vec!["M", "D", "V", "O", "L"]);
        assert_eq!(occlusal_details(tooth("36"), 0.0).cusps.len(), 5);
        assert_eq!(occlusal_details(tooth("46"), 0.0).cusps.len(), 5);
        assert_eq!(occlusal_details(tooth("37"), 0.0).cusps.len(), 4);
        assert_eq!(occlusal_details(tooth("27"), 0.0).cusps.len(), 4);
        assert!(!occlusal_details(tooth("27"), 0.0).grooves.is_empty());
        // Ponte de esmalte oblíqua presente em 16/26 (e ausente em 17/27).
        assert_eq!(occlusal_details(tooth("16"), 0.0).ridges.len(), 2);
        assert_eq!(occlusal_details(tooth("17"), 0.0).ridges.len(), 0);
        // Anteriores: contorno oclusal pequeno e sem raízes (tudo dentro de 8..92 em y e 4..60 em x).
        for code in ["11", "13", "21", "41", "31", "51", "81"] {
            let cmds = occlusal_crown_path(tooth(code), 0.0);
            for c in &cmds {
                if let PathCmd::Move(x, y) | PathCmd::Line(x, y) = c {
                    assert!(*y > 8.0 && *y < 92.0, "{code} y={y}");
                    assert!(*x > 4.0 && *x < 60.0, "{code} x={x}");
                }
            }
        }
        // Tampa/hexágono do implante na oclusal fica no centro do viewBox, sem parafuso lateral.
        let (cx, cy, r) = occlusal_implant_cap(tooth("13"), 0.0);
        assert!((cx - AXIS_X).abs() < 1e-3);
        assert!((cy - 50.0).abs() < 1e-3);
        assert!(r < 10.0);
    }
}

