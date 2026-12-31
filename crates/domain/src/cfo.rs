//! Regras do prontuário conforme o Manual do Prontuário do Paciente (CFO, 1ª ed., 2026).
//! Fonte de verdade para camadas do odontograma, capacidade civil e catálogo clínico.

use crate::tooth::{Dentition, ToothCode};
use chrono::{Datelike, NaiveDate};
use odontoclinic_shared::error::{AppError, AppResult};

pub const ODONTOGRAM_PHASES: [&str; 3] = ["INITIAL", "PLANNED", "EXECUTED"];
pub const ODONTOGRAM_LAYERS: [&str; 6] = [
    "PRESENCE",
    "ROOT_ENDO",
    "IMPLANT",
    "CORONAL_FACE",
    "PROSTHESIS",
    "ORTHO_PERIO",
];
pub const ODONTOGRAM_TARGET_PARTS: [&str; 17] = [
    "WHOLE",
    "V",
    "L",
    "P",
    "M",
    "D",
    "O",
    "I",
    "CERVICAL",
    "ROOT_MV",
    "ROOT_DV",
    "ROOT_P",
    "ROOT_M",
    "ROOT_D",
    "ROOT_V",
    "ROOT_L",
    "ROOT_ALL",
];
pub const ODONTOGRAM_IMPLANT_STATES: [&str; 6] = [
    "PLANNED",
    "SUBMERGED",
    "HEALING_ABUTMENT",
    "PROVISIONAL_CROWN",
    "FINAL_CROWN",
    "PROTOCOL",
];
pub const ODONTOGRAM_ORIGINS: [&str; 2] = ["THIRD_PARTY", "CLINIC"];

/// Condições clínicas aceitas no odontograma em camadas (inclui as legadas da Fase 4).
pub const ODONTOGRAM_CONDITIONS: [&str; 50] = [
    "SADIO",
    "CARIE",
    "CARIE_CERVICAL",
    "CARIE_RECIDIVANTE",
    "RESTAURACAO",
    "RESTAURACAO_DEFICIENTE",
    "RESTAURACAO_PLANEJADA",
    "RESTAURACAO_PROVISORIA",
    "SELANTE",
    "DESGASTE",
    "FRATURA",
    "FACETA",
    "ENDODONTIA",
    "ENDODONTIA_INDICADA",
    "RETRATAMENTO_ENDODONTICO",
    "NECROSE_PULPAR",
    "PULPOTOMIA",
    "PINO",
    "LESAO_PERIAPICAL",
    "FISTULA",
    "FRATURA_RADICULAR",
    "APICECTOMIA",
    "IMPLANTE",
    "COROA",
    "COROA_PROVISORIA",
    "PONTE_PILAR",
    "PONTICO",
    "CONECTOR",
    "PPR",
    "PT",
    "ORTODONTIA",
    "CONTENCAO",
    "GIROVERSIA",
    "INCLINACAO_MESIAL",
    "INCLINACAO_DISTAL",
    "EXTRUSAO",
    "INTRUSAO",
    "DIASTEMA",
    "APINHAMENTO",
    "MOBILIDADE",
    "RECESSAO_GENGIVAL",
    "LESAO_FURCA",
    "SANGRAMENTO_PERIODONTAL",
    "INCLUSO",
    "SEMI_INCLUSO",
    "RAIZ_RESIDUAL",
    "EXODONTIA_INDICADA",
    "EXODONTIA",
    "AUSENTE",
    "OUTRO",
];

pub fn is_valid_phase(raw: &str) -> bool {
    ODONTOGRAM_PHASES.contains(&raw)
}
pub fn is_valid_layer(raw: &str) -> bool {
    ODONTOGRAM_LAYERS.contains(&raw)
}
pub fn is_valid_target_part(raw: &str) -> bool {
    ODONTOGRAM_TARGET_PARTS.contains(&raw)
}
pub fn is_valid_condition(raw: &str) -> bool {
    ODONTOGRAM_CONDITIONS.contains(&raw)
}

