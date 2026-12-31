//! Motor de PDF offline (Fase 5): escrita de PDF 1.4 em Rust puro, sem dependências externas
//! de sistema e sem rede. Usa as fontes padrão Helvetica/Helvetica-Bold com codificação
//! WinAnsi (acentos do português), fluxo com quebra automática de páginas, caixas de destaque
//! (alertas), imagens PNG (assinaturas) comprimidas com FlateDecode e rodapé com paginação.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use odontoclinic_shared::document_art::ArtTheme;
use odontoclinic_shared::error::{AppError, AppResult};
use std::fmt::Write as _;
use std::io::Write as _;

pub const A4_WIDTH: f32 = 595.28;
pub const A4_HEIGHT: f32 = 841.89;
pub const A5_WIDTH: f32 = 419.53;
pub const A5_HEIGHT: f32 = 595.28;
/// A4 paisagem com duas vias A5 lado a lado.
pub const TWO_UP_WIDTH: f32 = 841.89;
pub const TWO_UP_HEIGHT: f32 = A5_HEIGHT;
const MARGIN_X: f32 = 50.0;
const CONTENT_WIDTH: f32 = A4_WIDTH - 2.0 * MARGIN_X;
const CONTENT_BOTTOM: f32 = A4_HEIGHT - 74.0;
/// 1px CSS = 0,75pt.
pub const PX_TO_PT: f32 = 0.75;

/// Cor RGB de 0 a 255.
pub type Rgb = [u8; 3];

// ---------------------------------------------------------------------------
// Codificação WinAnsi / métricas de fonte
// ---------------------------------------------------------------------------

fn cp1252_special(ch: char) -> Option<u8> {
    Some(match ch {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8A,
        '‹' => 0x8B,
        'Œ' => 0x8C,
        'Ž' => 0x8E,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9A,
        '›' => 0x9B,
        'œ' => 0x9C,
        'ž' => 0x9E,
        'Ÿ' => 0x9F,
        _ => return None,
    })
}

fn is_win_ansi_char(ch: char) -> bool {
    let code = ch as u32;
    (0x20..=0x7E).contains(&code) || (0xA0..=0xFF).contains(&code) || cp1252_special(ch).is_some()
}

/// Normaliza texto para o conjunto WinAnsi (CP1252) das fontes Helvetica:
/// símbolos comuns viram equivalentes tipográficos, ligaduras são expandidas,
/// diacríticos combinantes são removidos e letras latinas estendidas perdem o
/// acento em vez de virarem `?`.
pub fn sanitize_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '\r' => {}
            '\n' | '\t' => out.push(ch),
            c if c.is_control() => out.push(' '),
            '\u{00A0}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' => out.push(' '),
            '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FEFF}' => {}
            '\u{0300}'..='\u{036F}' => {}
            '≥' => out.push_str(">="),
            '≤' => out.push_str("<="),
            '≠' => out.push_str("!="),
            '≈' => out.push_str("~="),
            '→' => out.push_str("->"),
            '←' => out.push_str("<-"),
            '↔' => out.push_str("<->"),
            '⇒' => out.push_str("=>"),
            '∞' => out.push_str("infinito"),
            '✓' | '✔' => out.push_str("[ok]"),
            '✗' | '✘' => out.push_str("[x]"),
            '●' | '■' | '▪' | '▫' => out.push('•'),
            '○' | '□' | '◦' => out.push('o'),
            '★' | '☆' => out.push('*'),
            '−' => out.push('-'),
            'ß' => out.push_str("ss"),
            'æ' | 'Æ' => out.push(if ch.is_uppercase() { 'A' } else { 'a' }),
            'œ' | 'Œ' => out.push(if ch.is_uppercase() { 'O' } else { 'o' }),
            'ø' | 'Ø' => out.push(if ch.is_uppercase() { 'O' } else { 'o' }),
            'ð' | 'Ð' => out.push(if ch.is_uppercase() { 'D' } else { 'd' }),
            'þ' | 'Þ' => out.push(if ch.is_uppercase() { 'P' } else { 'p' }),
            'ﬁ' => out.push_str("fi"),
            'ﬂ' => out.push_str("fl"),
            'ﬀ' => out.push_str("ff"),
            'ﬃ' => out.push_str("ffi"),
            'ﬄ' => out.push_str("ffl"),
            c if is_win_ansi_char(c) => out.push(c),
            c => {
                let folded = fold_base(c);
                if is_win_ansi_char(folded) || folded.is_ascii() {
                    out.push(folded);
                } else {
                    out.push('?');
                }
            }
        }
    }
    out
}

/// Converte um caractere para o byte correspondente em WinAnsiEncoding (CP1252).
/// Letras latinas estendidas perdem o acento; caracteres fora do conjunto viram `?`.
pub fn win_ansi_byte(ch: char) -> u8 {
    let code = ch as u32;
    if (0x20..=0x7E).contains(&code) || (0xA0..=0xFF).contains(&code) {
        return code as u8;
    }
    if let Some(b) = cp1252_special(ch) {
        return b;
    }
    match ch {
        '\u{2011}' | '\u{2212}' | '\u{00AD}' => b'-',
        '\u{200B}' | '\u{FEFF}' => b' ',
        _ => {
            let folded = fold_base(ch);
            if folded.is_ascii() && (0x20..=0x7E).contains(&(folded as u32)) {
                folded as u8
            } else {
                b'?'
            }
        }
    }
}

pub fn win_ansi_bytes(text: &str) -> Vec<u8> {
    sanitize_text(text).chars().map(win_ansi_byte).collect()
}

fn fold_base(ch: char) -> char {
    match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' | 'Ǎ' => {
            if ch.is_uppercase() {
                'A'
            } else {
                'a'
            }
        }
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'É' | 'È' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => {
            if ch.is_uppercase() {
                'E'
            } else {
                'e'
            }
        }
        'í' | 'ì' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' | 'Í' | 'Ì' | 'Î' | 'Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' | 'Ǐ' => {
            if ch.is_uppercase() {
                'I'
            } else {
                'i'
            }
        }
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' | 'Ō' | 'Ŏ' | 'Ő' | 'Ơ' => {
            if ch.is_uppercase() {
                'O'
            } else {
                'o'
            }
        }
        'ú' | 'ù' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ǔ' | 'Ú' | 'Ù' | 'Û' | 'Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' | 'Ư' | 'Ǔ' => {
            if ch.is_uppercase() {
                'U'
            } else {
                'u'
            }
        }
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => 'C',
        'ñ' | 'ń' | 'ņ' | 'ň' | 'ŋ' => 'n',
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' | 'Ŋ' => 'N',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'Ý' | 'Ÿ' | 'Ŷ' => 'Y',
        'ď' | 'đ' => 'd',
        'Ď' | 'Đ' => 'D',
        'ğ' | 'ĝ' | 'ģ' => 'g',
        'Ğ' | 'Ĝ' | 'Ģ' => 'G',
        'ĥ' | 'ħ' => 'h',
        'Ĥ' | 'Ħ' => 'H',
        'ĵ' => 'j',
        'Ĵ' => 'J',
        'ķ' => 'k',
        'Ķ' => 'K',
        'ĺ' | 'ļ' | 'ľ' | 'ł' => 'l',
        'Ĺ' | 'Ļ' | 'Ľ' | 'Ł' => 'L',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'Ŕ' | 'Ŗ' | 'Ř' => 'R',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => 's',
        'Ś' | 'Ŝ' | 'Ş' | 'Š' | 'Ș' => 'S',
        'ţ' | 'ť' | 'ŧ' | 'ț' => 't',
        'Ţ' | 'Ť' | 'Ŧ' | 'Ț' => 'T',
        'ŵ' => 'w',
        'Ŵ' => 'W',
        'ź' | 'ż' | 'ž' => 'z',
        'Ź' | 'Ż' | 'Ž' => 'Z',
        _ => ch,
    }
}

const HELVETICA_WIDTHS: [f32; 95] = [
    278.0, 278.0, 355.0, 556.0, 556.0, 889.0, 667.0, 191.0, 333.0, 333.0, 389.0, 584.0, 278.0, 333.0, 278.0, 278.0,
    556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 278.0, 278.0, 584.0, 584.0, 584.0, 556.0,
    1015.0, 667.0, 667.0, 722.0, 722.0, 667.0, 611.0, 778.0, 722.0, 278.0, 500.0, 667.0, 556.0, 833.0, 722.0, 778.0,
    667.0, 778.0, 722.0, 667.0, 611.0, 722.0, 667.0, 944.0, 667.0, 667.0, 611.0, 278.0, 278.0, 278.0, 469.0, 556.0,
    333.0, 556.0, 556.0, 500.0, 556.0, 556.0, 278.0, 556.0, 556.0, 222.0, 222.0, 500.0, 222.0, 833.0, 556.0, 556.0,
    556.0, 556.0, 333.0, 500.0, 278.0, 556.0, 500.0, 722.0, 500.0, 500.0, 500.0, 334.0, 260.0, 334.0, 584.0,
];

const HELVETICA_BOLD_WIDTHS: [f32; 95] = [
    278.0, 333.0, 474.0, 556.0, 556.0, 889.0, 722.0, 238.0, 333.0, 333.0, 389.0, 584.0, 278.0, 333.0, 278.0, 278.0,
    556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 556.0, 333.0, 333.0, 584.0, 584.0, 584.0, 611.0,
    975.0, 722.0, 722.0, 722.0, 722.0, 667.0, 611.0, 778.0, 722.0, 278.0, 556.0, 722.0, 611.0, 833.0, 722.0, 778.0,
    667.0, 778.0, 722.0, 667.0, 611.0, 722.0, 667.0, 944.0, 667.0, 667.0, 611.0, 333.0, 278.0, 333.0, 584.0, 556.0,
    333.0, 556.0, 611.0, 556.0, 611.0, 556.0, 333.0, 611.0, 611.0, 278.0, 278.0, 556.0, 278.0, 889.0, 611.0, 611.0,
    611.0, 611.0, 389.0, 556.0, 333.0, 611.0, 556.0, 778.0, 556.0, 556.0, 500.0, 389.0, 280.0, 389.0, 584.0,
];

/// Largura (em milésimos de em) de um caractere em Helvetica/Helvetica-Bold.
fn char_width_units(ch: char, bold: bool) -> f32 {
    let table = if bold { &HELVETICA_BOLD_WIDTHS } else { &HELVETICA_WIDTHS };
    let mapped = fold_base(ch);
    let code = mapped as u32;
    if (0x20..=0x7E).contains(&code) {
        return table[(code - 0x20) as usize];
    }
    match ch {
        '—' => 1000.0,
        '…' => 1000.0,
        '–' => 556.0,
        '“' | '”' => 333.0,
        '‘' | '’' => 222.0,
        '•' => 350.0,
        '€' => 556.0,
        _ => 556.0,
    }
}

/// Largura do texto (em pontos) para o tamanho e peso informados.
pub fn measure_text(text: &str, size: f32, bold: bool) -> f32 {
    let units: f32 = sanitize_text(text)
        .chars()
        .map(|c| char_width_units(c, bold))
        .sum();
    units * size / 1000.0
}

