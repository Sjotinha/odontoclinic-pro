//! Helpers compartilhados pelos casos de uso do prontuário (Fase 4).

use odontoclinic_domain::money::{compute_discount, DiscountKind, Money};
use odontoclinic_shared::dto::BUDGET_MAX_DISCOUNT_CENTS;
use odontoclinic_shared::error::{AppError, AppResult};
use uuid::Uuid;

pub(crate) fn parse_uuid(raw: &str, label: &str) -> AppResult<Uuid> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::validation(format!("{label} inválido")))
}

pub(crate) fn opt_uuid(raw: &Option<String>, label: &str) -> AppResult<Option<Uuid>> {
    match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(value) => Ok(Some(parse_uuid(value, label)?)),
        None => Ok(None),
    }
}

pub(crate) fn required_text(raw: &str, label: &str, max: usize) -> AppResult<String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(AppError::validation(format!("{label} é obrigatório")));
    }
    if t.chars().count() > max {
        return Err(AppError::validation(format!(
            "{label} deve ter no máximo {max} caracteres"
        )));
    }
    Ok(t.to_string())
}

pub(crate) fn opt_text(raw: &str, label: &str, max: usize) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        Ok(None)
    } else if t.chars().count() > max {
        Err(AppError::validation(format!(
            "{label} deve ter no máximo {max} caracteres"
        )))
    } else {
        Ok(Some(t.to_string()))
    }
}

/// Valida a pressão arterial no formato `sistólica/diastólica` (com `mmHg` opcional)
/// e faixa fisiológica plausível. Vazio é permitido (campo opcional).
pub(crate) fn validate_blood_pressure(raw: &str) -> AppResult<Option<String>> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().count() > 40 {
        return Err(AppError::validation("Pressão arterial deve ter no máximo 40 caracteres"));
    }
    let compact: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase();
    let core = compact.strip_suffix("mmhg").unwrap_or(&compact);
    let mut parts = core.split('/');
    let (Some(sys_raw), Some(dia_raw), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(AppError::validation(
            "Pressão arterial inválida. Use o formato sistólica/diastólica, ex.: 120/80 mmHg",
        ));
    };
    let parse = |s: &str| -> AppResult<i32> {
        if s.is_empty() || s.len() > 3 || !s.chars().all(|c| c.is_ascii_digit()) {
            return Err(AppError::validation(
                "Pressão arterial inválida. Use o formato sistólica/diastólica, ex.: 120/80 mmHg",
            ));
        }
        s.parse::<i32>().map_err(|_| AppError::validation("Pressão arterial inválida"))
    };
    let sys = parse(sys_raw)?;
    let dia = parse(dia_raw)?;
    if !(60..=260).contains(&sys) || !(30..=160).contains(&dia) || sys <= dia {
        return Err(AppError::validation(
            "Pressão arterial fora da faixa plausível (sistólica 60-260, diastólica 30-160, sistólica maior que diastólica)",
        ));
    }
    Ok(Some(text.to_string()))
}

/// Valida a frequência cardíaca (bpm) opcional: inteiro entre 20 e 260.
pub(crate) fn validate_heart_rate(raw: Option<i64>) -> AppResult<Option<i64>> {
    match raw {
        None => Ok(None),
        Some(hr) if (20..=260).contains(&hr) => Ok(Some(hr)),
        Some(_) => Err(AppError::validation(
            "Frequência cardíaca deve estar entre 20 e 260 bpm",
        )),
    }
}

pub(crate) fn normalize_discount_kind(raw: &Option<String>, value: i64) -> AppResult<Option<String>> {
    let kind = raw
        .as_deref()
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());
    if value < 0 {
        return Err(AppError::validation("Desconto não pode ser negativo"));
    }
    match kind {
        None => {
            if value != 0 {
                return Err(AppError::validation(
                    "Informe o tipo de desconto (valor fixo ou percentual)",
                ));
            }
            Ok(None)
        }
        Some(k) if k == "FIXED" => {
            if value > BUDGET_MAX_DISCOUNT_CENTS {
                return Err(AppError::validation("Desconto acima do limite permitido"));
            }
            Ok(if value == 0 { None } else { Some(k) })
        }
        Some(k) if k == "PERCENT" => {
            if value > 10_000 {
                return Err(AppError::validation("Percentual de desconto deve estar entre 0% e 100%"));
            }
            Ok(if value == 0 { None } else { Some(k) })
        }
        Some(other) => Err(AppError::validation(format!(
            "Tipo de desconto inválido: {other} (use FIXED ou PERCENT)"
        ))),
    }
}

pub(crate) fn discount_kind(kind: &str) -> AppResult<DiscountKind> {
    match kind {
        "FIXED" => Ok(DiscountKind::Fixed),
        "PERCENT" => Ok(DiscountKind::Percent),
        other => Err(AppError::validation(format!("Tipo de desconto inválido: {other}"))),
    }
}

/// Calcula o desconto (em centavos) de um subtotal segundo tipo/valor normalizados.
pub(crate) fn compute_discount_cents(
    subtotal_cents: i64,
    kind: &Option<String>,
    value: i64,
) -> AppResult<i64> {
    match kind.as_deref() {
        None => Ok(0),
        Some(k) => {
            let dk = discount_kind(k)?;
            Ok(compute_discount(Money::from_cents(subtotal_cents), dk, value)?.cents())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_blood_pressure_formats_and_ranges() {
        assert_eq!(validate_blood_pressure("   ").unwrap(), None);
        assert_eq!(
            validate_blood_pressure(" 120/80 mmHg ").unwrap().as_deref(),
            Some("120/80 mmHg")
        );
        assert_eq!(validate_blood_pressure("130/85").unwrap().as_deref(), Some("130/85"));
        for invalid in ["120", "120/80/40", "abc/80", "50/30", "300/90", "120/120", "120/80 x"] {
            assert_eq!(
                validate_blood_pressure(invalid).unwrap_err().code,
                odontoclinic_shared::error::codes::VALIDATION,
                "{invalid} deveria ser inválida"
            );
        }
    }

    #[test]
    fn validates_heart_rate_optional_range() {
        assert_eq!(validate_heart_rate(None).unwrap(), None);
        assert_eq!(validate_heart_rate(Some(20)).unwrap(), Some(20));
        assert_eq!(validate_heart_rate(Some(72)).unwrap(), Some(72));
        assert_eq!(validate_heart_rate(Some(260)).unwrap(), Some(260));
        for invalid in [19, 0, -10, 261, 500] {
            assert_eq!(
                validate_heart_rate(Some(invalid)).unwrap_err().code,
                odontoclinic_shared::error::codes::VALIDATION,
                "{invalid} deveria ser inválida"
            );
        }
    }
}
