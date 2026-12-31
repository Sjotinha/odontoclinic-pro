use crate::error::{AppError, AppResult};
use crate::format::only_digits;

pub const MIN_PASSWORD_LEN: usize = 8;
pub const MAX_PASSWORD_LEN: usize = 128;

/// Normaliza username: minúsculas, sem espaços nas pontas.
pub fn normalize_username(raw: &str) -> AppResult<String> {
    let u = raw.trim().to_lowercase();
    if u.len() < 3 || u.len() > 40 {
        return Err(AppError::validation("Usuário deve ter entre 3 e 40 caracteres"));
    }
    if !u.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return Err(AppError::validation(
            "Usuário deve conter apenas letras, números, ponto, hífen ou sublinhado",
        ));
    }
    if !u.chars().next().map(|c| c.is_ascii_alphanumeric()).unwrap_or(false) {
        return Err(AppError::validation("Usuário deve começar com letra ou número"));
    }
    Ok(u)
}

/// Política mínima de senha: 8–128 caracteres, ao menos uma letra e um número.
pub fn validate_password(password: &str) -> AppResult<()> {
    if password.len() < MIN_PASSWORD_LEN {
        return Err(AppError::validation(format!(
            "A senha deve ter ao menos {MIN_PASSWORD_LEN} caracteres"
        )));
    }
    if password.len() > MAX_PASSWORD_LEN {
        return Err(AppError::validation(format!(
            "A senha deve ter no máximo {MAX_PASSWORD_LEN} caracteres"
        )));
    }
    if !password.chars().any(|c| c.is_alphabetic()) || !password.chars().any(|c| c.is_ascii_digit()) {
        return Err(AppError::validation("A senha deve conter ao menos uma letra e um número"));
    }
    Ok(())
}

/// Validação básica de e-mail (suficiente para cadastro; confirmação real é feita por envio).
pub fn validate_email(raw: &str) -> AppResult<()> {
    let e = raw.trim();
    let mut parts = e.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some()
        || local.is_empty()
        || domain.len() < 3
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || e.contains(char::is_whitespace)
    {
        return Err(AppError::validation("E-mail inválido"));
    }
    Ok(())
}

/// Valida UF brasileira.
pub fn validate_uf(raw: &str) -> AppResult<()> {
    const UFS: [&str; 27] = [
        "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG", "PA", "PB",
        "PR", "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
    ];
    let uf = raw.trim().to_uppercase();
    if UFS.contains(&uf.as_str()) {
        Ok(())
    } else {
        Err(AppError::validation("UF inválida"))
    }
}

/// Valida CEP (8 dígitos).
pub fn validate_cep(raw: &str) -> AppResult<()> {
    let d = only_digits(raw);
    if d.len() == 8 {
        Ok(())
    } else {
        Err(AppError::validation("CEP deve conter 8 dígitos"))
    }
}

pub fn validate_non_empty(field: &str, value: &str, max_len: usize) -> AppResult<()> {
    let v = value.trim();
    if v.is_empty() {
        return Err(AppError::validation(format!("{field} é obrigatório")));
    }
    if v.chars().count() > max_len {
        return Err(AppError::validation(format!("{field} deve ter no máximo {max_len} caracteres")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_rules() {
        assert_eq!(normalize_username("  Dra.Ana_01 ").unwrap(), "dra.ana_01");
        assert!(normalize_username("ab").is_err());
        assert!(normalize_username("ana silva").is_err());
        assert!(normalize_username("-ana").is_err());
    }

    #[test]
    fn password_rules() {
        assert!(validate_password("Abc12345").is_ok());
        assert!(validate_password("abcdefgh").is_err());
        assert!(validate_password("12345678").is_err());
        assert!(validate_password("Ab1").is_err());
    }

    #[test]
    fn contact_rules() {
        assert!(validate_email("contato@clinica.com.br").is_ok());
        assert!(validate_email("invalido").is_err());
        assert!(validate_email("a@b").is_err());
        assert!(validate_uf("sp").is_ok());
        assert!(validate_uf("XX").is_err());
        assert!(validate_cep("01001-000").is_ok());
        assert!(validate_cep("0100").is_err());
    }
}