pub fn default_layer_for_condition(condition: &str) -> &'static str {
    match condition {
        "IMPLANTE" => "IMPLANT",
        "ENDODONTIA" | "ENDODONTIA_INDICADA" | "RETRATAMENTO_ENDODONTICO" | "NECROSE_PULPAR"
        | "PULPOTOMIA" | "PINO" | "LESAO_PERIAPICAL" | "FISTULA" | "FRATURA_RADICULAR"
        | "APICECTOMIA" => "ROOT_ENDO",
        "COROA" | "COROA_PROVISORIA" | "PONTE_PILAR" | "PONTICO" | "CONECTOR" | "PPR" | "PT" => {
            "PROSTHESIS"
        }
        "ORTODONTIA" | "CONTENCAO" | "GIROVERSIA" | "INCLINACAO_MESIAL" | "INCLINACAO_DISTAL"
        | "EXTRUSAO" | "INTRUSAO" | "DIASTEMA" | "APINHAMENTO" | "MOBILIDADE"
        | "RECESSAO_GENGIVAL" | "LESAO_FURCA" | "SANGRAMENTO_PERIODONTAL" => "ORTHO_PERIO",
        "EXODONTIA_INDICADA" | "EXODONTIA" | "AUSENTE" | "RAIZ_RESIDUAL" | "INCLUSO"
        | "SEMI_INCLUSO" => "PRESENCE",
        "CARIE" | "CARIE_CERVICAL" | "CARIE_RECIDIVANTE" | "RESTAURACAO"
        | "RESTAURACAO_DEFICIENTE" | "RESTAURACAO_PLANEJADA" | "RESTAURACAO_PROVISORIA"
        | "SELANTE" | "DESGASTE" | "FRATURA" | "FACETA" => "CORONAL_FACE",
        _ => "PRESENCE",
    }
}

pub fn normalize_phase(raw: &str) -> AppResult<String> {
    let value = raw.trim().to_uppercase();
    if value.is_empty() {
        return Ok("INITIAL".to_string());
    }
    if is_valid_phase(&value) {
        Ok(value)
    } else {
        Err(AppError::validation(format!("Fase do odontograma inválida: {raw}")))
    }
}

pub fn normalize_layer(raw: &str, condition: &str) -> AppResult<String> {
    let value = raw.trim().to_uppercase();
    if value.is_empty() {
        return Ok(default_layer_for_condition(condition).to_string());
    }
    if is_valid_layer(&value) {
        Ok(value)
    } else {
        Err(AppError::validation(format!("Camada do odontograma inválida: {raw}")))
    }
}

pub fn normalize_target_part(layer: &str, raw: &str) -> AppResult<String> {
    let value = raw.trim().to_uppercase();
    let value = if value.is_empty() {
        match layer {
            "ROOT_ENDO" | "IMPLANT" => "ROOT_ALL".to_string(),
            _ => "WHOLE".to_string(),
        }
    } else {
        value
    };
    if is_valid_target_part(&value) {
        Ok(value)
    } else {
        Err(AppError::validation(format!("Alvo do odontograma inválido: {raw}")))
    }
}

pub fn normalize_implant_state(raw: &str) -> AppResult<Option<String>> {
    let value = raw.trim().to_uppercase();
    if value.is_empty() {
        return Ok(None);
    }
    if value == "ALL" {
        return Ok(Some("PROTOCOL".to_string()));
    }
    if ODONTOGRAM_IMPLANT_STATES.contains(&value.as_str()) {
        Ok(Some(value))
    } else {
        Err(AppError::validation(format!("Estado do implante inválido: {raw}")))
    }
}

pub fn normalize_origin(raw: &str) -> AppResult<String> {
    let value = raw.trim().to_uppercase();
    if value.is_empty() {
        return Ok("CLINIC".to_string());
    }
    if ODONTOGRAM_ORIGINS.contains(&value.as_str()) {
        Ok(value)
    } else {
        Err(AppError::validation(format!("Origem do registro inválida: {raw}")))
    }
}

