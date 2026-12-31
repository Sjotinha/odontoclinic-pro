//! Validação de cores hexadecimais e contraste WCAG (usada na paleta personalizada).

use crate::error::{AppError, AppResult};

/// Valida e normaliza uma cor `#RRGGBB` (sempre maiúscula, com `#`).
pub fn normalize_hex_color(raw: &str) -> AppResult<String> {
    let s = raw.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::validation("Cor inválida: use o formato hexadecimal #RRGGBB"));
    }
    Ok(format!("#{}", hex.to_uppercase()))
}

pub fn hex_to_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

fn channel_linear(v: u8) -> f64 {
    let c = f64::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminância relativa WCAG 2.x (0 = preto, 1 = branco).
pub fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    0.2126 * channel_linear(rgb.0) + 0.7152 * channel_linear(rgb.1) + 0.0722 * channel_linear(rgb.2)
}

/// Razão de contraste WCAG entre duas cores (1.0 a 21.0).
pub fn contrast_ratio(hex_a: &str, hex_b: &str) -> Option<f64> {
    let la = relative_luminance(hex_to_rgb(hex_a)?);
    let lb = relative_luminance(hex_to_rgb(hex_b)?);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    Some((hi + 0.05) / (lo + 0.05))
}

/// Exige contraste mínimo (WCAG AA para texto normal = 4.5:1) entre `fg` e `bg`.
pub fn ensure_contrast(fg: &str, bg: &str, min_ratio: f64, label: &str) -> AppResult<f64> {
    let ratio = contrast_ratio(fg, bg).ok_or_else(|| AppError::validation("Cor hexadecimal inválida"))?;
    if ratio + 1e-9 < min_ratio {
        return Err(AppError::validation(format!(
            "{label} tem contraste insuficiente com {} (razão {:.2}:1; mínimo {:.1}:1 pelo WCAG AA)",
            bg.to_uppercase(),
            ratio,
            min_ratio
        )));
    }
    Ok(ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_normalization() {
        assert_eq!(normalize_hex_color(" #2563eb ").unwrap(), "#2563EB");
        assert_eq!(normalize_hex_color("0d9488").unwrap(), "#0D9488");
        assert!(normalize_hex_color("#12345").is_err());
        assert!(normalize_hex_color("#GGGGGG").is_err());
        assert!(normalize_hex_color("azul").is_err());
    }

    #[test]
    fn contrast_extremes_and_aa() {
        assert!((contrast_ratio("#000000", "#FFFFFF").unwrap() - 21.0).abs() < 0.01);
        assert!((contrast_ratio("#FFFFFF", "#FFFFFF").unwrap() - 1.0).abs() < 0.001);
        let blue = contrast_ratio("#2563EB", "#FFFFFF").unwrap();
        assert!(blue > 4.5 && blue < 6.0, "azul clínico deve passar AA em branco (obtido {blue})");
        assert!(contrast_ratio("#FDE68A", "#FFFFFF").unwrap() < 4.5);
        assert!(ensure_contrast("#2563EB", "#FFFFFF", 4.5, "Cor primária").is_ok());
        let err = ensure_contrast("#FDE68A", "#FFFFFF", 4.5, "Cor primária").unwrap_err();
        assert!(err.message.contains("contraste insuficiente"));
    }
}
