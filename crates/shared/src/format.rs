use crate::error::{AppError, AppResult};

/// Formata centavos como moeda brasileira: `R$ 1.234,56` (inclui sinal negativo quando houver).
pub fn format_brl(cents: i64) -> String {
    let negative = cents < 0;
    let abs = (cents as i128).abs();
    let reais = abs / 100;
    let centavos = abs % 100;

    let digits = reais.to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }

    format!("{}R$ {},{:02}", if negative { "-" } else { "" }, grouped, centavos)
}

/// Converte um valor digitado em pt-BR (ou decimal simples) para centavos, sem ponto flutuante.
/// Aceita: `1.234,56`, `1234,56`, `R$ 1.234,56`, `1234.56`, `1234`, `-10,00`.
pub fn parse_brl_to_cents(input: &str) -> AppResult<i64> {
    let mut s: String = input.trim().replace("R$", "").replace([' ', '\u{a0}'], "");
    if s.is_empty() {
        return Err(AppError::validation("Valor monetário vazio"));
    }

    let mut negative = false;
    if let Some(rest) = s.strip_prefix('-') {
        negative = true;
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.to_string();
    }

    let (int_part, frac_part) = if s.contains(',') {
        // Formato brasileiro: ponto é separador de milhar, vírgula é decimal.
        let mut parts = s.split(',');
        let int_raw = parts.next().unwrap_or("");
        let frac_raw = parts.next().unwrap_or("");
        if parts.next().is_some() {
            return Err(AppError::validation("Valor monetário inválido"));
        }
        let int_clean: String = int_raw.chars().filter(|c| *c != '.').collect();
        (int_clean, frac_raw.to_string())
    } else if s.matches('.').count() == 1 && s.split('.').nth(1).map(|f| f.len() == 2).unwrap_or(false) {
        // Formato decimal simples: 1234.56
        let mut parts = s.split('.');
        (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string())
    } else {
        // Inteiro (com ou sem separadores de milhar): 1.234 => 1234
        (s.chars().filter(|c| *c != '.').collect(), String::new())
    };

    if int_part.is_empty() && frac_part.is_empty() {
        return Err(AppError::validation("Valor monetário inválido"));
    }
    if !int_part.chars().all(|c| c.is_ascii_digit()) || !frac_part.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::validation("Valor monetário inválido"));
    }
    if frac_part.len() > 2 {
        return Err(AppError::validation("Use no máximo duas casas decimais"));
    }

    let reais: i128 = if int_part.is_empty() {
        0
    } else {
        int_part.parse::<i128>().map_err(|_| AppError::validation("Valor monetário muito grande"))?
    };
    let frac_padded = format!("{:0<2}", frac_part);
    let centavos: i128 = frac_padded.parse::<i128>().map_err(|_| AppError::validation("Valor monetário inválido"))?;
    let total = reais
        .checked_mul(100)
        .and_then(|v| v.checked_add(centavos))
        .ok_or_else(|| AppError::validation("Valor monetário muito grande"))?;
    let signed = if negative { -total } else { total };
    i64::try_from(signed).map_err(|_| AppError::validation("Valor monetário fora do intervalo permitido"))
}

/// Remove tudo que não é dígito.
pub fn only_digits(input: &str) -> String {
    input.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Formata CPF (11 dígitos) ou devolve o valor original se não tiver 11 dígitos.
pub fn format_cpf(cpf: &str) -> String {
    let d = only_digits(cpf);
    if d.len() != 11 {
        return cpf.to_string();
    }
    format!("{}.{}.{}-{}", &d[0..3], &d[3..6], &d[6..9], &d[9..11])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_brl() {
        assert_eq!(format_brl(0), "R$ 0,00");
        assert_eq!(format_brl(5), "R$ 0,05");
        assert_eq!(format_brl(123456), "R$ 1.234,56");
        assert_eq!(format_brl(123456789), "R$ 1.234.567,89");
        assert_eq!(format_brl(-1990), "-R$ 19,90");
    }

    #[test]
    fn parses_brl_inputs() {
        assert_eq!(parse_brl_to_cents("1.234,56").unwrap(), 123456);
        assert_eq!(parse_brl_to_cents("R$ 1.234,56").unwrap(), 123456);
        assert_eq!(parse_brl_to_cents("1234,5").unwrap(), 123450);
        assert_eq!(parse_brl_to_cents("1234.56").unwrap(), 123456);
        assert_eq!(parse_brl_to_cents("1234").unwrap(), 123400);
        assert_eq!(parse_brl_to_cents("-10,00").unwrap(), -1000);
        assert!(parse_brl_to_cents("abc").is_err());
        assert!(parse_brl_to_cents("1,234").is_err());
        assert!(parse_brl_to_cents("").is_err());
    }

    #[test]
    fn formats_cpf() {
        assert_eq!(format_cpf("12345678909"), "123.456.789-09");
        assert_eq!(format_cpf("123"), "123");
    }
}