/// Códigos de raiz exibidos na vista vestibular/palatina/lingual para o dente FDI.
/// `ROOT_ALL` representa raiz única (ou todos os canais no seletor "todos").
pub fn root_targets_for_tooth(tooth: ToothCode) -> &'static [&'static str] {
    let q = tooth.quadrant();
    let n = tooth.tooth_number();
    match (tooth.dentition(), q, n) {
        (Dentition::Permanent, 1 | 2, 4) if n == 4 && (q == 1 || q == 2) => {
            // 14 e 24: duas raízes (Vestibular e Palatina) -> tratadas como MV/DP no seletor.
            &["ROOT_V", "ROOT_P"]
        }
        (Dentition::Permanent, 1 | 2, 6..=8) => &["ROOT_MV", "ROOT_DV", "ROOT_P"],
        (Dentition::Permanent, 3 | 4, 6..=8) => &["ROOT_M", "ROOT_D"],
        (Dentition::Deciduous, _, 4 | 5) if q == 5 || q == 6 => &["ROOT_MV", "ROOT_P"],
        (Dentition::Deciduous, _, 4 | 5) if q == 7 || q == 8 => &["ROOT_M", "ROOT_D"],
        _ => &["ROOT_ALL"],
    }
}

pub fn root_count_for_tooth(tooth: ToothCode) -> usize {
    root_targets_for_tooth(tooth).len()
}

// ---------------------------------------------------------------------------
// Capacidade civil e assinaturas (Código Civil; FAQ 26 / 40 do Manual CFO)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CivilCapacity {
    Under16,
    Between16And18,
    Adult,
    Unknown,
}

pub fn civil_capacity(birth_date: Option<NaiveDate>, reference: NaiveDate) -> CivilCapacity {
    let Some(birth) = birth_date else {
        return CivilCapacity::Unknown;
    };
    let age = age_in_years(birth, reference);
    if age < 16 {
        CivilCapacity::Under16
    } else {
        let adult_at = birth
            .with_year(birth.year() + 18)
            .unwrap_or(birth + chrono::Duration::days(18 * 365));
        if reference < adult_at {
            CivilCapacity::Between16And18
        } else {
            CivilCapacity::Adult
        }
    }
}

fn age_in_years(birth: NaiveDate, reference: NaiveDate) -> i32 {
    let mut age = reference.year() - birth.year();
    if (reference.month(), reference.day()) < (birth.month(), birth.day()) {
        age -= 1;
    }
    age.max(0)
}

/// Idade em anos completos para exibição (None quando a data não foi informada).
pub fn age_years(birth_date: Option<NaiveDate>, reference: NaiveDate) -> Option<i32> {
    birth_date.map(|b| age_in_years(b, reference))
}

pub fn capacity_code(capacity: CivilCapacity) -> &'static str {
    match capacity {
        CivilCapacity::Under16 => "UNDER_16",
        CivilCapacity::Between16And18 => "BETWEEN_16_18",
        CivilCapacity::Adult => "ADULT",
        CivilCapacity::Unknown => "UNKNOWN",
    }
}

/// Soma anos tratando 29/02 em ano não bissexto (ajusta para 28/02).
pub fn add_years(date: NaiveDate, years: i32) -> NaiveDate {
    let target_year = date.year() + years;
    NaiveDate::from_ymd_opt(target_year, date.month(), date.day())
        .or_else(|| NaiveDate::from_ymd_opt(target_year, date.month(), 28))
        .unwrap_or(date)
}

