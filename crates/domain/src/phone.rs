//! Sanitização e validação de telefone brasileiro para WhatsApp.

use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::only_digits;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Telefone brasileiro normalizado no formato internacional sem símbolos: `55DDDNNNNNNNNN`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PhoneBr(String);

impl PhoneBr {
    /// Sanitiza um telefone brasileiro:
    /// - remove símbolos;
    /// - remove zeros à esquerda;
    /// - remove o código 55 se já presente;
    /// - valida DDD, comprimento (10 ou 11 dígitos) e nono dígito de celular;
    /// - prefixa 55.
    pub fn parse_whatsapp(raw: &str) -> AppResult<Self> {
        let mut digits = only_digits(raw);
        while digits.starts_with('0') {
            digits.remove(0);
        }
        if digits.is_empty() {
            return Err(AppError::validation("Telefone vazio"));
        }
        // Remove o código do país quando o número já veio completo (55 + DDD + 8/9 dígitos).
        if digits.starts_with("55") && (digits.len() == 12 || digits.len() == 13) {
            let without_cc = digits[2..].to_string();
            if valid_ddd(&without_cc[0..2]) {
                digits = without_cc;
            }
        }
        if digits.len() != 10 && digits.len() != 11 {
            return Err(AppError::validation(
                "Telefone deve ter DDD + 8 ou 9 dígitos (ex.: (11) 98765-4321)",
            ));
        }
        let ddd = &digits[0..2];
        if !valid_ddd(ddd) {
            return Err(AppError::validation("DDD inválido"));
        }
        let number = &digits[2..];
        let first = number.chars().next().unwrap_or('0');
        // 9 dígitos após o DDD = celular (precisa começar com 9); 8 dígitos = fixo (começa com 2 a 5).
        if number.len() == 9 {
            if !number.starts_with('9') {
                return Err(AppError::validation("Celular deve começar com 9 após o DDD"));
            }
        } else if !('2'..='5').contains(&first) {
            return Err(AppError::validation("Telefone fixo inválido (deve começar com 2 a 5 após o DDD)"));
        }
        Ok(PhoneBr(format!("55{digits}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Link para abrir o WhatsApp com mensagem codificada.
    pub fn whatsapp_url(&self, message: &str) -> String {
        format!("https://wa.me/{}?text={}", self.0, percent_encode(message))
    }
}

impl fmt::Display for PhoneBr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Codificação percentual compatível com links wa.me (UTF-8).
pub fn percent_encode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.as_bytes() {
        let b = *byte;
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn valid_ddd(ddd: &str) -> bool {
    let n: u32 = match ddd.parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    matches!(n,
        11..=19 | 21 | 22 | 24 | 27 | 28 | 31..=35 | 37 | 38 | 41..=49 | 51 | 53..=55 |
        61..=69 | 71 | 73 | 74 | 75 | 77 | 79 | 81..=85 | 86..=89 | 91..=99)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_mobile_with_mask() {
        let p = PhoneBr::parse_whatsapp("(11) 98765-4321").unwrap();
        assert_eq!(p.as_str(), "5511987654321");
    }

    #[test]
    fn strips_country_code_and_leading_zero() {
        assert_eq!(PhoneBr::parse_whatsapp("+55 11 98765-4321").unwrap().as_str(), "5511987654321");
        assert_eq!(PhoneBr::parse_whatsapp("011 98765-4321").unwrap().as_str(), "5511987654321");
        assert_eq!(PhoneBr::parse_whatsapp("5511987654321").unwrap().as_str(), "5511987654321");
    }

    #[test]
    fn accepts_landline() {
        assert_eq!(PhoneBr::parse_whatsapp("(11) 3456-7890").unwrap().as_str(), "551134567890");
    }

    #[test]
    fn rejects_invalid() {
        assert!(PhoneBr::parse_whatsapp("(00) 98765-4321").is_err());
        assert!(PhoneBr::parse_whatsapp("(11) 88765-4321").is_err());
        assert!(PhoneBr::parse_whatsapp("(11) 1234-5678").is_err());
        assert!(PhoneBr::parse_whatsapp("98765-4321").is_err());
        assert!(PhoneBr::parse_whatsapp("").is_err());
    }

    #[test]
    fn builds_whatsapp_url_with_encoded_message() {
        let p = PhoneBr::parse_whatsapp("(11) 98765-4321").unwrap();
        let url = p.whatsapp_url("Olá, Ana! Consulta amanhã?");
        assert_eq!(url, "https://wa.me/5511987654321?text=Ol%C3%A1%2C%20Ana%21%20Consulta%20amanh%C3%A3%3F");
    }
}
