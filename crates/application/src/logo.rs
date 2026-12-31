//! Upload seguro de logos (Lote 9): validação de MIME + magic bytes, sanitização de SVG
//! (remove scripts/eventos/URLs externas) e rasterização offline com `resvg`/`image` para
//! gerar imagens RGB (+ alfa) usadas no PDF e na prévia do editor.

use crate::pdf::PdfImage;
use odontoclinic_shared::document_art::ART_LOGO_MAX_BYTES;
use odontoclinic_shared::error::{AppError, AppResult};

pub const LOGO_MAX_DIMENSION: u32 = 4000;
pub const LOGO_MAX_PIXELS: u64 = 16_000_000;

#[derive(Debug, Clone)]
pub struct PreparedLogo {
    pub mime_type: String,
    pub extension: &'static str,
    /// Bytes a persistir (SVG já sanitizado; raster original).
    pub stored_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub image: PdfImage,
}

fn reject(msg: &str) -> AppError {
    AppError::validation(msg)
}

/// Valida e prepara um logo enviado pelo usuário.
/// `declared_mime` deve ser um dos MIME permitidos e corresponder ao conteúdo real.
pub fn prepare_logo(file_name: &str, declared_mime: &str, bytes: &[u8]) -> AppResult<PreparedLogo> {
    if bytes.is_empty() {
        return Err(reject("O arquivo de logo está vazio."));
    }
    if bytes.len() > ART_LOGO_MAX_BYTES {
        return Err(reject("O logo deve ter no máximo 5 MB."));
    }
    let mime = declared_mime.trim().to_lowercase();
    let ext_name = file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let mime_ok = matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp" | "image/svg+xml");
    if !mime_ok {
        return Err(reject("Formato de logo não permitido (use PNG, JPG, WebP ou SVG)."));
    }
    let detected = detect_mime(bytes);
    if detected != mime {
        return Err(reject(
            "O conteúdo do arquivo não corresponde ao tipo informado (PNG, JPG, WebP ou SVG).",
        ));
    }
    // Extensão do arquivo armazenado é derivada do conteúdo, não do nome original.
    let _ = ext_name;
    match mime.as_str() {
        "image/svg+xml" => {
            let (sanitized, w, h) = sanitize_svg(bytes)?;
            let image = rasterize_svg(&sanitized, 1024)?;
            Ok(PreparedLogo {
                mime_type: mime,
                extension: "svg",
                stored_bytes: sanitized,
                width: w,
                height: h,
                image,
            })
        }
        "image/png" => {
            let image = decode_png_logo(bytes)?;
            let (w, h) = (image.width, image.height);
            Ok(PreparedLogo {
                mime_type: mime,
                extension: "png",
                stored_bytes: bytes.to_vec(),
                width: w,
                height: h,
                image,
            })
        }
        "image/jpeg" => build_raster(mime, "jpg", bytes),
        _ => build_raster(mime, "webp", bytes),
    }
}

fn build_raster(mime: String, extension: &'static str, bytes: &[u8]) -> AppResult<PreparedLogo> {
    let img = image::load_from_memory(bytes).map_err(|_| reject("Não foi possível decodificar o logo."))?;
    let (w, h) = (img.width(), img.height());
    check_dimensions(w, h)?;
    let rgba = img.to_rgba8();
    let image = rgba_to_pdf_image(w, h, rgba.as_raw())?;
    Ok(PreparedLogo {
        mime_type: mime,
        extension,
        stored_bytes: bytes.to_vec(),
        width: w,
        height: h,
        image,
    })
}

fn check_dimensions(w: u32, h: u32) -> AppResult<()> {
    if w == 0 || h == 0 {
        return Err(reject("Dimensões do logo inválidas."));
    }
    if w > LOGO_MAX_DIMENSION || h > LOGO_MAX_DIMENSION || (w as u64) * (h as u64) > LOGO_MAX_PIXELS {
        return Err(reject("O logo excede o tamanho máximo permitido (4000 px ou 16 megapixels)."));
    }
    Ok(())
}

fn decode_png_logo(bytes: &[u8]) -> AppResult<PdfImage> {
    let image = crate::pdf::decode_png(bytes).map_err(|_| reject("Não foi possível decodificar o PNG do logo."))?;
    check_dimensions(image.width, image.height)?;
    Ok(image)
}

