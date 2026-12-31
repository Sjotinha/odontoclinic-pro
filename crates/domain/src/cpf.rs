//! CPF como Value Object com validação dos dígitos verificadores.

use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::only_digits;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cpf(String);

impl Cpf {
    /// Cria um CPF a partir de texto com ou sem máscara. Rejeita dígitos repetidos e DV inválidos.
    pub fn parse(raw: &str) -> AppResult<Self> {
        let digits = only_digits(raw);
        if digits.len() != 11 {
            return Err(AppError::validation("CPF deve conter 11 dígitos"));
        }
        if digits.chars().all(|c| c == digits.chars().next().unwrap()) {
            return Err(AppError::validation("CPF inválido"));
        }
        if !Self::valid_check_digits(&digits) {
            return Err(AppError::validation("CPF inválido (dígitos verificadores não conferem)"));
        }
        Ok(Cpf(digits))
    }

    fn valid_check_digits(digits: &str) -> bool {
        let nums: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
        if nums.len() != 11 {
            return false;
        }
        let calc = |len: usize| -> u32 {
            let sum: u32 = nums[..len]
                .iter()
                .enumerate()
                .map(|(i, &n)| n * ((len + 1 - i) as u32))
                .sum();
            let rest = (sum * 10) % 11;
            if rest == 10 { 0 } else { rest }
        };
        calc(9) == nums[9] && calc(10) == nums[10]
    }

    pub fn digits(&self) -> &str {
        &self.0
    }

    pub fn formatted(&self) -> String {
        format!("{}.{}.{}-{}", &self.0[0..3], &self.0[3..6], &self.0[6..9], &self.0[9..11])
    }
}

impl fmt::Display for Cpf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.formatted())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_cpf() {
        let cpf = Cpf::parse("529.982.247-25").unwrap();
        assert_eq!(cpf.digits(), "52998224725");
        assert_eq!(cpf.formatted(), "529.982.247-25");
        assert!(Cpf::parse("52998224725").is_ok());
    }

    #[test]
    fn rejects_invalid_cpf() {
        assert!(Cpf::parse("529.982.247-26").is_err());
        assert!(Cpf::parse("111.111.111-11").is_err());
        assert!(Cpf::parse("123").is_err());
        assert!(Cpf::parse("").is_err());
    }
}