/// Guarda mínima (Lei 13.787/2018 + Parecer CFO 125/92):
/// 20 anos a partir do último registro; para menores de 18 anos, no mínimo 10 anos após
/// completar 18 anos (ou seja, 28 anos após o nascimento).
pub fn minimum_retention_until(last_record: NaiveDate, birth_date: Option<NaiveDate>) -> NaiveDate {
    let base = add_years(last_record, 20);
    match birth_date {
        Some(birth) => {
            let minor_rule = add_years(birth, 28);
            if minor_rule > base {
                minor_rule
            } else {
                base
            }
        }
        None => base,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignaturePolicy {
    pub patient_may_sign: bool,
    pub responsible_required: bool,
    pub responsible_corroborates: bool,
    pub a_rogo_allowed: bool,
    pub warning: &'static str,
}

pub fn signature_policy(capacity: CivilCapacity) -> SignaturePolicy {
    match capacity {
        CivilCapacity::Under16 => SignaturePolicy {
            patient_may_sign: false,
            responsible_required: true,
            responsible_corroborates: false,
            a_rogo_allowed: true,
            warning: "Paciente menor de 16 anos: assinatura exclusiva do Responsável Legal.",
        },
        CivilCapacity::Between16And18 => SignaturePolicy {
            patient_may_sign: true,
            responsible_required: true,
            responsible_corroborates: true,
            a_rogo_allowed: true,
            warning: "Paciente entre 16 e 18 anos incompletos: assinatura do paciente deve ser corroborada pelo Responsável Legal.",
        },
        CivilCapacity::Adult => SignaturePolicy {
            patient_may_sign: true,
            responsible_required: false,
            responsible_corroborates: false,
            a_rogo_allowed: true,
            warning: "Paciente maior de 18 anos: assinatura direta do paciente; em impossibilidade, assinatura a rogo com impressão digital e testemunha.",
        },
        CivilCapacity::Unknown => SignaturePolicy {
            patient_may_sign: true,
            responsible_required: false,
            responsible_corroborates: false,
            a_rogo_allowed: true,
            warning: "Data de nascimento não informada: confirme a capacidade civil antes da assinatura.",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn validates_cfo_enums_and_layers() {
        for c in ODONTOGRAM_CONDITIONS {
            let layer = default_layer_for_condition(c);
            assert!(ODONTOGRAM_LAYERS.contains(&layer), "{c} -> {layer}");
        }
        assert!(normalize_phase("planned").is_ok());
        assert!(normalize_layer("", "CARIE").unwrap() == "CORONAL_FACE");
        assert!(normalize_target_part("ROOT_ENDO", "").unwrap() == "ROOT_ALL");
        assert!(normalize_implant_state("final_crown").unwrap().as_deref() == Some("FINAL_CROWN"));
        assert!(normalize_origin("third_party").unwrap() == "THIRD_PARTY");
        assert!(normalize_phase("X").is_err());
    }

    #[test]
    fn root_morphology_matches_fdi_groups() {
        let code = |s: &str| ToothCode::parse(s).unwrap();
        assert_eq!(root_count_for_tooth(code("11")), 1);
        assert_eq!(root_count_for_tooth(code("14")), 2);
        assert_eq!(root_count_for_tooth(code("15")), 1);
        assert_eq!(root_count_for_tooth(code("16")), 3);
        assert_eq!(root_count_for_tooth(code("36")), 2);
        assert_eq!(root_count_for_tooth(code("18")), 3);
        assert_eq!(root_count_for_tooth(code("48")), 2);
        assert_eq!(root_count_for_tooth(code("55")), 2);
        assert_eq!(root_count_for_tooth(code("51")), 1);
    }

    #[test]
    fn civil_capacity_boundaries() {
        let ref_date = d(2026, 12, 30);
        assert_eq!(civil_capacity(Some(d(2010, 12, 31)), ref_date), CivilCapacity::Under16);
        assert_eq!(civil_capacity(Some(d(2010, 12, 30)), ref_date), CivilCapacity::Between16And18);
        assert_eq!(civil_capacity(Some(d(2008, 12, 31)), ref_date), CivilCapacity::Between16And18);
        assert_eq!(civil_capacity(Some(d(2008, 12, 30)), ref_date), CivilCapacity::Adult);
        assert_eq!(civil_capacity(None, ref_date), CivilCapacity::Unknown);

        let under = signature_policy(CivilCapacity::Under16);
        assert!(!under.patient_may_sign && under.responsible_required);
        let teen = signature_policy(CivilCapacity::Between16And18);
        assert!(teen.patient_may_sign && teen.responsible_corroborates);
        let adult = signature_policy(CivilCapacity::Adult);
        assert!(adult.patient_may_sign && !adult.responsible_required && adult.a_rogo_allowed);
    }
}