/// Quebra o texto em linhas que cabem em `max_width` (pontos), respeitando parágrafos
/// separados por `\n`, espaços múltiplos, indentação inicial e quebrando palavras
/// longas demais por caractere.
pub fn wrap_text(text: &str, size: f32, bold: bool, max_width: f32) -> Vec<String> {
    let max_width = max_width.max(1.0);
    let sanitized = sanitize_text(text);
    let mut out: Vec<String> = Vec::new();
    for raw_line in sanitized.split('\n') {
        let line = raw_line.replace('\t', "    ");
        if line.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        // Tokens = espaços/quebra + próxima palavra; preserva espaços internos e
        // a indentação inicial ("   1) ...").
        let mut tokens: Vec<String> = Vec::new();
        let mut current_token = String::new();
        let mut pending_space = String::new();
        let mut has_word = false;
        for ch in line.chars() {
            if ch == ' ' {
                if has_word {
                    tokens.push(std::mem::take(&mut current_token));
                    has_word = false;
                }
                pending_space.push(' ');
            } else {
                if !has_word && !pending_space.is_empty() {
                    current_token.push_str(&std::mem::take(&mut pending_space));
                }
                current_token.push(ch);
                has_word = true;
            }
        }
        if has_word {
            tokens.push(current_token);
        }
        if tokens.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut current = String::new();
        for token in &tokens {
            if current.is_empty() {
                if measure_text(token, size, bold) <= max_width {
                    current = token.clone();
                } else {
                    let stripped = token.trim_start();
                    let mut chunk = String::new();
                    for ch in stripped.chars() {
                        let mut probe = chunk.clone();
                        probe.push(ch);
                        if measure_text(&probe, size, bold) > max_width && !chunk.is_empty() {
                            out.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    current = chunk;
                }
                continue;
            }
            let candidate = format!("{current}{token}");
            if measure_text(&candidate, size, bold) <= max_width {
                current = candidate;
                continue;
            }
            out.push(current.trim_end().to_string());
            let stripped = token.trim_start();
            if measure_text(stripped, size, bold) > max_width {
                let mut chunk = String::new();
                for ch in stripped.chars() {
                    let mut probe = chunk.clone();
                    probe.push(ch);
                    if measure_text(&probe, size, bold) > max_width && !chunk.is_empty() {
                        out.push(std::mem::take(&mut chunk));
                    }
                    chunk.push(ch);
                }
                current = chunk;
            } else {
                current = stripped.to_string();
            }
        }
        if !current.trim().is_empty() {
            out.push(current.trim_end().to_string());
        } else if out.is_empty() {
            out.push(String::new());
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

// ---------------------------------------------------------------------------
// Imagens PNG (assinaturas)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfImage {
    pub width: u32,
    pub height: u32,
    /// Pixels RGB (3 bytes por pixel).
    pub rgb: Vec<u8>,
    /// Canal alfa opcional (1 byte por pixel). Quando presente, o PDF usa `/SMask`.
    pub alpha: Option<Vec<u8>>,
}

const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// Decodifica um PNG (assinatura/logo) em RGB com canal alfa preservado quando presente.
pub fn decode_png(bytes: &[u8]) -> AppResult<PdfImage> {
    if bytes.len() < PNG_MAGIC.len() || bytes[..PNG_MAGIC.len()] != PNG_MAGIC {
        return Err(AppError::validation("A imagem de assinatura não é um PNG válido"));
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|_| AppError::validation("Não foi possível ler a imagem de assinatura"))?;
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| AppError::validation("Imagem de assinatura inválida"))?;
    if buffer_size > 32 * 1024 * 1024 {
        return Err(AppError::validation("Imagem de assinatura muito grande"));
    }
    let mut buf = vec![0u8; buffer_size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|_| AppError::validation("Não foi possível decodificar a imagem de assinatura"))?;
    let (width, height) = (info.width, info.height);
    if width == 0 || height == 0 || width > 4000 || height > 4000 {
        return Err(AppError::validation("Dimensões de assinatura inválidas"));
    }
    let data = &buf[..info.buffer_size()];
    let pixels = (width as usize) * (height as usize);
    let mut rgb = Vec::with_capacity(pixels * 3);
    let mut alpha: Option<Vec<u8>> = None;
    match info.color_type {
        png::ColorType::Rgb => {
            if data.len() < pixels * 3 {
                return Err(AppError::validation("Imagem de assinatura truncada"));
            }
            rgb.extend_from_slice(&data[..pixels * 3]);
        }
        png::ColorType::Rgba => {
            if data.len() < pixels * 4 {
                return Err(AppError::validation("Imagem de assinatura truncada"));
            }
            let mut a_buf = Vec::with_capacity(pixels);
            for px in data.chunks_exact(4).take(pixels) {
                rgb.extend_from_slice(&px[..3]);
                a_buf.push(px[3]);
            }
            if a_buf.iter().any(|&a| a != 255) {
                alpha = Some(a_buf);
            }
        }
        png::ColorType::Grayscale => {
            if data.len() < pixels {
                return Err(AppError::validation("Imagem de assinatura truncada"));
            }
            for &g in data.iter().take(pixels) {
                rgb.extend_from_slice(&[g, g, g]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            if data.len() < pixels * 2 {
                return Err(AppError::validation("Imagem de assinatura truncada"));
            }
            let mut a_buf = Vec::with_capacity(pixels);
            for px in data.chunks_exact(2).take(pixels) {
                rgb.extend_from_slice(&[px[0], px[0], px[0]]);
                a_buf.push(px[1]);
            }
            if a_buf.iter().any(|&a| a != 255) {
                alpha = Some(a_buf);
            }
        }
        other => {
            return Err(AppError::validation(format!(
                "Formato de cor da assinatura não suportado ({other:?})"
            )))
        }
    }
    Ok(PdfImage { width, height, rgb, alpha })
}

/// Decodifica um PNG em data URL (`data:image/png;base64,...`).
pub fn decode_png_data_url(data_url: &str) -> AppResult<PdfImage> {
    let payload = data_url
        .trim()
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| AppError::validation("Assinatura deve ser uma imagem PNG em data URL"))?;
    let bytes = B64
        .decode(payload)
        .map_err(|_| AppError::validation("Assinatura com codificação inválida"))?;
    decode_png(&bytes)
}

// ---------------------------------------------------------------------------
// Conteúdo / operações de desenho
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Font {
    Helvetica,
    HelveticaBold,
    HelveticaOblique,
    Times,
    TimesBold,
    TimesOblique,
}

const ALL_FONTS: [Font; 6] = [
    Font::Helvetica,
    Font::HelveticaBold,
    Font::HelveticaOblique,
    Font::Times,
    Font::TimesBold,
    Font::TimesOblique,
];

impl Font {
    fn resource(self) -> &'static str {
        match self {
            Font::Helvetica => "F1",
            Font::HelveticaBold => "F2",
            Font::HelveticaOblique => "F3",
            Font::Times => "F4",
            Font::TimesBold => "F5",
            Font::TimesOblique => "F6",
        }
    }

    fn base_font(self) -> &'static str {
        match self {
            Font::Helvetica => "Helvetica",
            Font::HelveticaBold => "Helvetica-Bold",
            Font::HelveticaOblique => "Helvetica-Oblique",
            Font::Times => "Times-Roman",
            Font::TimesBold => "Times-Bold",
            Font::TimesOblique => "Times-Italic",
        }
    }
}

#[derive(Debug, Clone)]
enum Op {
    Text {
        x: f32,
        y_top: f32,
        size: f32,
        font: Font,
        color: Rgb,
        text: String,
    },
    Rect {
        x: f32,
        y_top: f32,
        w: f32,
        h: f32,
        fill: Option<Rgb>,
        stroke: Option<Rgb>,
        line_width: f32,
    },
    Line {
        x1: f32,
        y1_top: f32,
        x2: f32,
        y2_top: f32,
        color: Rgb,
        width: f32,
    },
    Image {
        x: f32,
        y_top: f32,
        w: f32,
        h: f32,
        image: usize,
        opacity: f32,
    },
    /// Grupo de operações traduzido horizontalmente (usado no modo A4 2 vias lado a lado).
    Group {
        dx: f32,
        ops: Vec<Op>,
    },
    Path {
        commands: Vec<PathCmd>,
        fill: Option<Rgb>,
        fill_opacity: f32,
        stroke: Option<Rgb>,
        stroke_opacity: f32,
        line_width: f32,
        dash: Option<(f32, f32)>,
        clip: Option<Vec<PathCmd>>,
    },
}

/// Estilo estendido de caminho vetorial (opacidades, tracejado e recorte por clip path).
#[derive(Debug, Clone)]
pub struct PdfPathStyle {
    pub fill_opacity: f32,
    pub stroke_opacity: f32,
    pub dash: Option<(f32, f32)>,
    pub clip: Option<Vec<PathCmd>>,
}

impl Default for PdfPathStyle {
    fn default() -> Self {
        Self {
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            dash: None,
            clip: None,
        }
    }
}

/// Comando vetorial (coordenadas em pixels PDF, origem no canto superior esquerdo).
#[derive(Debug, Clone, Copy)]
pub enum PathCmd {
    Move(f32, f32),
    Line(f32, f32),
    Curve(f32, f32, f32, f32, f32, f32),
    Close,
}

struct Page {
    ops: Vec<Op>,
}

/// Cabeçalho impresso em todas as páginas do PDF.
#[derive(Debug, Clone)]
pub struct PdfHeader {
    pub clinic_name: String,
    pub subtitle: String,
    pub accent: Rgb,
    pub title: String,
}

/// Rodapé impresso em todas as páginas.
#[derive(Debug, Clone)]
pub struct PdfFooter {
    pub note: String,
    pub review_notice: String,
    /// Rubrica repetida em todas as páginas (ex.: nome do paciente ou do responsável).
    /// Pode ser definida depois via `PdfBuilder::set_rubrica`.
    pub rubrica: String,
}

/// Dados do profissional que assina o documento.
#[derive(Debug, Clone)]
pub struct PdfSigner {
    pub name: String,
    pub cro: String,
    /// `SCREEN`, `PAPER` ou `NONE`.
    pub mode: String,
    pub signed_at: String,
    pub signature: Option<PdfImage>,
}

/// Configuração visual resolvida de arte/papelaria aplicada a um PDF.
#[derive(Debug, Clone)]
pub struct PdfArtConfig {
    pub art: ArtTheme,
    /// `A4`, `A5` ou `A4_2UP` (duas vias A5 lado a lado em A4 paisagem).
    pub format: String,
    pub clinic_name: String,
    pub subtitle: String,
    pub title: String,
    /// Quando definido, substitui apenas o primeiro título impresso no documento.
    pub title_override: Option<String>,
    pub seal: String,
    pub issuer_lines: Vec<String>,
    pub contact_lines: Vec<String>,
    pub footer_text: String,
    pub document_id: Option<String>,
    pub legal_notice: String,
    pub review_notice: String,
    pub rubrica: String,
    pub contract_rubrics: bool,
    pub logo: Option<PdfImage>,
    pub watermark_logo: Option<PdfImage>,
    /// Cor de destaque legal (ex.: azul fixo da Notificação B); padrão = `primary`.
    pub accent: Option<Rgb>,
}

#[derive(Debug, Clone, Copy)]
struct ThemeColors {
    primary: Rgb,
    primary_light: Rgb,
    secondary: Rgb,
    tint: Rgb,
    border: Rgb,
    ink: Rgb,
    muted: Rgb,
    paper: Rgb,
}

#[derive(Debug, Clone)]
struct ThemeState {
    cfg: PdfArtConfig,
    colors: ThemeColors,
}

pub(crate) fn hex_to_rgb(hex: &str, fallback: Rgb) -> Rgb {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return fallback;
    }
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(fallback[i / 2]);
    [p(0), p(2), p(4)]
}

fn blend_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round().clamp(0.0, 255.0) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round().clamp(0.0, 255.0) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round().clamp(0.0, 255.0) as u8,
    ]
}

