//! Códigos dentários FDI, dentição e faces.

use odontoclinic_shared::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Dentition {
    Permanent,
    Deciduous,
    Mixed,
}

/// Dente no padrão FDI: permanente 11–48 (quadrantes 1–4, dentes 1–8);
/// decíduo 51–85 (quadrantes 5–8, dentes 1–5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ToothCode(u8);

impl ToothCode {
    pub fn new(value: u8) -> AppResult<Self> {
        let quadrant = value / 10;
        let tooth = value % 10;
        let valid = match quadrant {
            1..=4 => (1..=8).contains(&tooth),
            5..=8 => (1..=5).contains(&tooth),
            _ => false,
        };
        if valid {
            Ok(ToothCode(value))
        } else {
            Err(AppError::validation(format!("Código FDI inválido: {value}")))
        }
    }

    pub fn parse(raw: &str) -> AppResult<Self> {
        let t = raw.trim();
        if t.len() != 2 || !t.chars().all(|c| c.is_ascii_digit()) {
            return Err(AppError::validation(format!("Código FDI inválido: {raw}")));
        }
        Self::new(t.parse::<u8>().map_err(|_| AppError::validation("Código FDI inválido"))?)
    }

    pub const fn value(self) -> u8 {
        self.0
    }

    pub const fn quadrant(self) -> u8 {
        self.0 / 10
    }

    pub const fn tooth_number(self) -> u8 {
        self.0 % 10
    }

    pub const fn dentition(self) -> Dentition {
        match self.quadrant() {
            1..=4 => Dentition::Permanent,
            _ => Dentition::Deciduous,
        }
    }

    pub const fn is_permanent(self) -> bool {
        matches!(self.dentition(), Dentition::Permanent)
    }

    pub const fn is_deciduous(self) -> bool {
        matches!(self.dentition(), Dentition::Deciduous)
    }
}

impl fmt::Display for ToothCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}", self.0)
    }
}

impl FromStr for ToothCode {
    type Err = AppError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Conjuntos de dentes por arcada para o odontograma.
pub fn permanent_teeth() -> Vec<ToothCode> {
    [1u8, 2, 3, 4]
        .iter()
        .flat_map(|q| (1u8..=8).map(move |t| ToothCode(q * 10 + t)))
        .collect()
}

pub fn deciduous_teeth() -> Vec<ToothCode> {
    [5u8, 6, 7, 8]
        .iter()
        .flat_map(|q| (1u8..=5).map(move |t| ToothCode(q * 10 + t)))
        .collect()
}

/// Face ou dente inteiro. `L` = Lingual; `P` = Palatina (usada nos superiores).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ToothSurface {
    Whole,
    Vestibular,
    Lingual,
    Palatal,
    Mesial,
    Distal,
    Oclusal,
    Incisal,
}

impl ToothSurface {
    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw.trim().to_uppercase().as_str() {
            "WHOLE" => Ok(Self::Whole),
            "V" => Ok(Self::Vestibular),
            "L" => Ok(Self::Lingual),
            "P" => Ok(Self::Palatal),
            "M" => Ok(Self::Mesial),
            "D" => Ok(Self::Distal),
            "O" => Ok(Self::Oclusal),
            "I" => Ok(Self::Incisal),
            other => Err(AppError::validation(format!("Face dentária inválida: {other}"))),
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Whole => "WHOLE",
            Self::Vestibular => "V",
            Self::Lingual => "L",
            Self::Palatal => "P",
            Self::Mesial => "M",
            Self::Distal => "D",
            Self::Oclusal => "O",
            Self::Incisal => "I",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_permanent_and_deciduous() {
        for code in ["11", "18", "21", "28", "31", "38", "41", "48"] {
            assert!(ToothCode::parse(code).unwrap().is_permanent(), "{code}");
        }
        for code in ["51", "55", "61", "65", "71", "75", "81", "85"] {
            assert!(ToothCode::parse(code).unwrap().is_deciduous(), "{code}");
        }
    }

    #[test]
    fn rejects_invalid_codes() {
        for code in ["10", "19", "49", "50", "56", "60", "86", "99", "1", "111", "ab", ""] {
            assert!(ToothCode::parse(code).is_err(), "{code} deveria ser inválido");
        }
    }

    #[test]
    fn counts_teeth_sets() {
        assert_eq!(permanent_teeth().len(), 32);
        assert_eq!(deciduous_teeth().len(), 20);
        assert_eq!(ToothCode::parse("38").unwrap().to_string(), "38");
        assert_eq!(ToothCode::parse("38").unwrap().quadrant(), 3);
        assert_eq!(ToothCode::parse("38").unwrap().tooth_number(), 8);
    }

    #[test]
    fn parses_surfaces() {
        assert_eq!(ToothSurface::parse("v").unwrap(), ToothSurface::Vestibular);
        assert_eq!(ToothSurface::parse("P").unwrap(), ToothSurface::Palatal);
        assert_eq!(ToothSurface::parse("WHOLE").unwrap(), ToothSurface::Whole);
        assert!(ToothSurface::parse("X").is_err());
    }
}