fn detect_mime(bytes: &[u8]) -> &'static str {
    if bytes.len() >= 8 && bytes[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return "image/png";
    }
    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return "image/jpeg";
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "image/webp";
    }
    // SVG: texto UTF-8 com raiz <svg (eventual BOM, declaração XML, comentários ou DOCTYPE).
    let text = strip_bom(bytes);
    if let Ok(s) = std::str::from_utf8(text) {
        let trimmed = s.trim_start();
        if trimmed.starts_with('<') {
            let head: String = trimmed.chars().take(4096).collect::<String>().to_lowercase();
            if head.contains("<svg") && !head.contains("<!entity") {
                return "image/svg+xml";
            }
        }
    }
    "application/octet-stream"
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    if bytes.len() >= 3 && bytes[..3] == [0xEF, 0xBB, 0xBF] {
        &bytes[3..]
    } else {
        bytes
    }
}

fn rgba_to_pdf_image(w: u32, h: u32, rgba: &[u8]) -> AppResult<PdfImage> {
    let pixels = (w as usize) * (h as usize);
    if rgba.len() < pixels * 4 {
        return Err(reject("Imagem de logo truncada."));
    }
    let mut rgb = Vec::with_capacity(pixels * 3);
    let mut alpha = Vec::with_capacity(pixels);
    let mut has_alpha = false;
    for px in rgba.chunks_exact(4).take(pixels) {
        rgb.extend_from_slice(&px[..3]);
        alpha.push(px[3]);
        if px[3] != 255 {
            has_alpha = true;
        }
    }
    Ok(PdfImage {
        width: w,
        height: h,
        rgb,
        alpha: if has_alpha { Some(alpha) } else { None },
    })
}

/// Rasteriza pixels RGBA **premultiplicados** (formato do tiny-skia) para `PdfImage`.
fn premultiplied_rgba_to_pdf_image(w: u32, h: u32, data: &[u8]) -> AppResult<PdfImage> {
    let pixels = (w as usize) * (h as usize);
    if data.len() < pixels * 4 {
        return Err(reject("SVG inválido."));
    }
    let mut rgba = Vec::with_capacity(pixels * 4);
    let mut has_alpha = false;
    for px in data.chunks_exact(4).take(pixels) {
        let a = px[3] as u32;
        if a == 255 {
            rgba.extend_from_slice(px);
        } else if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
            has_alpha = true;
        } else {
            let un = |c: u8| ((c as u32 * 255 + a / 2) / a).min(255) as u8;
            rgba.extend_from_slice(&[un(px[0]), un(px[1]), un(px[2]), px[3]]);
            has_alpha = true;
        }
    }
    let _ = has_alpha;
    rgba_to_pdf_image(w, h, &rgba)
}

// ---------------------------------------------------------------------------
// SVG: sanitização + rasterização
// ---------------------------------------------------------------------------

const BLOCKED_ELEMENTS: [&str; 12] = [
    "script",
    "foreignobject",
    "iframe",
    "object",
    "embed",
    "audio",
    "video",
    "canvas",
    "handler",
    "listener",
    "set",
    "animate",
];

fn style_is_dangerous(style: &str) -> bool {
    let lower = style.to_lowercase();
    lower.contains("javascript:")
        || lower.contains("expression(")
        || lower.contains("@import")
        || lower.contains("behavior:")
        || lower.contains("-moz-binding")
        || (lower.contains("url(")
            && (lower.contains("http://") || lower.contains("https://") || lower.contains("//")))
}

fn href_is_external(value: &str) -> bool {
    let v = value.trim().to_lowercase();
    v.starts_with("http://")
        || v.starts_with("https://")
        || v.starts_with("//")
        || v.starts_with("javascript:")
        || v.starts_with("data:")
        || v.starts_with("file:")
}