fn circle_cmds(cx: f32, cy: f32, r: f32) -> Vec<PathCmd> {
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

/// Caminhos vetoriais do emblema odontológico (viewBox 80x80).
fn emblem_cmds(x0: f32, y0: f32, size: f32) -> (Vec<PathCmd>, Vec<PathCmd>) {
    let s = size / 80.0;
    let p = |x: f32, y: f32| (x0 + x * s, y0 + y * s);
    let mut bg = Vec::new();
    let (mx, my) = p(40.0, 40.0);
    bg.extend(circle_cmds(mx, my, 38.0 * s));
    let mut tooth = Vec::new();
    let raw: [PathCmd; 7] = [
        PathCmd::Move(40.0, 19.0),
        PathCmd::Curve(32.0, 13.0, 19.0, 14.0, 14.5, 25.0),
        PathCmd::Curve(10.0, 36.0, 15.0, 47.0, 19.5, 57.0),
        PathCmd::Curve(22.5, 65.0, 26.0, 67.0, 29.0, 60.0),
        PathCmd::Curve(32.0, 53.0, 33.5, 44.0, 40.0, 44.0),
        PathCmd::Curve(46.5, 44.0, 48.0, 53.0, 51.0, 60.0),
        PathCmd::Curve(54.0, 67.0, 57.5, 65.0, 60.5, 57.0),
    ];
    for cmd in raw {
        tooth.push(match cmd {
            PathCmd::Move(x, y) => {
                let (a, b) = p(x, y);
                PathCmd::Move(a, b)
            }
            PathCmd::Line(x, y) => {
                let (a, b) = p(x, y);
                PathCmd::Line(a, b)
            }
            PathCmd::Curve(x1, y1, x2, y2, x3, y3) => {
                let (a, b) = p(x1, y1);
                let (c, d) = p(x2, y2);
                let (e, f) = p(x3, y3);
                PathCmd::Curve(a, b, c, d, e, f)
            }
            PathCmd::Close => PathCmd::Close,
        });
    }
    let (c1, d1) = p(64.5, 44.0);
    let (c2, d2) = p(68.0, 36.0);
    let (c3, d3) = p(65.5, 26.0);
    tooth.push(PathCmd::Curve(c1, d1, c2, d2, c3, d3));
    tooth.push(PathCmd::Curve(p(61.0, 14.0).0, p(61.0, 14.0).1, p(48.0, 13.0).0, p(48.0, 13.0).1, p(40.0, 19.0).0, p(40.0, 19.0).1));
    tooth.push(PathCmd::Close);
    (bg, tooth)
}

/// Construtor de documentos PDF com fluxo paginado (A4 retrato no modo legado; A4/A5/tema no modo arte).
pub struct PdfBuilder {
    header: PdfHeader,
    footer: PdfFooter,
    pages: Vec<Page>,
    images: Vec<PdfImage>,
    y: f32,
    content_top: f32,
    content_bottom: f32,
    page_w: f32,
    page_h: f32,
    page_top_margin: f32,
    margin_x: f32,
    content_w: f32,
    serif: bool,
    base_size: f32,
    theme: Option<Box<ThemeState>>,
}

const TEXT_COLOR: Rgb = [31, 41, 55];
const MUTED_COLOR: Rgb = [100, 116, 139];
const DANGER_FILL: Rgb = [254, 226, 226];
const DANGER_BORDER: Rgb = [220, 38, 38];
const DANGER_TEXT: Rgb = [153, 27, 27];
const INFO_FILL: Rgb = [241, 245, 249];
const INFO_BORDER: Rgb = [203, 213, 225];

impl PdfBuilder {
    pub fn new(header: PdfHeader, footer: PdfFooter) -> Self {
        let mut builder = Self {
            header,
            footer,
            pages: Vec::new(),
            images: Vec::new(),
            y: 0.0,
            content_top: 0.0,
            content_bottom: CONTENT_BOTTOM,
            page_w: A4_WIDTH,
            page_h: A4_HEIGHT,
            page_top_margin: 46.0,
            margin_x: MARGIN_X,
            content_w: CONTENT_WIDTH,
            serif: false,
            base_size: 10.0,
            theme: None,
        };
        builder.new_page();
        builder
    }

    /// Construtor com arte/papelaria temática (Editorial Clínico e presets).
    pub fn with_art(mut header: PdfHeader, mut footer: PdfFooter, mut cfg: PdfArtConfig) -> Self {
        let colors = ThemeColors {
            primary: hex_to_rgb(&cfg.art.colors.primary, [15, 82, 87]),
            primary_light: hex_to_rgb(&cfg.art.colors.primary_light, [27, 122, 128]),
            secondary: hex_to_rgb(&cfg.art.colors.secondary, [200, 180, 150]),
            tint: hex_to_rgb(&cfg.art.colors.tint, [243, 248, 248]),
                border: hex_to_rgb(&cfg.art.colors.border, [213, 226, 226]),
            ink: hex_to_rgb(&cfg.art.colors.ink, [30, 41, 59]),
            muted: hex_to_rgb(&cfg.art.colors.muted, [90, 107, 115]),
            paper: hex_to_rgb(&cfg.art.colors.paper, [255, 255, 255]),
        };
        let format = cfg.format.to_uppercase();
        let (page_w, page_h, scale) = match format.as_str() {
            "A5" | "A4_2UP" => (A5_WIDTH, A5_HEIGHT, 0.72_f32),
            _ => (A4_WIDTH, A4_HEIGHT, 1.0_f32),
        };
        let margin_factor = match cfg.art.margin_preset.as_str() {
            "COMPACT" => 0.82_f32,
            "WIDE" => 1.24_f32,
            _ => 1.0_f32,
        };
        let margin_x = (if scale < 0.99 { 32.0 } else { 48.0 } * PX_TO_PT * margin_factor).max(18.0);
        let page_top_margin = (if scale < 0.99 { 24.0 } else { 34.0 } * PX_TO_PT * margin_factor).max(12.0);
        header.accent = cfg.accent.unwrap_or(colors.primary);
        if cfg.title.trim().is_empty() {
            cfg.title.clone_from(&header.title);
        }
        footer.review_notice = cfg.review_notice.clone();
        if footer.rubrica.trim().is_empty() {
            footer.rubrica = cfg.rubrica.clone();
        }
        let base_size = cfg.art.base_font_size.clamp(8.5, 13.0);
        let serif = cfg.art.is_serif();
        let content_bottom = page_h - (if cfg.contract_rubrics { 78.0 } else { 54.0 });
        let mut builder = Self {
            header,
            footer,
            pages: Vec::new(),
            images: Vec::new(),
            y: 0.0,
            content_top: 0.0,
            content_bottom,
            page_w,
            page_h,
            page_top_margin,
            margin_x,
            content_w: page_w - 2.0 * margin_x,
            serif,
            base_size,
            theme: Some(Box::new(ThemeState { cfg, colors })),
        };
        builder.new_page();
        builder
    }

    fn font(&self, bold: bool) -> Font {
        match (self.serif, bold) {
            (true, true) => Font::TimesBold,
            (true, false) => Font::Times,
            (false, true) => Font::HelveticaBold,
            (false, false) => Font::Helvetica,
        }
    }

    fn italic_font(&self) -> Font {
        if self.serif {
            Font::TimesOblique
        } else {
            Font::HelveticaOblique
        }
    }

    fn ink_color(&self) -> Rgb {
        self.theme.as_ref().map(|t| t.colors.ink).unwrap_or(TEXT_COLOR)
    }

    fn muted_rgb(&self) -> Rgb {
        self.theme.as_ref().map(|t| t.colors.muted).unwrap_or(MUTED_COLOR)
    }

    fn accent_rgb(&self) -> Rgb {
        self.theme.as_ref().map(|t| t.colors.primary).unwrap_or(self.header.accent)
    }

    fn fs(&self, size: f32) -> f32 {
        if self.theme.is_some() {
            size * (self.base_size / 10.5)
        } else {
            size
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_text_aligned(&mut self, x_left: f32, width: f32, y: f32, size: f32, bold: bool, color: Rgb, text: &str, align: &str) {
        let w = measure_text(text, size, bold);
        let x = match align {
            "CENTER" => x_left + (width - w) / 2.0,
            "RIGHT" => x_left + width - w,
            _ => x_left,
        };
        let f = self.font(bold);
        self.push_text(x, y, size, f, color, text);
    }

    fn new_page(&mut self) {
        let first = self.pages.is_empty();
        self.pages.push(Page { ops: Vec::new() });
        if let Some(mut theme) = self.theme.take() {
            self.draw_themed_page(&mut theme, first);
            self.theme = Some(theme);
            self.y = self.content_top;
            return;
        }
        let accent = self.header.accent;
        if first {
            let title = self.header.clinic_name.clone();
            self.push_text(MARGIN_X, 46.0, 18.0, Font::HelveticaBold, accent, &title);
            let mut header_extra = 0.0_f32;
            if !self.header.subtitle.is_empty() {
                let subtitle = self.header.subtitle.clone();
                let lines = wrap_text(&subtitle, 8.5, false, CONTENT_WIDTH);
                for (i, line) in lines.iter().enumerate() {
                    self.push_text(MARGIN_X, 70.0 + i as f32 * 11.0, 8.5, Font::Helvetica, MUTED_COLOR, line);
                }
                header_extra = lines.len().saturating_sub(1) as f32 * 11.0;
            }
            self.push_rect(MARGIN_X, 86.0 + header_extra, CONTENT_WIDTH, 2.2, Some(accent), None, 0.0);
            self.content_top = 104.0 + header_extra;
        } else {
            let title = self.header.clinic_name.clone();
            self.push_text(MARGIN_X, 28.0, 9.0, Font::HelveticaBold, accent, &title);
            let right = self.header.title.clone();
            let w = measure_text(&right, 8.5, false);
            self.push_text(A4_WIDTH - MARGIN_X - w, 28.0, 8.5, Font::Helvetica, MUTED_COLOR, &right);
            self.push_rect(MARGIN_X, 42.0, CONTENT_WIDTH, 0.7, Some(INFO_BORDER), None, 0.0);
            self.content_top = 58.0;
        }
        self.y = self.content_top;
    }

    fn draw_themed_page(&mut self, theme: &mut ThemeState, first: bool) {
        let c = theme.colors;
        let page_w = self.page_w;
        let page_h = self.page_h;
        let mx = self.margin_x;
        let cw = self.content_w;
        let top_margin = self.page_top_margin;
        let continuation = if first {
            "FULL".to_string()
        } else {
            theme.cfg.art.continuation.to_uppercase()
        };
        if continuation == "FOOTER_ONLY" && !first {
            self.content_top = top_margin;
            return;
        }
        let is_full = continuation == "FULL" || first;
        let art = theme.cfg.art.clone();
        // Papel sempre branco (ou cor do tema, que é branca por padrão).
        self.push_rect(0.0, 0.0, page_w, page_h, Some(c.paper), None, 0.0);

        // Marca d'água central (atrás do conteúdo).
        if art.watermark.show {
            let wm_size = if page_w < 500.0 { 220.0 } else { 310.0 } * PX_TO_PT;
            let cx = page_w / 2.0;
            let cy = page_h / 2.0;
            if art.watermark.style == "LOGO" {
                if let Some(logo) = theme.cfg.watermark_logo.clone() {
                    let ratio = logo.width as f32 / logo.height.max(1) as f32;
                    let (w, h) = if ratio >= 1.0 {
                        (wm_size, wm_size / ratio)
                    } else {
                        (wm_size * ratio, wm_size)
                    };
                    self.push_image_opacity(logo, cx - w / 2.0, cy - h / 2.0, w, h, art.watermark.opacity);
                } else {
                    self.draw_emblem(cx - wm_size / 2.0, cy - wm_size / 2.0, wm_size, c.primary_light, art.watermark.opacity);
                }
            } else {
                self.draw_emblem(cx - wm_size / 2.0, cy - wm_size / 2.0, wm_size, c.primary_light, art.watermark.opacity);
            }
        }

        // Barra superior 6px em gradiente.
        if art.header.top_bar {
            let bar_h = 6.0 * PX_TO_PT;
            let steps = 16;
            for i in 0..steps {
                let t = i as f32 / (steps - 1) as f32;
                let col = blend_rgb(c.primary, c.primary_light, t);
                self.push_rect(page_w * i as f32 / steps as f32, 0.0, page_w / steps as f32 + 0.2, bar_h, Some(col), None, 0.0);
            }
        }

        // Curvas vetoriais decorativas (superior direita e inferior esquerda).
        if art.header.curves {
            let cw_top = (page_w * 0.42).min(180.0);
            let ch_top = cw_top * 190.0 / 280.0;
            let ox = page_w - cw_top;
            let sx = cw_top / 280.0;
            let sy = ch_top / 190.0;
            let pt = |x: f32, y: f32| (ox + x * sx, y * sy);
            let (a1, b1, c1, d1) = (pt(280.0, 190.0), pt(185.0, 190.0), pt(95.0, 150.0), pt(62.0, 74.0));
            let (e1, f1, g1, h1) = (pt(46.0, 36.0), pt(72.0, 10.0), pt(112.0, 0.0), pt(280.0, 0.0));
            let curve1 = vec![
                PathCmd::Move(a1.0, a1.1),
                PathCmd::Curve(b1.0, b1.1, c1.0, c1.1, d1.0, d1.1),
                PathCmd::Curve(e1.0, e1.1, f1.0, f1.1, g1.0, g1.1),
                PathCmd::Line(h1.0, h1.1),
                PathCmd::Close,
            ];
            self.draw_path_styled(&curve1, Some(c.primary), None, 0.0, &PdfPathStyle { fill_opacity: 0.09, ..Default::default() });
            let (a2, b2, c2, d2) = (pt(280.0, 148.0), pt(222.0, 140.0), pt(172.0, 100.0), pt(160.0, 50.0));
            let (e2, f2, g2, h2) = (pt(154.0, 26.0), pt(180.0, 8.0), pt(210.0, 0.0), pt(280.0, 0.0));
            let curve2 = vec![
                PathCmd::Move(a2.0, a2.1),
                PathCmd::Curve(b2.0, b2.1, c2.0, c2.1, d2.0, d2.1),
                PathCmd::Curve(e2.0, e2.1, f2.0, f2.1, g2.0, g2.1),
                PathCmd::Line(h2.0, h2.1),
                PathCmd::Close,
            ];
            self.draw_path_styled(&curve2, Some(c.secondary), None, 0.0, &PdfPathStyle { fill_opacity: 0.18, ..Default::default() });

            let bl_w = (page_w * 0.30).min(130.0);
            let bl_h = bl_w * 130.0 / 220.0;
            let bx = 0.0;
            let by = page_h - bl_h;
            let bx_s = bl_w / 220.0;
            let by_s = bl_h / 130.0;
            let bp = |x: f32, y: f32| (bx + x * bx_s, by + y * by_s);
            let (p1, p2, p3, p4) = (bp(0.0, 0.0), bp(52.0, 8.0), bp(102.0, 40.0), bp(132.0, 80.0));
            let (p5, p6, p7, p8) = (bp(152.0, 106.0), bp(184.0, 122.0), bp(220.0, 130.0), bp(0.0, 130.0));
            let bottom_curve = vec![
                PathCmd::Move(p1.0, p1.1),
                PathCmd::Curve(p2.0, p2.1, p3.0, p3.1, p4.0, p4.1),
                PathCmd::Curve(p5.0, p5.1, p6.0, p6.1, p7.0, p7.1),
                PathCmd::Line(p8.0, p8.1),
                PathCmd::Close,
            ];
            self.draw_path_styled(&bottom_curve, Some(c.secondary), None, 0.0, &PdfPathStyle { fill_opacity: 0.12, ..Default::default() });
        }

        // Moldura discreta.
        if art.header.frame {
            let inset = 10.0 * PX_TO_PT;
            let style = PdfPathStyle { stroke_opacity: 0.85, dash: None, ..Default::default() };
            let frame = vec![
                PathCmd::Move(inset, inset),
                PathCmd::Line(page_w - inset, inset),
                PathCmd::Line(page_w - inset, page_h - inset),
                PathCmd::Line(inset, page_h - inset),
                PathCmd::Close,
            ];
            self.draw_path_styled(&frame, None, Some(c.border), 0.8, &style);
        }

        let align = art.header.logo_align.clone();
        if is_full {
            let logo_h_target = art.header.logo_height_px.clamp(32.0, 96.0) * PX_TO_PT;
            let brand_y = top_margin + 8.0;
            let mut brand_bottom = brand_y;
            if art.header.show_logo {
                if let Some(logo) = theme.cfg.logo.clone() {
                    let ratio = logo.width as f32 / logo.height.max(1) as f32;
                    let h = logo_h_target;
                    let w = (h * ratio).min(cw * 0.55);
                    let h = (w / ratio.max(0.001)).min(h);
                    let x = match align.as_str() {
                        "CENTER" => mx + (cw - w) / 2.0,
                        "RIGHT" => mx + cw - w,
                        _ => mx,
                    };
                    self.draw_logo_frame(&art, x, brand_y, w, h, c);
                    self.push_image(logo, x, brand_y, w, h);
                    brand_bottom = brand_y + h;
                } else {
                    let size = logo_h_target.min(64.0);
                    let x = match align.as_str() {
                        "CENTER" => mx + (cw - size) / 2.0,
                        "RIGHT" => mx + cw - size,
                        _ => mx,
                    };
                    if art.header.fallback == "MONOGRAM" {
                        self.draw_monogram(x, brand_y, size, &theme.cfg.clinic_name, c);
                    } else {
                        self.draw_emblem(x, brand_y, size, c.primary, 1.0);
                    }
                    brand_bottom = brand_y + size;
                }
            }
            let mut y = if brand_bottom > brand_y { brand_bottom + 7.0 } else { brand_y };
            let name = theme.cfg.clinic_name.clone();
            let name_size = 14.0_f32.max(12.0);
            let name_lines = wrap_text(&name, name_size, true, cw);
            for line in &name_lines {
                self.push_text_aligned(mx, cw, y, name_size, true, c.primary, line, &align);
                y += name_size * 1.25;
            }
            let mut sub_lines: Vec<String> = Vec::new();
            if !theme.cfg.subtitle.trim().is_empty() {
                sub_lines.push(theme.cfg.subtitle.clone());
            }
            for line in &theme.cfg.issuer_lines {
                if !line.trim().is_empty() {
                    sub_lines.push(line.clone());
                }
            }
            if art.header.contact_in_header {
                for line in &theme.cfg.contact_lines {
                    if !line.trim().is_empty() {
                        sub_lines.push(line.clone());
                    }
                }
            }
            for raw in sub_lines {
                for line in wrap_text(&raw, 7.8, false, cw) {
                    self.push_text_aligned(mx, cw, y, 7.8, false, c.muted, &line, &align);
                    y += 10.2;
                }
            }
            if !theme.cfg.seal.trim().is_empty() {
                y += 2.0;
                let seal = theme.cfg.seal.to_uppercase();
                let sw = measure_text(&seal, 7.2, true) + 16.0;
                let sx = mx + (cw - sw) / 2.0;
                self.push_rect(sx, y, sw, 15.0, Some(c.tint), Some(c.secondary), 0.7);
                self.push_text(sx + 8.0, y + 3.4, 7.2, self.font(true), c.primary, &seal);
                y += 19.0;
            }
            y += 3.0;
            if art.header.divider {
                self.push_line(mx, y, mx + cw, y, c.border, 0.7);
                let cy = y;
                let d = 3.0_f32;
                let diamond = vec![
                    PathCmd::Move(mx + cw / 2.0, cy - d),
                    PathCmd::Line(mx + cw / 2.0 + d, cy),
                    PathCmd::Line(mx + cw / 2.0, cy + d),
                    PathCmd::Line(mx + cw / 2.0 - d, cy),
                    PathCmd::Close,
                ];
                self.draw_path(&diamond, Some(c.secondary), None, 0.0);
                y += 5.0;
            }
            self.content_top = y + 12.0;
        } else {
            // Continuação compacta: barra/curvas + miniatura de marca + título à direita.
            let mini = 18.0_f32;
            let y = top_margin + 6.0;
            if art.header.show_logo {
                if let Some(logo) = theme.cfg.logo.clone() {
                    let ratio = logo.width as f32 / logo.height.max(1) as f32;
                    let h = art.header.logo_height_px.clamp(32.0, 96.0) * PX_TO_PT * 0.42;
                    let w = (h * ratio).min(cw * 0.4);
                    self.push_image(logo, mx, y, w, w / ratio.max(0.001));
                } else if art.header.fallback == "MONOGRAM" {
                    self.draw_monogram(mx, y, mini, &theme.cfg.clinic_name, c);
                } else {
                    self.draw_emblem(mx, y, mini, c.primary, 1.0);
                }
            }
            let name_x = if art.header.show_logo { mx + mini + 6.0 } else { mx };
            let name = theme.cfg.clinic_name.clone();
            self.push_text(name_x, y + 3.0, 8.8, self.font(true), c.primary, &name);
            let right = theme.cfg.title.clone();
            let rw = measure_text(&right, 8.0, false);
            self.push_text(mx + cw - rw, y + 3.4, 8.0, self.font(false), c.muted, &right);
            let line_y = y + mini + 5.0;
            self.push_line(mx, line_y, mx + cw, line_y, c.border, 0.6);
            self.content_top = line_y + 12.0;
        }
    }

    fn draw_emblem(&mut self, x: f32, y: f32, size: f32, color: Rgb, opacity: f32) {
        let (bg, tooth) = emblem_cmds(x, y, size);
        let bg_style = PdfPathStyle { fill_opacity: opacity * 0.16, stroke_opacity: opacity, ..Default::default() };
        self.draw_path_styled(&bg, Some(color), Some(color), (size / 80.0).max(0.6), &bg_style);
        let tooth_style = PdfPathStyle { fill_opacity: opacity, stroke_opacity: 0.0, ..Default::default() };
        self.draw_path_styled(&tooth, Some(color), None, 0.0, &tooth_style);
    }

    fn draw_monogram(&mut self, x: f32, y: f32, size: f32, clinic_name: &str, c: ThemeColors) {
        let bg = circle_cmds(x + size / 2.0, y + size / 2.0, size / 2.0);
        let style = PdfPathStyle { fill_opacity: 1.0, stroke_opacity: 1.0, ..Default::default() };
        self.draw_path_styled(&bg, Some(c.tint), Some(c.primary), (size / 80.0).max(0.6), &style);
        let initials: String = clinic_name
            .split_whitespace()
            .filter(|w| w.chars().count() > 1)
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        let text = if initials.is_empty() { "OC".to_string() } else { initials };
        let fsize = size * 0.42;
        let f = self.font(true);
        let tw = measure_text(&text, fsize, true);
        self.push_text(x + (size - tw) / 2.0, y + size * 0.26, fsize, f, c.primary, &text);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_logo_frame(&mut self, art: &ArtTheme, x: f32, y: f32, w: f32, h: f32, c: ThemeColors) {
        let pad = 4.0_f32;
        match art.header.logo_frame.to_uppercase().as_str() {
            "CIRCLE" => {
                let r = (w.max(h) / 2.0 + pad).max(h / 2.0 + pad);
                let cx = x + w / 2.0;
                let cy = y + h / 2.0;
                let path = circle_cmds(cx, cy, r);
                let style = PdfPathStyle { fill_opacity: 1.0, stroke_opacity: 1.0, ..Default::default() };
                self.draw_path_styled(&path, Some(c.tint), Some(c.border), 0.7, &style);
            }
            "ROUNDED" => {
                self.push_rect(x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad, Some(c.tint), Some(c.border), 0.7);
            }
            "THIN_BORDER" => {
                self.push_rect(x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad, None, Some(c.border), 0.5);
            }
            _ => {}
        }
    }

    fn current(&mut self) -> &mut Page {
        self.pages.last_mut().expect("sempre há ao menos uma página")
    }

    /// Posição vertical atual do cursor (para desenhos vetoriais absolutos).
    pub fn current_y(&self) -> f32 {
        self.y
    }

    pub fn content_left(&self) -> f32 {
        self.margin_x
    }

    pub fn content_width(&self) -> f32 {
        self.content_w
    }

    pub fn content_bottom(&self) -> f32 {
        self.content_bottom
    }

    pub fn set_rubrica(&mut self, rubrica: &str) {
        self.footer.rubrica = rubrica.trim().to_string();
    }

    /// Quebra de página explícita.
    pub fn page_break(&mut self) {
        self.new_page();
    }

    /// Texto livre em coordenadas absolutas (origem no topo-esquerdo).
    pub fn draw_text(&mut self, x: f32, y_top: f32, size: f32, bold: bool, color: Rgb, text: &str) {
        let font = self.font(bold);
        self.push_text(x, y_top, size, font, color, text);
    }

    /// Retângulo vetorial em coordenadas absolutas.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_rect(&mut self, x: f32, y_top: f32, w: f32, h: f32, fill: Option<Rgb>, stroke: Option<Rgb>, line_width: f32) {
        self.push_rect(x, y_top, w, h, fill, stroke, line_width);
    }

    /// Linha vetorial em coordenadas absolutas.
    pub fn draw_line(&mut self, x1: f32, y1_top: f32, x2: f32, y2_top: f32, color: Rgb, width: f32) {
        self.push_line(x1, y1_top, x2, y2_top, color, width);
    }

    /// Caminho vetorial (Bézier/linhas) com preenchimento e/ou contorno.
    pub fn draw_path(&mut self, commands: &[PathCmd], fill: Option<Rgb>, stroke: Option<Rgb>, line_width: f32) {
        self.draw_path_styled(commands, fill, stroke, line_width, &PdfPathStyle::default());
    }

    /// Caminho vetorial com opacidades, tracejado e recorte opcional (clip path).
    pub fn draw_path_styled(
        &mut self,
        commands: &[PathCmd],
        fill: Option<Rgb>,
        stroke: Option<Rgb>,
        line_width: f32,
        style: &PdfPathStyle,
    ) {
        self.current().ops.push(Op::Path {
            commands: commands.to_vec(),
            fill,
            fill_opacity: style.fill_opacity.clamp(0.0, 1.0),
            stroke,
            stroke_opacity: style.stroke_opacity.clamp(0.0, 1.0),
            line_width,
            dash: style.dash,
            clip: style.clip.clone(),
        });
    }

    /// Imagem PNG (assinatura) em coordenadas absolutas.
    pub fn draw_image(&mut self, image: PdfImage, x: f32, y_top: f32, w: f32, h: f32) {
        self.push_image(image, x, y_top, w, h);
    }

    fn push_text(&mut self, x: f32, y_top: f32, size: f32, font: Font, color: Rgb, text: &str) {
        self.current().ops.push(Op::Text {
            x,
            y_top,
            size,
            font,
            color,
            text: text.to_string(),
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn push_rect(&mut self, x: f32, y_top: f32, w: f32, h: f32, fill: Option<Rgb>, stroke: Option<Rgb>, line_width: f32) {
        self.current().ops.push(Op::Rect {
            x,
            y_top,
            w,
            h,
            fill,
            stroke,
            line_width,
        });
    }

    fn push_line(&mut self, x1: f32, y1_top: f32, x2: f32, y2_top: f32, color: Rgb, width: f32) {
        self.current().ops.push(Op::Line {
            x1,
            y1_top,
            x2,
            y2_top,
            color,
            width,
        });
    }

    /// Garante espaço vertical; senão abre nova página.
    pub fn ensure_space(&mut self, height: f32) {
        if self.y + height > self.content_bottom && self.y > self.content_top {
            self.new_page();
        }
    }

    pub fn spacer(&mut self, height: f32) {
        self.y += height.max(0.0);
    }

    /// Título principal do documento (centralizado, em destaque).
    pub fn title(&mut self, text: &str) {
        let mut effective = text.to_string();
        if let Some(theme) = self.theme.as_mut() {
            if let Some(custom) = theme.cfg.title_override.clone() {
                if !custom.trim().is_empty() {
                    theme.cfg.title = custom.clone();
                    effective = custom;
                }
            }
        }
        let text: &str = &effective;
        let size = self.fs(if self.theme.is_some() { 14.5 } else { 15.0 });
        let font = self.font(true);
        let accent = self.accent_rgb();
        let width = self.content_w;
        let left = self.margin_x;
        let page_w = self.page_w;
        let line_h = size * 1.4;
        let lines = wrap_text(text, size, true, width);
        self.ensure_space((lines.len() as f32) * line_h + 8.0);
        for line in lines {
            self.ensure_space(line_h);
            let w = measure_text(&line, size, true);
            let x = left + (width - w) / 2.0;
            let _ = page_w;
            let y = self.y;
            self.push_text(x, y, size, font, accent, &line);
            self.y += line_h;
        }
        self.y += 6.0;
    }

    /// Título de seção alinhado à esquerda.
    pub fn heading(&mut self, text: &str, size: f32) {
        let size = self.fs(size);
        let font = self.font(true);
        let color = if self.theme.is_some() { self.accent_rgb() } else { TEXT_COLOR };
        let width = self.content_w;
        let left = self.margin_x;
        let lines = wrap_text(text, size, true, width);
        for line in lines {
            self.ensure_space(size * 1.45 + 2.0);
            let y = self.y;
            self.push_text(left, y, size, font, color, &line);
            self.y += size * 1.45;
        }
        self.y += 3.0;
    }

    /// Parágrafo com quebra automática; respeita `\n` como nova linha/parágrafo.
    pub fn paragraph(&mut self, text: &str, size: f32, bold: bool) {
        let size = self.fs(size);
        let font = self.font(bold);
        let color = self.ink_color();
        let width = self.content_w;
        let left = self.margin_x;
        let line_height = size * 1.45;
        for line in wrap_text(text, size, bold, width) {
            if line.is_empty() {
                self.y += size * 0.55;
                continue;
            }
            self.ensure_space(line_height);
            let y = self.y;
            self.push_text(left, y, size, font, color, &line);
            self.y += line_height;
        }
    }

    /// Texto pequeno e discreto (notas de rodapé de seção).
    pub fn muted_line(&mut self, text: &str, size: f32) {
        let size = self.fs(size);
        let font = self.font(false);
        let color = self.muted_rgb();
        let width = self.content_w;
        let left = self.margin_x;
        for line in wrap_text(text, size, false, width) {
            self.ensure_space(size * 1.5);
            let y = self.y;
            self.push_text(left, y, size, font, color, &line);
            self.y += size * 1.5;
        }
    }

    /// Cartão do paciente (fundo suave, borda esquerda primária, texto compacto).
    pub fn patient_card(&mut self, title: Option<&str>, lines: &[String]) {
        let (fill, border, title_color, text_color) = match &self.theme {
            Some(t) => (t.colors.tint, t.colors.border, t.colors.primary, t.colors.ink),
            None => (INFO_FILL, INFO_BORDER, TEXT_COLOR, TEXT_COLOR),
        };
        let use_card = self.theme.as_ref().map(|t| t.cfg.art.patient_card).unwrap_or(true);
        if !use_card {
            if let Some(t) = title {
                self.paragraph(t, 10.0, true);
            }
            for line in lines {
                self.paragraph(line, 10.0, false);
            }
            return;
        }
        let pad = 9.0;
        let body_size = self.fs(9.6);
        let left = self.margin_x;
        let width = self.content_w;
        let mut wrapped: Vec<String> = Vec::new();
        if let Some(t) = title.filter(|t| !t.trim().is_empty()) {
            wrapped.push(t.trim().to_string());
        }
        for raw in lines {
            for l in wrap_text(raw, body_size, false, width - 2.0 * pad - 3.5) {
                wrapped.push(l);
            }
        }
        if wrapped.is_empty() {
            wrapped.push(String::new());
        }
        let line_h = body_size * 1.42;
        let block_h = pad * 2.0 + wrapped.len() as f32 * line_h;
        self.ensure_space(block_h.min(self.content_bottom - self.content_top));
        let top = self.y;
        let theme_colors = self.theme.as_ref().map(|t| t.colors);
        self.push_rect(left, top, width, block_h, Some(fill), Some(border), 0.6);
        self.push_rect(left, top, 3.5, block_h, Some(title_color), None, 0.0);
        let _ = theme_colors;
        let mut cursor = top + pad;
        for (i, line) in wrapped.iter().enumerate() {
            let is_title = i == 0 && title.is_some();
            let font = self.font(is_title);
            let color = if is_title { title_color } else { text_color };
            if !line.is_empty() {
                self.push_text(left + pad + 3.0, cursor, body_size, font, color, line);
            }
            cursor += line_h;
        }
        self.y = top + block_h + 8.0;
    }

    /// Caixa com título e linhas, com quebra entre páginas quando necessário.
    pub fn boxed(
        &mut self,
        title: Option<&str>,
        lines: &[String],
        fill: Rgb,
        border: Rgb,
        title_color: Rgb,
        text_color: Rgb,
    ) {
        let body_size = self.fs(10.0);
        let title_size = self.fs(10.0);
        let line_height = body_size * 1.42;
        let title_line_h = title_size * 1.38;
        let pad = 9.0;
        let content_w = self.content_w;
        let margin_x = self.margin_x;
        let (fill, border, title_color, text_color) = match (&self.theme, fill == INFO_FILL && border == INFO_BORDER) {
            (Some(t), true) => (t.colors.tint, t.colors.border, t.colors.primary, t.colors.ink),
            _ => (fill, border, title_color, text_color),
        };
        let wrapped_title: Vec<String> = match title {
            Some(t) if !t.trim().is_empty() => wrap_text(t, title_size, true, content_w - 2.0 * pad),
            _ => Vec::new(),
        };
        let title_height = if wrapped_title.is_empty() {
            0.0
        } else {
            wrapped_title.len() as f32 * title_line_h + 4.0
        };
        let mut wrapped_body: Vec<String> = Vec::new();
        for raw in lines {
            for l in wrap_text(raw, body_size, false, content_w - 2.0 * pad) {
                wrapped_body.push(l);
            }
        }
        if wrapped_body.is_empty() {
            wrapped_body.push(String::new());
        }
        let mut index = 0usize;
        let mut first_chunk = true;
        while index < wrapped_body.len() {
            // Se não há espaço nem para o cabeçalho + 2 linhas, abre nova página.
            let min_needed = pad * 2.0 + title_height + line_height * 2.0;
            self.ensure_space(min_needed.min(self.content_bottom - self.content_top));
            let available = self.content_bottom - self.y - 6.0;
            let usable = (available - pad * 2.0 - if first_chunk { title_height } else { 0.0 }).max(0.0);
            let mut fit = (usable / line_height).floor() as usize;
            if fit == 0 {
                if self.y > self.content_top {
                    self.new_page();
                    continue;
                }
                fit = 1;
            }
            let take = fit.min(wrapped_body.len() - index);
            let chunk_title_h = if first_chunk { title_height } else { 0.0 };
            let box_h = pad * 2.0 + chunk_title_h + take as f32 * line_height;
            let box_top = self.y;
            self.push_rect(margin_x, box_top, content_w, box_h, Some(fill), Some(border), 0.8);
            let mut cursor = box_top + pad;
            let title_font = self.font(true);
            let body_font = self.font(false);
            if first_chunk {
                for t in &wrapped_title {
                    self.push_text(margin_x + pad, cursor, title_size, title_font, title_color, t);
                    cursor += title_line_h;
                }
                if !wrapped_title.is_empty() {
                    cursor += 4.0;
                }
            }
            for line in wrapped_body.iter().skip(index).take(take) {
                if !line.is_empty() {
                    self.push_text(margin_x + pad, cursor, body_size, body_font, text_color, line);
                }
                cursor += line_height;
            }
            self.y = box_top + box_h + 8.0;
            index += take;
            first_chunk = false;
        }
    }

    /// Caixa de alerta (fundo claro + borda colorida).
    pub fn callout(&mut self, title: &str, body: &str, tone: CalloutTone) {
        let (fill, border, title_color, text_color) = match tone {
            CalloutTone::Danger => (DANGER_FILL, DANGER_BORDER, DANGER_TEXT, DANGER_TEXT),
            CalloutTone::Info => (INFO_FILL, INFO_BORDER, TEXT_COLOR, TEXT_COLOR),
        };
        let lines: Vec<String> = if body.trim().is_empty() {
            Vec::new()
        } else {
            body.split('\n').map(|s| s.to_string()).collect()
        };
        self.boxed(Some(title), &lines, fill, border, title_color, text_color);
    }

    fn push_image(&mut self, image: PdfImage, x: f32, y_top: f32, w: f32, h: f32) -> usize {
        self.push_image_opacity(image, x, y_top, w, h, 1.0)
    }

    fn push_image_opacity(&mut self, image: PdfImage, x: f32, y_top: f32, w: f32, h: f32, opacity: f32) -> usize {
        let idx = self.images.len();
        self.images.push(image);
        self.current().ops.push(Op::Image {
            x,
            y_top,
            w,
            h,
            image: idx,
            opacity: opacity.clamp(0.0, 1.0),
        });
        idx
    }

    /// Bloco de assinatura (imagem para SCREEN, linha para PAPER, nada para NONE).
    pub fn signature(&mut self, signer: &PdfSigner) {
        if signer.mode == "NONE" {
            return;
        }
        let block_height = 118.0;
        self.ensure_space(block_height);
        // Se a página recém-aberta ainda não tem espaço suficiente, escreve mesmo assim.
        let center_x = self.page_w / 2.0;
        let ink = self.ink_color();
        let muted = self.muted_rgb();
        let bold_font = self.font(true);
        let regular_font = self.font(false);
        if signer.mode == "SCREEN" {
            if let Some(image) = signer.signature.clone() {
                let ratio = image.width as f32 / image.height.max(1) as f32;
                let max_w = 190.0;
                let max_h = 58.0;
                let (w, h) = if ratio >= max_w / max_h {
                    (max_w, max_w / ratio)
                } else {
                    (max_h * ratio, max_h)
                };
                let x = center_x - w / 2.0;
                let y = self.y;
                self.push_image(image, x, y, w, h);
                self.y += h + 6.0;
            }
        } else {
            // PAPER: linha para assinatura manuscrita.
            self.y += 36.0;
            let line_w = 250.0_f32.min(self.content_w * 0.7);
            let y = self.y;
            self.push_line(center_x - line_w / 2.0, y, center_x + line_w / 2.0, y, ink, 0.9);
            self.y += 6.0;
        }
        if !signer.name.trim().is_empty() {
            let label = signer.name.trim().to_string();
            let size = self.fs(10.5);
            let w = measure_text(&label, size, true);
            let y = self.y;
            self.push_text(center_x - w / 2.0, y, size, bold_font, ink, &label);
            self.y += 15.0;
        }
        let cro = if signer.cro.trim().is_empty() {
            "Cirurgião-dentista".to_string()
        } else {
            signer.cro.trim().to_string()
        };
        let cro_size = self.fs(9.0);
        let cro_w = measure_text(&cro, cro_size, false);
        let y = self.y;
        self.push_text(center_x - cro_w / 2.0, y, cro_size, regular_font, muted, &cro);
        self.y += 13.0;
        let caption = if signer.mode == "SCREEN" {
            format!("Assinado eletronicamente em {}", signer.signed_at)
        } else {
            "Assinatura do profissional".to_string()
        };
        let cap_size = self.fs(8.0);
        let cap_w = measure_text(&caption, cap_size, false);
        let y = self.y;
        self.push_text(center_x - cap_w / 2.0, y, cap_size, regular_font, muted, &caption);
        self.y += 16.0;
    }

    /// Finaliza o PDF: desenha rodapés, comprime imagens, monta objetos e referências cruzadas.
    pub fn finish(mut self) -> Vec<u8> {
        if self.theme.is_some() {
            return self.finish_themed();
        }
        let total_pages = self.pages.len().max(1);
        let note = self.footer.note.clone();
        let review = self.footer.review_notice.clone();
        let rubrica = self.footer.rubrica.clone();
        let accent = self.header.accent;
        for (idx, page) in self.pages.iter_mut().enumerate() {
            let footer_line_y = A4_HEIGHT - 46.0;
            page.ops.push(Op::Rect {
                x: MARGIN_X,
                y_top: footer_line_y,
                w: CONTENT_WIDTH,
                h: 0.6,
                fill: Some(INFO_BORDER),
                stroke: None,
                line_width: 0.0,
            });
            if !note.is_empty() {
                let mut note_line = note.trim().replace('\n', " ");
                while measure_text(&note_line, 7.8, false) > CONTENT_WIDTH * 0.68 && note_line.chars().count() > 8 {
                    note_line.pop();
                }
                page.ops.push(Op::Text {
                    x: MARGIN_X,
                    y_top: footer_line_y + 6.0,
                    size: 7.8,
                    font: Font::Helvetica,
                    color: MUTED_COLOR,
                    text: note_line,
                });
            }
            let page_label = format!("Página {} de {}", idx + 1, total_pages);
            let w = measure_text(&page_label, 7.8, false);
            page.ops.push(Op::Text {
                x: A4_WIDTH - MARGIN_X - w,
                y_top: footer_line_y + 6.0,
                size: 7.8,
                font: Font::Helvetica,
                color: MUTED_COLOR,
                text: page_label,
            });
            if !review.is_empty() {
                let rw = measure_text(&review, 7.0, false);
                let rx = (A4_WIDTH - rw) / 2.0;
                page.ops.push(Op::Text {
                    x: rx.max(MARGIN_X),
                    y_top: footer_line_y + 18.0,
                    size: 7.0,
                    font: Font::HelveticaOblique,
                    color: accent,
                    text: review.clone(),
                });
            }
            if !rubrica.is_empty() {
                let label = format!("Rubrica: {}", rubrica);
                page.ops.push(Op::Text {
                    x: MARGIN_X,
                    y_top: footer_line_y - 11.0,
                    size: 7.2,
                    font: Font::Helvetica,
                    color: MUTED_COLOR,
                    text: label,
                });
            }
        }

        // Compressão das imagens (FlateDecode).
        let mut compressed_images: Vec<Vec<u8>> = Vec::with_capacity(self.images.len());
        for image in &self.images {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            if encoder.write_all(&image.rgb).is_err() {
                // Sem compressão: mantém vazio (não deve ocorrer com Vec como destino).
            }
            compressed_images.push(encoder.finish().unwrap_or_default());
        }

        let fonts: [Font; 3] = [Font::Helvetica, Font::HelveticaBold, Font::HelveticaOblique];
        // IDs: 1 catálogo, 2 páginas, 3..5 fontes, 6.. imagens, depois páginas/conteúdo.
        let first_image_id = 3 + fonts.len();
        let first_page_id = first_image_id + self.images.len();
        let page_id = |i: usize| first_page_id + i * 2;
        let content_id = |i: usize| first_page_id + i * 2 + 1;

        let mut objects: Vec<(usize, Vec<u8>)> = Vec::new();

        // 1: catálogo
        objects.push((
            1,
            b"<< /Type /Catalog /Pages 2 0 R /PageMode /UseNone >>".to_vec(),
        ));

        // 2: páginas
        let kids: Vec<String> = (0..total_pages).map(|i| format!("{} 0 R", page_id(i))).collect();
        objects.push((
            2,
            format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), total_pages).into_bytes(),
        ));

        // Fontes
        for (i, font) in fonts.iter().enumerate() {
            let body = format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
                font.base_font()
            );
            objects.push((3 + i, body.into_bytes()));
        }

        // Imagens
        for (i, image) in self.images.iter().enumerate() {
            let mut body: Vec<u8> = Vec::new();
            let _ = write!(
                body,
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
                image.width,
                image.height,
                compressed_images[i].len()
            );
            body.extend_from_slice(&compressed_images[i]);
            body.extend_from_slice(b"\nendstream");
            objects.push((first_image_id + i, body));
        }

        // Páginas e conteúdos
        for (i, page) in self.pages.iter().enumerate() {
            let mut resources = String::from("<< /Font <<");
            for font in fonts {
                let _ = write!(resources, " /{} {} 0 R", font.resource(), 3 + fonts.iter().position(|f| *f == font).unwrap_or(0));
            }
            resources.push_str(" >> /ExtGState <<");
            for i in 1..=20 {
                let alpha = i as f32 * 0.05;
                let _ = write!(resources, " /GSa{i:02} << /ca {alpha:.2} /CA {alpha:.2} >>");
            }
            resources.push_str(" >>");
            if !self.images.is_empty() {
                resources.push_str(" /XObject <<");
                for (idx, _) in self.images.iter().enumerate() {
                    let _ = write!(resources, " /Im{idx} {} 0 R", first_image_id + idx);
                }
                resources.push_str(" >>");
            }
            resources.push_str(" >>");
            let page_obj = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {A4_WIDTH:.2} {A4_HEIGHT:.2}] /Resources {resources} /Contents {} 0 R >>",
                content_id(i)
            );
            objects.push((page_id(i), page_obj.into_bytes()));
            let stream = render_content_stream(page);
            let mut content_body = Vec::new();
            let _ = write!(content_body, "<< /Length {} >>\nstream\n", stream.len());
            content_body.extend_from_slice(&stream);
            content_body.extend_from_slice(b"\nendstream");
            objects.push((content_id(i), content_body));
        }

        // Ordena por id para escrita sequencial.
        objects.sort_by_key(|(id, _)| *id);

        // Info (título em UTF-16BE com BOM para acentos; produtor em ASCII).
        let info_id = objects.iter().map(|(id, _)| *id).max().unwrap_or(0) + 1;
        let title_hex: String = {
            let mut s = String::from("FEFF");
            for unit in self.header.title.encode_utf16() {
                let _ = write!(s, "{unit:04X}");
            }
            s
        };
        let info = format!(
            "<< /Title <{title_hex}> /Producer (OdontoClinic Pro) /Creator (OdontoClinic Pro) >>"
        );
        objects.push((info_id, info.into_bytes()));

        let total_objects = info_id;
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets: Vec<usize> = vec![0; total_objects + 1];
        for (id, body) in &objects {
            offsets[*id] = out.len();
            let _ = writeln!(out, "{id} 0 obj");
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref_offset = out.len();
        out.extend_from_slice(b"xref\n");
        let _ = writeln!(out, "0 {}", total_objects + 1);
        out.extend_from_slice(b"0000000000 65535 f \n");
        for &off in offsets.iter().skip(1).take(total_objects) {
            let _ = writeln!(out, "{off:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R /Info {} 0 R >>\nstartxref\n{}\n%%EOF\n",
            total_objects + 1,
            info_id,
            xref_offset
        );
        out
    }

    fn finish_themed(mut self) -> Vec<u8> {
        let theme = self.theme.as_ref().expect("tema presente").clone();
        let c = theme.colors;
        let total_logical = self.pages.len().max(1);
        let font_regular = self.font(false);
        let font_italic = self.italic_font();
        let page_w = self.page_w;
        let page_h = self.page_h;
        let mx = self.margin_x;
        let cw = self.content_w;
        let cfg_format = theme.cfg.format.to_uppercase();

        // Rodapés (desenhados em cada página lógica antes da composição 2-up).
        for idx in 0..self.pages.len() {
            let contract = theme.cfg.contract_rubrics;
            let footer_line_y = page_h - if contract { 34.0 } else { 46.0 };
            let ops = &mut self.pages[idx].ops;
            ops.push(Op::Rect {
                x: mx,
                y_top: footer_line_y,
                w: cw,
                h: 0.6,
                fill: Some(c.border),
                stroke: None,
                line_width: 0.0,
            });
            let mut left_parts: Vec<String> = Vec::new();
            let note = self.footer.note.trim();
            if !note.is_empty() {
                left_parts.push(note.replace('\n', " "));
            }
            if !theme.cfg.footer_text.trim().is_empty() && !left_parts.iter().any(|p| p == theme.cfg.footer_text.trim()) {
                left_parts.push(theme.cfg.footer_text.trim().to_string());
            }
            if theme.cfg.art.footer.show_contact && !theme.cfg.contact_lines.is_empty() {
                let joined = theme.cfg.contact_lines.join(" · ");
                if !left_parts.iter().any(|p| p == &joined) {
                    left_parts.push(joined);
                }
            }
            if !theme.cfg.legal_notice.trim().is_empty() && !left_parts.iter().any(|p| p == theme.cfg.legal_notice.trim()) {
                left_parts.push(theme.cfg.legal_notice.trim().to_string());
            }
            let page_label = if theme.cfg.art.footer.show_page_numbers {
                format!("Página {} de {}", idx + 1, total_logical)
            } else {
                String::new()
            };
            let id_text = if theme.cfg.art.footer.show_document_id {
                theme
                    .cfg
                    .document_id
                    .as_ref()
                    .map(|id| format!("Documento nº {}", short_doc_id(id)))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let right_w = 130.0_f32.min(cw * 0.4);
            let left_max = (cw - right_w - 8.0).max(90.0);
            let left_text = truncate_to_width(&left_parts.join(" · "), 7.0, false, left_max);
            if !left_text.is_empty() {
                ops.push(Op::Text {
                    x: mx,
                    y_top: footer_line_y + 6.0,
                    size: 7.0,
                    font: font_regular,
                    color: c.muted,
                    text: left_text,
                });
            }
            if !page_label.is_empty() {
                let w = measure_text(&page_label, 7.2, false);
                ops.push(Op::Text {
                    x: mx + cw - w,
                    y_top: footer_line_y + 6.0,
                    size: 7.2,
                    font: font_regular,
                    color: c.muted,
                    text: page_label,
                });
            }
            if !id_text.is_empty() {
                let w = measure_text(&id_text, 6.4, false);
                ops.push(Op::Text {
                    x: mx + cw - w,
                    y_top: footer_line_y + 15.0,
                    size: 6.4,
                    font: font_regular,
                    color: c.muted,
                    text: id_text,
                });
            }
            if !theme.cfg.review_notice.trim().is_empty() {
                let review = truncate_to_width(theme.cfg.review_notice.trim(), 7.2, false, cw);
                let rw = measure_text(&review, 7.2, false);
                ops.push(Op::Text {
                    x: mx + (cw - rw).max(0.0) / 2.0,
                    y_top: footer_line_y - 11.0,
                    size: 7.2,
                    font: font_italic,
                    color: c.primary,
                    text: review,
                });
            }
            if contract {
                let line_w = 86.25_f32; // 115px
                let y_label = footer_line_y - 35.0;
                let y_line = footer_line_y - 20.0;
                ops.push(Op::Text {
                    x: mx,
                    y_top: y_label,
                    size: 7.0,
                    font: font_regular,
                    color: c.muted,
                    text: "Rubrica Contratante".to_string(),
                });
                ops.push(Op::Line {
                    x1: mx,
                    y1_top: y_line,
                    x2: mx + line_w,
                    y2_top: y_line,
                    color: c.border,
                    width: 0.7,
                });
                let rx = mx + cw - line_w;
                ops.push(Op::Text {
                    x: rx,
                    y_top: y_label,
                    size: 7.0,
                    font: font_regular,
                    color: c.muted,
                    text: "Rubrica Contratada".to_string(),
                });
                ops.push(Op::Line {
                    x1: rx,
                    y1_top: y_line,
                    x2: rx + line_w,
                    y2_top: y_line,
                    color: c.border,
                    width: 0.7,
                });
            } else if !self.footer.rubrica.trim().is_empty() {
                let text = format!(
                    "Rubrica: {}",
                    truncate_to_width(self.footer.rubrica.trim(), 7.0, false, (cw - 40.0).max(80.0))
                );
                ops.push(Op::Text {
                    x: mx,
                    y_top: footer_line_y - 11.0,
                    size: 7.0,
                    font: font_regular,
                    color: c.muted,
                    text,
                });
            }
        }

        // Composição 2-up (A4 paisagem com duas vias A5 lado a lado).
        let pages: Vec<(Page, f32, f32)> = if cfg_format == "A4_2UP" {
            let mut src = std::mem::take(&mut self.pages);
            if src.len() == 1 {
                let p = src.pop().unwrap();
                let mut ops = vec![Op::Group {
                    dx: 0.0,
                    ops: p.ops.clone(),
                }];
                ops.push(Op::Group {
                    dx: TWO_UP_WIDTH - A5_WIDTH,
                    ops: p.ops,
                });
                vec![(Page { ops }, TWO_UP_WIDTH, A5_HEIGHT)]
            } else {
                let mut out = Vec::new();
                let mut it = src.into_iter();
                while let Some(l) = it.next() {
                    let mut ops = vec![Op::Group { dx: 0.0, ops: l.ops }];
                    if let Some(r) = it.next() {
                        ops.push(Op::Group {
                            dx: TWO_UP_WIDTH - A5_WIDTH,
                            ops: r.ops,
                        });
                    }
                    out.push((Page { ops }, TWO_UP_WIDTH, A5_HEIGHT));
                }
                out
            }
        } else {
            std::mem::take(&mut self.pages)
                .into_iter()
                .map(|p| (p, page_w, page_h))
                .collect()
        };
        let total_pages = pages.len().max(1);

        // Compressão das imagens (RGB + alfa opcional).
        let mut compressed_images: Vec<Vec<u8>> = Vec::with_capacity(self.images.len());
        let mut compressed_alpha: Vec<Option<Vec<u8>>> = Vec::with_capacity(self.images.len());
        for image in &self.images {
            let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
            let _ = enc.write_all(&image.rgb);
            compressed_images.push(enc.finish().unwrap_or_default());
            if let Some(alpha) = &image.alpha {
                let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
                let _ = enc.write_all(alpha);
                compressed_alpha.push(Some(enc.finish().unwrap_or_default()));
            } else {
                compressed_alpha.push(None);
            }
        }

        let font_count = ALL_FONTS.len();
        let first_image_id = 3 + font_count;
        let smask_count = self.images.iter().filter(|i| i.alpha.is_some()).count();
        let first_smask_id = first_image_id + self.images.len();
        let first_page_id = first_smask_id + smask_count;
        let page_id = |i: usize| first_page_id + i * 2;
        let content_id = |i: usize| first_page_id + i * 2 + 1;

        let mut objects: Vec<(usize, Vec<u8>)> = Vec::new();
        objects.push((
            1,
            b"<< /Type /Catalog /Pages 2 0 R /PageMode /UseNone >>".to_vec(),
        ));
        let kids: Vec<String> = (0..total_pages).map(|i| format!("{} 0 R", page_id(i))).collect();
        objects.push((
            2,
            format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), total_pages).into_bytes(),
        ));
        for (i, font) in ALL_FONTS.iter().enumerate() {
            let body = format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
                font.base_font()
            );
            objects.push((3 + i, body.into_bytes()));
        }
        let mut smask_cursor = first_smask_id;
        for i in 0..self.images.len() {
            let image = &self.images[i];
            let smask_id = if let Some(alpha_stream) = &compressed_alpha[i] {
                let id = smask_cursor;
                smask_cursor += 1;
                let mut body: Vec<u8> = Vec::new();
                let _ = write!(
                    body,
                    "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
                    image.width,
                    image.height,
                    alpha_stream.len()
                );
                body.extend_from_slice(alpha_stream);
                body.extend_from_slice(b"\nendstream");
                objects.push((id, body));
                Some(id)
            } else {
                None
            };
            let smask_part = smask_id.map(|id| format!(" /SMask {id} 0 R")).unwrap_or_default();
            let mut body: Vec<u8> = Vec::new();
            let _ = write!(
                body,
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode{smask_part} /Length {} >>\nstream\n",
                image.width,
                image.height,
                compressed_images[i].len()
            );
            body.extend_from_slice(&compressed_images[i]);
            body.extend_from_slice(b"\nendstream");
            objects.push((first_image_id + i, body));
        }
        for (i, (page, pw, ph)) in pages.iter().enumerate() {
            let mut resources = String::from("<< /Font <<");
            for (fi, font) in ALL_FONTS.iter().enumerate() {
                let _ = write!(resources, " /{} {} 0 R", font.resource(), 3 + fi);
            }
            resources.push_str(" >> /ExtGState <<");
            for g in 1..=20 {
                let alpha_v = g as f32 * 0.05;
                let _ = write!(resources, " /GSa{g:02} << /ca {alpha_v:.2} /CA {alpha_v:.2} >>");
            }
            resources.push_str(" >>");
            if !self.images.is_empty() {
                resources.push_str(" /XObject <<");
                for idx in 0..self.images.len() {
                    let _ = write!(resources, " /Im{idx} {} 0 R", first_image_id + idx);
                }
                resources.push_str(" >>");
            }
            resources.push_str(" >>");
            let page_obj = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources {resources} /Contents {} 0 R >>",
                content_id(i)
            );
            objects.push((page_id(i), page_obj.into_bytes()));
            let stream = render_content_stream_sized(page, *ph);
            let mut content_body = Vec::new();
            let _ = write!(content_body, "<< /Length {} >>\nstream\n", stream.len());
            content_body.extend_from_slice(&stream);
            content_body.extend_from_slice(b"\nendstream");
            objects.push((content_id(i), content_body));
        }
        objects.sort_by_key(|(id, _)| *id);
        let info_id = objects.iter().map(|(id, _)| *id).max().unwrap_or(0) + 1;
        let title_hex: String = {
            let mut s = String::from("FEFF");
            for unit in self.header.title.encode_utf16() {
                let _ = write!(s, "{unit:04X}");
            }
            s
        };
        let info = format!(
            "<< /Title <{title_hex}> /Producer (OdontoClinic Pro) /Creator (OdontoClinic Pro) >>"
        );
        objects.push((info_id, info.into_bytes()));
        let total_objects = info_id;
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets: Vec<usize> = vec![0; total_objects + 1];
        for (id, body) in &objects {
            offsets[*id] = out.len();
            let _ = writeln!(out, "{id} 0 obj");
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref_offset = out.len();
        out.extend_from_slice(b"xref\n");
        let _ = writeln!(out, "0 {}", total_objects + 1);
        out.extend_from_slice(b"0000000000 65535 f \n");
        for &off in offsets.iter().skip(1).take(total_objects) {
            let _ = writeln!(out, "{off:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R /Info {} 0 R >>\nstartxref\n{}\n%%EOF\n",
            total_objects + 1,
            info_id,
            xref_offset
        );
        out
    }
}

fn truncate_to_width(text: &str, size: f32, bold: bool, max_width: f32) -> String {
    if max_width <= 0.0 || text.is_empty() {
        return String::new();
    }
    if measure_text(text, size, bold) <= max_width {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() && measure_text(&chars.iter().collect::<String>(), size, bold) > max_width - 6.0 {
        chars.pop();
    }
    let mut out: String = chars.into_iter().collect();
    out.push('…');
    out
}

fn short_doc_id(id: &str) -> String {
    let clean = id.trim();
    if clean.len() <= 12 {
        clean.to_string()
    } else {
        format!("{}…{}", &clean[..8], &clean[clean.len() - 4..])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalloutTone {
    Danger,
    Info,
}

fn rg(color: Rgb) -> String {
    format!(
        "{:.3} {:.3} {:.3}",
        color[0] as f32 / 255.0,
        color[1] as f32 / 255.0,
        color[2] as f32 / 255.0
    )
}

fn escape_pdf_text(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 8);
    for &b in bytes {
        match b {
            b'(' | b')' | b'\\' => {
                out.push(b'\\');
                out.push(b);
            }
            _ => out.push(b),
        }
    }
    out
}

fn write_opacity(out: &mut Vec<u8>, opacity: f32) {
    if opacity >= 0.995 {
        return;
    }
    let step = ((opacity.clamp(0.05, 1.0) * 20.0).round() as i32).clamp(1, 20);
    let _ = writeln!(out, "/GSa{step:02} gs");
}

fn emit_path_cmds(out: &mut Vec<u8>, commands: &[PathCmd]) {
    for cmd in commands {
        match cmd {
            PathCmd::Move(x, y) => {
                let _ = writeln!(out, "{:.2} {:.2} m", x, A4_HEIGHT - *y);
            }
            PathCmd::Line(x, y) => {
                let _ = writeln!(out, "{:.2} {:.2} l", x, A4_HEIGHT - *y);
            }
            PathCmd::Curve(x1, y1, x2, y2, x3, y3) => {
                let _ = writeln!(
                    out,
                    "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
                    x1,
                    A4_HEIGHT - *y1,
                    x2,
                    A4_HEIGHT - *y2,
                    x3,
                    A4_HEIGHT - *y3
                );
            }
            PathCmd::Close => out.extend_from_slice(b"h\n"),
        }
    }
}

fn render_content_stream(page: &Page) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for op in &page.ops {
        match op {
            Op::Text {
                x,
                y_top,
                size,
                font,
                color,
                text,
            } => {
                let baseline = A4_HEIGHT - (*y_top + *size * 0.8);
                let escaped = escape_pdf_text(&win_ansi_bytes(text));
                out.extend_from_slice(b"BT\n");
                let _ = writeln!(out, "/{} {:.2} Tf", font.resource(), size);
                let _ = writeln!(out, "{} rg", rg(*color));
                let _ = writeln!(out, "1 0 0 1 {:.2} {:.2} Tm", x, baseline);
                out.push(b'(');
                out.extend_from_slice(&escaped);
                out.extend_from_slice(b") Tj\nET\n");
            }
            Op::Rect {
                x,
                y_top,
                w,
                h,
                fill,
                stroke,
                line_width,
            } => {
                let bottom = A4_HEIGHT - (*y_top + *h);
                if let Some(fill) = fill {
                    let _ = writeln!(out, "{} rg", rg(*fill));
                    let _ = writeln!(out, "{:.2} {:.2} {:.2} {:.2} re f", x, bottom, w, h);
                }
                if let Some(stroke) = stroke {
                    let _ = write!(
                        out,
                        "{:.2} w\n{} RG\n{:.2} {:.2} {:.2} {:.2} re S\n",
                        line_width,
                        rg(*stroke),
                        x,
                        bottom,
                        w,
                        h
                    );
                }
            }
            Op::Line {
                x1,
                y1_top,
                x2,
                y2_top,
                color,
                width,
            } => {
                let _ = write!(
                    out,
                    "{:.2} w\n{} RG\n{:.2} {:.2} m {:.2} {:.2} l S\n",
                    width,
                    rg(*color),
                    x1,
                    A4_HEIGHT - *y1_top,
                    x2,
                    A4_HEIGHT - *y2_top
                );
            }
            Op::Image { x, y_top, w, h, image, .. } => {
                let bottom = A4_HEIGHT - (*y_top + *h);
                let _ = write!(
                    out,
                    "q\n{:.2} 0 0 {:.2} {:.2} {:.2} cm\n/Im{} Do\nQ\n",
                    w, h, x, bottom, image
                );
            }
            Op::Group { .. } => {}
            Op::Path {
                commands,
                fill,
                fill_opacity,
                stroke,
                stroke_opacity,
                line_width,
                dash,
                clip,
            } => {
                if fill.is_none() && stroke.is_none() {
                    continue;
                }
                out.extend_from_slice(b"q\n");
                if let Some(clip_cmds) = clip {
                    emit_path_cmds(&mut out, clip_cmds);
                    out.extend_from_slice(b"W n\n");
                }
                if let Some(fill) = fill {
                    write_opacity(&mut out, *fill_opacity);
                    let _ = writeln!(out, "{} rg", rg(*fill));
                    emit_path_cmds(&mut out, commands);
                    out.extend_from_slice(b"f\n");
                }
                if let Some(stroke) = stroke {
                    write_opacity(&mut out, *stroke_opacity);
                    let _ = writeln!(out, "{:.2} w\n{} RG\n1 J 1 j", line_width, rg(*stroke));
                    if let Some((on, off)) = dash {
                        let _ = writeln!(out, "[{on:.2} {off:.2}] 0 d");
                    }
                    emit_path_cmds(&mut out, commands);
                    out.extend_from_slice(b"S\n");
                }
                out.extend_from_slice(b"Q\n");
            }
        }
    }
    out
}

fn emit_path_cmds_h(out: &mut Vec<u8>, commands: &[PathCmd], page_h: f32) {
    for cmd in commands {
        match cmd {
            PathCmd::Move(x, y) => {
                let _ = writeln!(out, "{:.2} {:.2} m", x, page_h - *y);
            }
            PathCmd::Line(x, y) => {
                let _ = writeln!(out, "{:.2} {:.2} l", x, page_h - *y);
            }
            PathCmd::Curve(x1, y1, x2, y2, x3, y3) => {
                let _ = writeln!(
                    out,
                    "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
                    x1,
                    page_h - *y1,
                    x2,
                    page_h - *y2,
                    x3,
                    page_h - *y3
                );
            }
            PathCmd::Close => out.extend_from_slice(b"h\n"),
        }
    }
}

fn render_content_stream_sized(page: &Page, page_h: f32) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for op in &page.ops {
        match op {
            Op::Text {
                x,
                y_top,
                size,
                font,
                color,
                text,
            } => {
                let baseline = page_h - (*y_top + *size * 0.8);
                let escaped = escape_pdf_text(&win_ansi_bytes(text));
                out.extend_from_slice(b"BT\n");
                let _ = writeln!(out, "/{} {:.2} Tf", font.resource(), size);
                let _ = writeln!(out, "{} rg", rg(*color));
                let _ = writeln!(out, "1 0 0 1 {:.2} {:.2} Tm", x, baseline);
                out.push(b'(');
                out.extend_from_slice(&escaped);
                out.extend_from_slice(b") Tj\nET\n");
            }
            Op::Rect {
                x,
                y_top,
                w,
                h,
                fill,
                stroke,
                line_width,
            } => {
                let bottom = page_h - (*y_top + *h);
                if let Some(fill) = fill {
                    let _ = writeln!(out, "{} rg", rg(*fill));
                    let _ = writeln!(out, "{:.2} {:.2} {:.2} {:.2} re f", x, bottom, w, h);
                }
                if let Some(stroke) = stroke {
                    let _ = write!(
                        out,
                        "{:.2} w\n{} RG\n{:.2} {:.2} {:.2} {:.2} re S\n",
                        line_width,
                        rg(*stroke),
                        x,
                        bottom,
                        w,
                        h
                    );
                }
            }
            Op::Line {
                x1,
                y1_top,
                x2,
                y2_top,
                color,
                width,
            } => {
                let _ = write!(
                    out,
                    "{:.2} w\n{} RG\n{:.2} {:.2} m {:.2} {:.2} l S\n",
                    width,
                    rg(*color),
                    x1,
                    page_h - *y1_top,
                    x2,
                    page_h - *y2_top
                );
            }
            Op::Image {
                x,
                y_top,
                w,
                h,
                image,
                opacity,
            } => {
                let bottom = page_h - (*y_top + *h);
                out.extend_from_slice(b"q\n");
                write_opacity(&mut out, *opacity);
                let _ = write!(
                    out,
                    "{:.2} 0 0 {:.2} {:.2} {:.2} cm\n/Im{} Do\nQ\n",
                    w, h, x, bottom, image
                );
            }
            Op::Group { dx, ops } => {
                out.extend_from_slice(b"q\n");
                if dx.abs() > 0.001 {
                    let _ = writeln!(out, "1 0 0 1 {:.2} 0 cm", dx);
                }
                let inner = render_content_stream_sized(&Page { ops: ops.clone() }, page_h);
                out.extend_from_slice(&inner);
                out.extend_from_slice(b"Q\n");
            }
            Op::Path {
                commands,
                fill,
                fill_opacity,
                stroke,
                stroke_opacity,
                line_width,
                dash,
                clip,
            } => {
                if fill.is_none() && stroke.is_none() {
                    continue;
                }
                out.extend_from_slice(b"q\n");
                if let Some(clip_cmds) = clip {
                    emit_path_cmds_h(&mut out, clip_cmds, page_h);
                    out.extend_from_slice(b"W n\n");
                }
                if let Some(fill) = fill {
                    write_opacity(&mut out, *fill_opacity);
                    let _ = writeln!(out, "{} rg", rg(*fill));
                    emit_path_cmds_h(&mut out, commands, page_h);
                    out.extend_from_slice(b"f\n");
                }
                if let Some(stroke) = stroke {
                    write_opacity(&mut out, *stroke_opacity);
                    let _ = writeln!(out, "{:.2} w\n{} RG\n1 J 1 j", line_width, rg(*stroke));
                    if let Some((on, off)) = dash {
                        let _ = writeln!(out, "[{on:.2} {off:.2}] 0 d");
                    }
                    emit_path_cmds_h(&mut out, commands, page_h);
                    out.extend_from_slice(b"S\n");
                }
                out.extend_from_slice(b"Q\n");
            }
        }
    }
    out
}

/// Conta as páginas de um PDF gerado por este motor (procura objetos `/Type /Page`).
pub fn count_pdf_pages(bytes: &[u8]) -> i64 {
    let needle = b"/Type /Page ";
    let mut count = 0i64;
    let mut i = 0usize;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            count += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count.max(1)
}

/// Verifica se um texto (UTF-8) aparece no conteúdo textual do PDF (busca nos bytes WinAnsi).
pub fn pdf_contains_text(pdf: &[u8], text: &str) -> bool {
    let needle = win_ansi_bytes(text);
    !needle.is_empty() && pdf.windows(needle.len()).any(|w| w == needle.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_text_respecting_width_and_paragraphs() {
        let lines = wrap_text("Paciente com alergia a dipirona e derivados.", 11.0, false, 120.0);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| measure_text(l, 11.0, false) <= 120.0));
        let paragraphs = wrap_text("Primeiro\n\nSegundo", 11.0, false, 400.0);
        assert_eq!(paragraphs, vec!["Primeiro".to_string(), String::new(), "Segundo".to_string()]);
    }

    #[test]
    fn encodes_portuguese_accents_in_winansi() {
        assert_eq!(win_ansi_byte('ç'), 0xE7);
        assert_eq!(win_ansi_byte('ã'), 0xE3);
        assert_eq!(win_ansi_byte('É'), 0xC9);
        assert_eq!(win_ansi_byte('—'), 0x97);
        assert_eq!(win_ansi_bytes("Ação"), vec![b'A', 0xE7, 0xE3, b'o']);
    }

    #[test]
    fn sanitizes_symbols_ligatures_and_combining_marks_for_winansi() {
        assert_eq!(sanitize_text("pressão ≥ 120/80 e ≤ 90"), "pressão >= 120/80 e <= 90");
        assert_eq!(sanitize_text("A → B ← C ↔ D"), "A -> B <- C <-> D");
        assert_eq!(sanitize_text("≠ ≈ ⇒"), "!= ~= =>");
        assert_eq!(sanitize_text("✓ ✓ ✗ ● ○"), "[ok] [ok] [x] • o");
        assert_eq!(sanitize_text("ﬁcha ﬂuido ﬃ ﬄ"), "ficha fluido ffi ffl");
        assert_eq!(sanitize_text("e\u{0301} a\u{0303}"), "e a");
        assert_eq!(sanitize_text("texto\u{00A0}com\u{200B}zero\u{0007}"), "texto comzero ");
        assert_eq!(sanitize_text("Łódź ș ț"), "Lódz s t");
        for sample in ["≥", "✓", "ﬁ", "Ł", "ș"] {
            assert!(!win_ansi_bytes(sample).contains(&b'?'), "não deve degradar para ?: {sample}");
        }
        assert_eq!(measure_text("≥", 12.0, false), measure_text(">=", 12.0, false));
    }

    #[test]
    fn wrap_text_preserves_indentation_multiple_spaces_and_breaks_long_words() {
        let preserved = wrap_text("   1) Usar  fio   de sutura", 10.5, false, 400.0);
        assert_eq!(preserved, vec!["   1) Usar  fio   de sutura".to_string()]);
        let wrapped = wrap_text("   1) Paciente com alergia a dipirona e derivados.", 10.5, false, 130.0);
        assert!(wrapped.len() > 1);
        assert!(wrapped[0].starts_with("   1) "));
        assert!(wrapped.iter().all(|l| measure_text(l, 10.5, false) <= 130.0));
        let long_word = "a".repeat(80);
        let broken = wrap_text(&long_word, 10.5, false, 60.0);
        assert!(broken.len() > 1);
        assert_eq!(broken.concat(), long_word);
        assert!(broken.iter().all(|l| measure_text(l, 10.5, false) <= 60.0));
        let many = "palavra ".repeat(40);
        let lines = wrap_text(&many, 11.0, false, 100.0);
        assert!(lines.iter().all(|l| measure_text(l, 11.0, false) <= 100.0));
    }

    #[test]
    fn builds_valid_multipage_pdf_with_text_and_footer() {
        let header = PdfHeader {
            clinic_name: "Clínica Sorriso".into(),
            subtitle: "CNPJ 12.345.678/0001-99 · (11) 3456-7890".into(),
            accent: [37, 99, 235],
            title: "Receituário".into(),
        };
        let footer = PdfFooter {
            note: "Rodapé da clínica".into(), review_notice: "Modelo sujeito a revisão profissional.".into(), rubrica: String::new(),
        };
        let mut pdf = PdfBuilder::new(header, footer);
        pdf.title("Receituário");
        pdf.paragraph("Paciente: Maria da Silva Santos — Alergia: Dipirona", 11.0, false);
        pdf.callout("ALERTA DE ALERGIA", "Dipirona e derivados", CalloutTone::Danger);
        for i in 0..80 {
            pdf.paragraph(&format!("Linha de conteúdo número {i} para forçar a quebra automática de páginas do documento."), 10.5, false);
        }
        let bytes = pdf.finish();
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("startxref"));
        assert!(text.contains("/Type /Pages"));
        assert!(pdf_contains_text(&bytes, "Página 1 de"));
        assert!(pdf_contains_text(&bytes, "Maria da Silva"));
        assert!(pdf_contains_text(&bytes, "ALERTA DE ALERGIA"));
        assert!(count_pdf_pages(&bytes) > 1);
        // Referência cruzada final aponta para a tabela xref.
        let startxref_pos = text.rfind("startxref").unwrap();
        let offset: usize = text[startxref_pos + 9..]
            .trim_start()
            .lines()
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(bytes[offset..].starts_with(b"xref"));
    }

    #[test]
    fn embeds_png_signature_image() {
        // PNG 1x1 RGB gerado manualmente (CRC via flate2 não é necessário: usamos png encoder do crate).
        let mut png_bytes: Vec<u8> = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[0, 0, 0, 255, 0, 0, 0, 0]).unwrap();
        }
        let image = decode_png(&png_bytes).unwrap();
        assert_eq!(image.width, 2);
        assert_eq!(image.height, 1);
        // A preservação do canal alfa mantém o RGB original e expõe a máscara em `alpha`.
        assert_eq!(image.rgb, vec![0, 0, 0, 0, 0, 0]);
        assert_eq!(image.alpha, Some(vec![255, 0]));
        let header = PdfHeader {
            clinic_name: "Clínica".into(),
            subtitle: String::new(),
            accent: [16, 185, 129],
            title: "Termo".into(),
        };
        let footer = PdfFooter {
            note: String::new(), review_notice: "Revisão profissional.".into(), rubrica: String::new(),
        };
        let mut pdf = PdfBuilder::new(header, footer);
        pdf.title("Termo");
        pdf.signature(&PdfSigner {
            name: "Dra. Ana Souza".into(),
            cro: "CRO-SP 12345".into(),
            mode: "SCREEN".into(),
            signed_at: "30/12/2026 18:00".into(),
            signature: Some(image),
        });
        let bytes = pdf.finish();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Subtype /Image"));
        assert!(text.contains("/Filter /FlateDecode"));
        assert!(pdf_contains_text(&bytes, "Assinado eletronicamente em 30/12/2026 18:00"));
    }

    #[test]
    fn rejects_invalid_png_data_url() {
        assert!(decode_png_data_url("data:image/jpeg;base64,AAAA").is_err());
        assert!(decode_png_data_url("data:image/png;base64,bm90IGEgcG5n").is_err());
    }

    #[test]
    fn color_helper_formats_rgb() {
        assert_eq!(rg([255, 0, 128]), "1.000 0.000 0.502");
    }
}
