use crate::error::{AppError, AppResult};
use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use chrono_tz::America::Sao_Paulo;

/// Fuso de exibição padrão do produto.
pub const DISPLAY_TZ_NAME: &str = "America/Sao_Paulo";

/// Formato canônico de armazenamento (UTC, ISO-8601, precisão de segundos).
pub const ISO_UTC_FORMAT: &str = "%Y-%m-%dT%H:%M:%SZ";

pub fn now_utc() -> DateTime<Utc> {
    Utc::now()
}

/// Serializa um instante UTC no formato canônico armazenado no banco.
pub fn to_iso_utc(dt: DateTime<Utc>) -> String {
    dt.format(ISO_UTC_FORMAT).to_string()
}

/// Lê um timestamp UTC armazenado no banco.
pub fn parse_iso_utc(raw: &str) -> AppResult<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Ok(dt.with_timezone(&Utc));
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|n| Utc.from_utc_datetime(&n))
        .ok_or_else(|| AppError::validation(format!("Data/hora inválida: {raw}")))
}

/// Converte um instante UTC para o fuso de exibição (America/Sao_Paulo).
pub fn to_display_tz(dt: DateTime<Utc>) -> DateTime<chrono_tz::Tz> {
    dt.with_timezone(&Sao_Paulo)
}

/// Data corrente no fuso de exibição.
pub fn today_display() -> NaiveDate {
    to_display_tz(now_utc()).date_naive()
}

/// Data por extenso curta: DD/MM/AAAA.
pub fn format_date_br(dt: DateTime<Utc>) -> String {
    to_display_tz(dt).format("%d/%m/%Y").to_string()
}

/// Data e hora: DD/MM/AAAA HH:MM.
pub fn format_datetime_br(dt: DateTime<Utc>) -> String {
    to_display_tz(dt).format("%d/%m/%Y %H:%M").to_string()
}

/// Converte data local (America/Sao_Paulo) para o instante UTC correspondente.
pub fn display_local_to_utc(date: NaiveDate, hour: u32, minute: u32) -> AppResult<DateTime<Utc>> {
    let naive = date
        .and_hms_opt(hour, minute, 0)
        .ok_or_else(|| AppError::validation("Horário inválido"))?;
    let local = Sao_Paulo
        .from_local_datetime(&naive)
        .earliest()
        .ok_or_else(|| AppError::validation("Horário inexistente no fuso local"))?;
    Ok(local.with_timezone(&Utc))
}

/// Idade em anos completos na data de referência (fuso de exibição).
pub fn age_on(birth: NaiveDate, reference: NaiveDate) -> i32 {
    let mut years = reference.year() - birth.year();
    if (reference.month(), reference.day()) < (birth.month(), birth.day()) {
        years -= 1;
    }
    years
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_roundtrip() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 30, 15, 4, 5).unwrap();
        let iso = to_iso_utc(dt);
        assert_eq!(iso, "2026-12-30T15:04:05Z");
        assert_eq!(parse_iso_utc(&iso).unwrap(), dt);
    }

    #[test]
    fn displays_in_sao_paulo() {
        let dt = Utc.with_ymd_and_hms(2026, 1, 1, 2, 30, 0).unwrap();
        assert_eq!(format_datetime_br(dt), "31/12/2025 23:30");
    }

    #[test]
    fn local_to_utc_conversion() {
        let d = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let utc = display_local_to_utc(d, 9, 0).unwrap();
        assert_eq!(to_iso_utc(utc), "2026-06-15T12:00:00Z");
    }

    #[test]
    fn age_is_complete_years() {
        let birth = NaiveDate::from_ymd_opt(2010, 6, 15).unwrap();
        assert_eq!(age_on(birth, NaiveDate::from_ymd_opt(2026, 6, 14).unwrap()), 15);
        assert_eq!(age_on(birth, NaiveDate::from_ymd_opt(2026, 6, 15).unwrap()), 16);
    }
}