fn value_is_dangerous(value: &str) -> bool {
    let lower = value.to_lowercase();
    lower.contains("javascript:")
        || lower.contains("vbscript:")
        || (lower.contains("http://") || lower.contains("https://"))
            && (lower.contains("url(") || lower.contains("@import"))
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn write_sanitized(node: roxmltree::Node<'_, '_>, out: &mut String, is_root: bool) {
    if node.is_text() {
        if let Some(t) = node.text() {
            out.push_str(&escape_xml(t));
        }
        return;
    }
    if !node.is_element() {
        return;
    }
    let name = node.tag_name().name();
    let lower = name.to_lowercase();
    if BLOCKED_ELEMENTS.contains(&lower.as_str()) {
        return;
    }
    if lower == "style" {
        // Mantém apenas CSS sem importações/URLs externas e sem scripts.
        let css: String = node.descendants().filter_map(|n| n.text()).collect::<String>();
        if !style_is_dangerous(&css) && !css.to_lowercase().contains("http") {
            out.push_str("<style>");
            out.push_str(&escape_xml(&css));
            out.push_str("</style>");
        }
        return;
    }
    out.push('<');
    out.push_str(name);
    if is_root {
        out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    for attr in node.attributes() {
        let an = attr.name();
        let anl = an.to_lowercase();
        if anl == "xmlns" || anl.starts_with("xmlns:") {
            continue;
        }
        if anl.starts_with("on") || anl == "src" || anl == "action" || anl == "formaction" {
            continue;
        }
        let val = attr.value();
        let is_href = anl == "href" || anl.ends_with(":href") || anl == "xlink:href";
        if is_href && href_is_external(val) {
            continue;
        }
        if anl == "style" && style_is_dangerous(val) {
            continue;
        }
        if value_is_dangerous(val) {
            continue;
        }
        // Remove URLs externas em qualquer atributo de referência (fill, filter, clip-path etc.).
        let vl = val.to_lowercase();
        if (vl.contains("http://") || vl.contains("https://")) && !anl.starts_with("xmlns") {
            continue;
        }
        out.push(' ');
        out.push_str(an);
        out.push_str("=\"");
        out.push_str(&escape_xml(val));
        out.push('"');
    }
    let children: Vec<_> = node.children().collect();
    if children.is_empty() {
        out.push_str("/>");
        return;
    }
    out.push('>');
    for child in children {
        write_sanitized(child, out, false);
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}

fn parse_svg_dimension(raw: &str) -> Option<f32> {
    let s = raw.trim().trim_end_matches("px").trim();
    s.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

fn parse_viewbox(raw: &str) -> Option<(f32, f32)> {
    let parts: Vec<f32> = raw
        .split([' ', ',', '\t', '\n'])
        .filter(|p| !p.trim().is_empty())
        .filter_map(|p| p.parse::<f32>().ok())
        .collect();
    if parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0 {
        Some((parts[2], parts[3]))
    } else {
        None
    }
}

/// Sanitiza o SVG e devolve `(bytes_sanitizados, largura, altura)`.
pub fn sanitize_svg(bytes: &[u8]) -> AppResult<(Vec<u8>, u32, u32)> {
    let text = std::str::from_utf8(strip_bom(bytes)).map_err(|_| reject("Arquivo SVG inválido."))?;
    if text.to_lowercase().contains("<!entity") {
        return Err(reject("SVG com entidades XML não é permitido."));
    }
    if text.len() > ART_LOGO_MAX_BYTES * 4 {
        return Err(reject("SVG grande demais."));
    }
    let doc = roxmltree::Document::parse(text).map_err(|_| reject("Não foi possível ler o SVG enviado."))?;
    let root = doc.root_element();
    if root.tag_name().name().to_lowercase() != "svg" {
        return Err(reject("O arquivo SVG não possui elemento <svg> na raiz."));
    }
    let vb = root.attribute("viewBox").and_then(parse_viewbox);
    let w_attr = root.attribute("width").and_then(parse_svg_dimension);
    let h_attr = root.attribute("height").and_then(parse_svg_dimension);
    let (w, h) = match (vb, w_attr, h_attr) {
        (Some((vw, vh)), _, _) => (vw, vh),
        (None, Some(w), Some(h)) => (w, h),
        (None, Some(w), None) => (w, w),
        (None, None, Some(h)) => (h, h),
        _ => (256.0, 256.0),
    };
    let width = w.round().clamp(1.0, LOGO_MAX_DIMENSION as f32) as u32;
    let height = h.round().clamp(1.0, LOGO_MAX_DIMENSION as f32) as u32;
    if (width as u64) * (height as u64) > LOGO_MAX_PIXELS {
        return Err(reject("As dimensões do SVG excedem o limite permitido."));
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    write_sanitized(root, &mut out, true);
    Ok((out.into_bytes(), width, height))
}

/// Rasteriza um SVG sanitizado com `resvg` (100% offline).
pub fn rasterize_svg(svg_bytes: &[u8], max_dim: u32) -> AppResult<PdfImage> {
    let svg_str = std::str::from_utf8(svg_bytes).map_err(|_| reject("SVG inválido."))?;
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(svg_str, &opt).map_err(|_| reject("Não foi possível interpretar o SVG do logo."))?;
    let size = tree.size();
    let (sw, sh) = (size.width(), size.height());
    if !sw.is_finite() || !sh.is_finite() || sw <= 0.0 || sh <= 0.0 {
        return Err(reject("SVG com dimensões inválidas."));
    }
    let scale = (max_dim as f32 / sw.max(sh)).clamp(0.01, 1.0);
    let pw = (sw * scale).round().clamp(1.0, 4096.0) as u32;
    let ph = (sh * scale).round().clamp(1.0, 4096.0) as u32;
    if (pw as u64) * (ph as u64) > LOGO_MAX_PIXELS {
        return Err(reject("SVG grande demais para renderização."));
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph).ok_or_else(|| reject("Falha ao alocar imagem do logo."))?;
    let sx = pw as f32 / sw;
    let sy = ph as f32 / sh;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    premultiplied_rgba_to_pdf_image(pw, ph, pixmap.data())
}

/// Decodifica um asset já armazenado (validado no upload) em `PdfImage`.
pub fn decode_stored_logo(mime_type: &str, bytes: &[u8]) -> AppResult<PdfImage> {
    match mime_type {
        "image/svg+xml" => rasterize_svg(bytes, 1024),
        "image/png" => decode_png_logo(bytes),
        "image/jpeg" | "image/webp" => {
            let img = image::load_from_memory(bytes).map_err(|_| reject("Não foi possível decodificar o logo armazenado."))?;
            let (w, h) = (img.width(), img.height());
            check_dimensions(w, h)?;
            let rgba = img.to_rgba8();
            rgba_to_pdf_image(w, h, rgba.as_raw())
        }
        _ => Err(reject("Tipo de logo armazenado inválido.")),
    }
}

/// Gera uma versão em tons de cinza (usada como marca d'água quando não há logo alternativo).
pub fn grayscale_image(image: &PdfImage) -> PdfImage {
    let mut rgb = Vec::with_capacity(image.rgb.len());
    for px in image.rgb.chunks_exact(3) {
        let g = ((px[0] as u32 * 299 + px[1] as u32 * 587 + px[2] as u32 * 114) / 1000).min(255) as u8;
        rgb.extend_from_slice(&[g, g, g]);
    }
    PdfImage {
        width: image.width,
        height: image.height,
        rgb,
        alpha: image.alpha.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_mismatched_mime_and_magic() {
        let png = b"\x89PNG\r\n\x1a\nresto";
        assert!(prepare_logo("a.png", "image/jpeg", png).is_err());
        assert!(prepare_logo("a.gif", "image/gif", b"GIF89a").is_err());
        assert!(prepare_logo("a.png", "image/png", b"nao e png").is_err());
    }

    #[test]
    fn sanitizes_malicious_svg() {
        let svg = br##"<?xml version="1.0"?>
        <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 100 60" onload="alert(1)">
          <script>alert('xss')</script>
          <foreignObject width="10" height="10"><body xmlns="http://www.w3.org/1999/xhtml">x</body></foreignObject>
          <a xlink:href="https://evil.example/x" onclick="steal()"><rect width="10" height="10" fill="#0F5257"/></a>
          <image href="http://evil.example/pixel.png" width="5" height="5"/>
          <use href="javascript:alert(1)"/>
          <rect width="20" height="20" style="fill:url(https://evil.example/a.svg)" />
          <circle cx="50" cy="30" r="20" fill="#123456"/>
        </svg>"##;
        let (clean, w, h) = sanitize_svg(svg).unwrap();
        assert_eq!((w, h), (100, 60));
        let text = String::from_utf8(clean).unwrap();
        let lower = text.to_lowercase();
        assert!(!lower.contains("<script"));
        assert!(!lower.contains("foreignobject"));
        assert!(!lower.contains("onload"));
        assert!(!lower.contains("onclick"));
        assert!(!lower.contains("javascript:"));
        assert!(!lower.contains("https://"));
        assert!(!lower.contains("http://evil"));
        assert!(lower.contains("circle"));
        assert!(lower.contains("#123456"));
    }

    #[test]
    fn rasterizes_sanitized_svg_to_pdf_image() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="40" height="20" fill="#0F5257"/></svg>"##;
        let (clean, w, h) = sanitize_svg(svg).unwrap();
        assert_eq!((w, h), (40, 20));
        let img = rasterize_svg(&clean, 512).unwrap();
        assert_eq!((img.width, img.height), (40, 20));
        assert_eq!(img.rgb.len(), 40 * 20 * 3);
        let grey = grayscale_image(&img);
        assert_eq!(grey.rgb.len(), img.rgb.len());
    }
}
