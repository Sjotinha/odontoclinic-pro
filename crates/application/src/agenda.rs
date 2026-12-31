//! Casos de uso da Fase 3 (agenda interativa): listagem por período, agendamentos com
//! conflitos/encaixe, alteração de status, histórico append-only, bloqueios de agenda e
//! geração de link do WhatsApp.
//!
//! Toda regra de conflito, permissão (RBAC) e auditoria vive aqui — nunca no frontend.

use crate::cadastros::{chair_to_dto, dentist_to_dto};
use crate::core::AppCore;
use crate::ports::{
    AppointmentDetailRow, AppointmentHistoryRecord, AppointmentRecord, ScheduleBlockRecord,
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike, Utc};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::only_digits;
use odontoclinic_shared::time::{
    display_local_to_utc, format_datetime_br, to_display_tz, to_iso_utc,
};
use odontoclinic_shared::validation::validate_non_empty;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const MAX_NOTES_LEN: usize = 500;
const MAX_LABEL_LEN: usize = 160;
const MAX_BLOCK_TITLE_LEN: usize = 120;
const MAX_CANCEL_REASON_LEN: usize = 300;
const BLOCK_MAX_DURATION_DAYS: i64 = 7;
const CONTEXT_WINDOW_HOURS: i64 = 12;

// ---------------------------------------------------------------------------
// Helpers de parsing/normalização
// ---------------------------------------------------------------------------

fn parse_local_date(raw: &str, label: &str) -> AppResult<NaiveDate> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
        .map_err(|_| AppError::validation(format!("{label} inválida (use AAAA-MM-DD)")))
}

fn parse_local_time(raw: &str, label: &str) -> AppResult<(u32, u32)> {
    let t = raw.trim();
    let (h, m) = t
        .split_once(':')
        .ok_or_else(|| AppError::validation(format!("{label} inválido (use HH:MM)")))?;
    if h.len() != 2 || m.len() != 2 {
        return Err(AppError::validation(format!("{label} inválido (use HH:MM)")));
    }
    let h: u32 = h
        .parse()
        .map_err(|_| AppError::validation(format!("{label} inválido (use HH:MM)")))?;
    let m: u32 = m
        .parse()
        .map_err(|_| AppError::validation(format!("{label} inválido (use HH:MM)")))?;
    if h > 23 || m > 59 {
        return Err(AppError::validation(format!("{label} inválido (use HH:MM)")));
    }
    Ok((h, m))
}

fn parse_uuid(raw: &str, label: &str) -> AppResult<Uuid> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::validation(format!("{label} inválido")))
}

fn opt_uuid(raw: &Option<String>, label: &str) -> AppResult<Option<Uuid>> {
    match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(value) => Ok(Some(parse_uuid(value, label)?)),
        None => Ok(None),
    }
}

fn opt_text(raw: &str, label: &str, max: usize) -> AppResult<Option<String>> {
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

fn normalize_status(raw: &str) -> AppResult<String> {
    let s = raw.trim().to_uppercase();
    if APPOINTMENT_STATUSES.contains(&s.as_str()) {
        Ok(s)
    } else {
        Err(AppError::validation(format!("Status de agendamento inválido: {raw}")))
    }
}

fn occupies_slot(status: &str) -> bool {
    status != "CANCELADO" && status != "FALTOU"
}

fn is_final_status(status: &str) -> bool {
    status == "CONCLUIDO" || status == "CANCELADO"
}

/// Transições de status permitidas (espelha o fluxo da agenda no frontend).
fn allowed_status_transition(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("AGENDADO", "CONFIRMADO")
            | ("AGENDADO", "AGUARDANDO")
            | ("AGENDADO", "EM_ATENDIMENTO")
            | ("AGENDADO", "FALTOU")
            | ("AGENDADO", "CANCELADO")
            | ("CONFIRMADO", "AGUARDANDO")
            | ("CONFIRMADO", "EM_ATENDIMENTO")
            | ("CONFIRMADO", "FALTOU")
            | ("CONFIRMADO", "CANCELADO")
            | ("AGUARDANDO", "EM_ATENDIMENTO")
            | ("AGUARDANDO", "FALTOU")
            | ("AGUARDANDO", "CANCELADO")
            | ("EM_ATENDIMENTO", "CONCLUIDO")
            | ("EM_ATENDIMENTO", "CANCELADO")
            | ("FALTOU", "AGENDADO")
    )
}

fn parse_hhmm_minutes(raw: &str) -> Option<u32> {
    let t = raw.trim();
    let (h, m) = t.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some(h * 60 + m)
}

fn fmt_hm(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

fn weekday_label_pt(weekday: u8) -> &'static str {
    match weekday {
        0 => "domingo",
        1 => "segunda-feira",
        2 => "terça-feira",
        3 => "quarta-feira",
        4 => "quinta-feira",
        5 => "sexta-feira",
        _ => "sábado",
    }
}

fn intervals_overlap(a_start: DateTime<Utc>, a_min: i64, b_start: DateTime<Utc>, b_min: i64) -> bool {
    let a_end = a_start + Duration::minutes(a_min);
    let b_end = b_start + Duration::minutes(b_min);
    a_start < b_end && b_start < a_end
}

/// Bloqueio aplica-se ao agendamento quando todos os alvos definidos no bloqueio coincidem.
/// Sem dentista e sem cadeira = clínica inteira.
fn block_applies(block: &ScheduleBlockRecord, dentist_id: Uuid, chair_id: Option<Uuid>) -> bool {
    let dentist_ok = block.dentist_id.is_none() || block.dentist_id == Some(dentist_id);
    let chair_ok = match block.chair_id {
        None => true,
        Some(c) => chair_id == Some(c),
    };
    dentist_ok && chair_ok
}

/// Motivo quando o horário está fora do expediente/intervalo da clínica (None = dentro).
pub(crate) fn clinic_outside_reason(
    agenda: &ClinicAgendaDto,
    start_at: DateTime<Utc>,
    duration_min: i64,
) -> Option<String> {
    let local = to_display_tz(start_at);
    let weekday = local.weekday().num_days_from_sunday() as u8;
    if !agenda.work_days.is_empty() && !agenda.work_days.contains(&weekday) {
        return Some(format!("em dia sem expediente ({})", weekday_label_pt(weekday)));
    }
    let start_min = local.hour() * 60 + local.minute();
    let end_min = start_min.saturating_add(duration_min.max(0) as u32);
    let day_start = parse_hhmm_minutes(&agenda.day_start).unwrap_or(8 * 60);
    let day_end = parse_hhmm_minutes(&agenda.day_end).unwrap_or(18 * 60);
    if start_min < day_start || end_min > day_end {
        return Some(format!(
            "fora do expediente ({}–{})",
            fmt_hm(day_start),
            fmt_hm(day_end)
        ));
    }
    if let (Some(bs), Some(be)) = (
        parse_hhmm_minutes(&agenda.break_start),
        parse_hhmm_minutes(&agenda.break_end),
    ) {
        if be > bs && start_min < be && bs < end_min {
            return Some(format!("no intervalo de pausa ({}–{})", fmt_hm(bs), fmt_hm(be)));
        }
    }
    None
}

fn row_conflicts_with(
    target: &AppointmentRecord,
    other: &AppointmentRecord,
) -> Option<&'static str> {
    if !occupies_slot(&target.status) || !occupies_slot(&other.status) || other.id == target.id {
        return None;
    }
    if !intervals_overlap(target.start_at, target.duration_min, other.start_at, other.duration_min) {
        return None;
    }
    if target.patient_id == other.patient_id {
        return Some("PATIENT");
    }
    if target.dentist_id == other.dentist_id {
        return Some("DENTIST");
    }
    if target.chair_id.is_some() && target.chair_id == other.chair_id {
        return Some("CHAIR");
    }
    None
}

fn appointment_has_conflict(
    target: &AppointmentRecord,
    all: &[AppointmentDetailRow],
    blocks: &[ScheduleBlockRecord],
    agenda: &ClinicAgendaDto,
) -> bool {
    if !occupies_slot(&target.status) {
        return false;
    }
    if clinic_outside_reason(agenda, target.start_at, target.duration_min).is_some() {
        return true;
    }
    for row in all {
        if row.record.id == target.id {
            continue;
        }
        if row_conflicts_with(target, &row.record).is_some() {
            return true;
        }
    }
    let end = target.start_at + Duration::minutes(target.duration_min);
    blocks.iter().any(|b| {
        block_applies(b, target.dentist_id, target.chair_id)
            && target.start_at < b.end_at
            && b.start_at < end
    })
}

fn compute_conflict_ids(
    rows: &[AppointmentDetailRow],
    blocks: &[ScheduleBlockRecord],
    agenda: &ClinicAgendaDto,
) -> HashSet<Uuid> {
    let mut set = HashSet::new();
    let active: Vec<&AppointmentDetailRow> = rows
        .iter()
        .filter(|r| occupies_slot(&r.record.status))
        .collect();
    for (i, a) in active.iter().enumerate() {
        if clinic_outside_reason(agenda, a.record.start_at, a.record.duration_min).is_some() {
            set.insert(a.record.id);
        }
        for b in active.iter().skip(i + 1) {
            if intervals_overlap(
                a.record.start_at,
                a.record.duration_min,
                b.record.start_at,
                b.record.duration_min,
            ) && (a.record.patient_id == b.record.patient_id
                || a.record.dentist_id == b.record.dentist_id
                || (a.record.chair_id.is_some() && a.record.chair_id == b.record.chair_id))
            {
                set.insert(a.record.id);
                set.insert(b.record.id);
            }
        }
        let end = a.record.start_at + Duration::minutes(a.record.duration_min);
        for block in blocks {
            if block_applies(block, a.record.dentist_id, a.record.chair_id)
                && a.record.start_at < block.end_at
                && block.start_at < end
            {
                set.insert(a.record.id);
            }
        }
    }
    set
}

fn status_date_time_lists(appt: &AppointmentDetailRow) -> (String, String) {
    let start = to_display_tz(appt.record.start_at);
    let end = to_display_tz(appt.record.start_at + Duration::minutes(appt.record.duration_min));
    (
        start.format("%H:%M").to_string(),
        end.format("%H:%M").to_string(),
    )
}

// ---------------------------------------------------------------------------
// Mapeadores
// ---------------------------------------------------------------------------

fn appointment_row_to_dto(
    row: AppointmentDetailRow,
    has_conflict: bool,
    missed_streak: i64,
) -> AppointmentDto {
    let r = row.record;
    let end_at = r.start_at + Duration::minutes(r.duration_min);
    AppointmentDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        patient_name: row.patient_name,
        patient_whatsapp: row.patient_whatsapp,
        patient_phone: row.patient_phone,
        patient_alert_count: row.patient_alert_count,
        patient_critical_alerts: row.patient_critical_alerts,
        dentist_id: r.dentist_id.to_string(),
        dentist_name: row.dentist_name,
        dentist_color: row.dentist_color,
        chair_id: r.chair_id.map(|u| u.to_string()),
        chair_name: row.chair_name,
        chair_color: row.chair_color,
        procedure_id: r.procedure_id.map(|u| u.to_string()),
        procedure_label: r.procedure_label,
        start_at: to_iso_utc(r.start_at),
        end_at: to_iso_utc(end_at),
        duration_min: r.duration_min,
        status: r.status,
        fit_in: r.fit_in,
        notes: r.notes,
        cancel_reason: r.cancel_reason,
        has_conflict,
        missed_streak,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn history_to_dto(r: AppointmentHistoryRecord) -> AppointmentHistoryDto {
    AppointmentHistoryDto {
        id: r.id.to_string(),
        appointment_id: r.appointment_id.to_string(),
        action: r.action,
        from_status: r.from_status,
        to_status: r.to_status,
        summary: r.summary,
        changed_by_name: r.changed_by_name,
        created_at: to_iso_utc(r.created_at),
    }
}

fn block_to_dto(
    r: ScheduleBlockRecord,
    dentist_name: Option<String>,
    chair_name: Option<String>,
) -> ScheduleBlockDto {
    let start = to_display_tz(r.start_at);
    let end = to_display_tz(r.end_at);
    ScheduleBlockDto {
        id: r.id.to_string(),
        dentist_id: r.dentist_id.map(|u| u.to_string()),
        dentist_name,
        chair_id: r.chair_id.map(|u| u.to_string()),
        chair_name,
        title: r.title,
        start_at: to_iso_utc(r.start_at),
        end_at: to_iso_utc(r.end_at),
        start_date: start.format("%Y-%m-%d").to_string(),
        start_time: start.format("%H:%M").to_string(),
        end_date: end.format("%Y-%m-%d").to_string(),
        end_time: end.format("%H:%M").to_string(),
        recurrence: r.recurrence,
        notes: r.notes,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

// ---------------------------------------------------------------------------
// WhatsApp
// ---------------------------------------------------------------------------

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Normaliza o telefone brasileiro (DDD + número, com ou sem 55) e monta o link `wa.me`.
pub(crate) fn build_whatsapp_link(phone: &str, message: &str) -> AppResult<(String, String)> {
    let digits = only_digits(phone);
    let normalized = match digits.len() {
        10 | 11 => format!("55{digits}"),
        12 | 13 if digits.starts_with("55") => digits,
        _ => {
            return Err(AppError::validation(
                "WhatsApp inválido: informe DDD + número (10 ou 11 dígitos)",
            ))
        }
    };
    let msg = message.trim();
    if msg.is_empty() {
        return Err(AppError::validation(
            "Mensagem do WhatsApp não pode estar vazia",
        ));
    }
    if msg.chars().count() > 1000 {
        return Err(AppError::validation(
            "Mensagem do WhatsApp deve ter no máximo 1000 caracteres",
        ));
    }
    let url = format!("https://wa.me/{normalized}?text={}", percent_encode(msg));
    Ok((url, normalized))
}

// ---------------------------------------------------------------------------
// Casos de uso
// ---------------------------------------------------------------------------

impl AppCore {
    fn load_clinic_agenda(&self) -> AppResult<ClinicAgendaDto> {
        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let agenda: ClinicAgendaDto = serde_json::from_str(&clinic.agenda_json).unwrap_or_default();
        Ok(agenda)
    }

    fn appointment_dto_with_conflicts(&self, id: Uuid) -> AppResult<AppointmentDto> {
        let row = self
            .storage
            .find_appointment_detail_by_id(id)?
            .ok_or_else(|| AppError::not_found("Agendamento não encontrado"))?;
        let agenda = self.load_clinic_agenda()?;
        let start = row.record.start_at;
        let from_iso = to_iso_utc(start - Duration::hours(CONTEXT_WINDOW_HOURS));
        let to_iso = to_iso_utc(
            start + Duration::minutes(row.record.duration_min) + Duration::hours(CONTEXT_WINDOW_HOURS),
        );
        let all = self.storage.list_appointments_overlapping(&from_iso, &to_iso)?;
        let blocks = self.storage.list_schedule_blocks_overlapping(&from_iso, &to_iso)?;
        let conflict = appointment_has_conflict(&row.record, &all, &blocks, &agenda);
        let missed_streak = self.storage.patient_missed_streak(row.record.patient_id)?;
        Ok(appointment_row_to_dto(row, conflict, missed_streak))
    }

    pub fn list_agenda(&self, filter: AgendaFilter) -> AppResult<AgendaListDto> {
        let actor = self.require_permission(Permission::AgendaView)?;
        let from_date = parse_local_date(&filter.from_date, "Data inicial")?;
        let to_date = parse_local_date(&filter.to_date, "Data final")?;
        if to_date < from_date {
            return Err(AppError::validation(
                "A data final deve ser igual ou posterior à data inicial",
            ));
        }
        if (to_date - from_date).num_days() > AGENDA_MAX_QUERY_RANGE_DAYS {
            return Err(AppError::validation(format!(
                "Período da agenda muito longo (máximo {} dias)",
                AGENDA_MAX_QUERY_RANGE_DAYS + 1
            )));
        }
        let dentist_filter = opt_uuid(&filter.dentist_id, "Dentista")?;
        let chair_filter = opt_uuid(&filter.chair_id, "Cadeira")?;

        let range_start = display_local_to_utc(from_date, 0, 0)?;
        let next_day = to_date
            .succ_opt()
            .ok_or_else(|| AppError::internal("Falha ao calcular o dia seguinte"))?;
        let range_end = display_local_to_utc(next_day, 0, 0)?;
        let from_iso = to_iso_utc(range_start);
        let to_iso = to_iso_utc(range_end);

        let rows = self.storage.list_appointments_overlapping(&from_iso, &to_iso)?;
        let blocks = self.storage.list_schedule_blocks_overlapping(&from_iso, &to_iso)?;
        let clinic_agenda = self.load_clinic_agenda()?;
        let conflict_ids = compute_conflict_ids(&rows, &blocks, &clinic_agenda);

        let mut appointments = Vec::new();
        let mut streak_cache: HashMap<Uuid, i64> = HashMap::new();
        for row in rows {
            if let Some(df) = dentist_filter {
                if row.record.dentist_id != df {
                    continue;
                }
            }
            if let Some(cf) = chair_filter {
                if row.record.chair_id != Some(cf) {
                    continue;
                }
            }
            let has_conflict = conflict_ids.contains(&row.record.id);
            let patient_id = row.record.patient_id;
            let missed_streak = match streak_cache.get(&patient_id) {
                Some(v) => *v,
                None => {
                    let v = self.storage.patient_missed_streak(patient_id)?;
                    streak_cache.insert(patient_id, v);
                    v
                }
            };
            appointments.push(appointment_row_to_dto(row, has_conflict, missed_streak));
        }

        let all_dentists = self.storage.list_dentists()?;
        let all_chairs = self.storage.list_chairs()?;
        let dentist_names: HashMap<Uuid, String> =
            all_dentists.iter().map(|d| (d.id, d.nome.clone())).collect();
        let chair_names: HashMap<Uuid, String> =
            all_chairs.iter().map(|c| (c.id, c.name.clone())).collect();

        let mut block_dtos = Vec::new();
        for b in blocks {
            let keep = match (dentist_filter, chair_filter) {
                (Some(df), Some(cf)) => match (b.dentist_id, b.chair_id) {
                    (Some(d), Some(c)) => d == df && c == cf,
                    (Some(d), None) => d == df,
                    (None, Some(c)) => c == cf,
                    (None, None) => true,
                },
                (Some(df), None) => b.dentist_id.is_none() || b.dentist_id == Some(df),
                (None, Some(cf)) => b.chair_id.is_none() || b.chair_id == Some(cf),
                (None, None) => true,
            };
            if !keep {
                continue;
            }
            let dentist_name = b.dentist_id.and_then(|id| dentist_names.get(&id).cloned());
            let chair_name = b.chair_id.and_then(|id| chair_names.get(&id).cloned());
            block_dtos.push(block_to_dto(b, dentist_name, chair_name));
        }

        let procedures = self
            .storage
            .list_procedures(false)?
            .into_iter()
            .filter(|p| p.active)
            .map(|p| AgendaProcedureDto {
                id: p.id.to_string(),
                category: p.category,
                code: p.code,
                name: p.name,
                default_duration_min: p.default_duration_min,
            })
            .collect();

        let now = self.now();
        let meta = AgendaMetaDto {
            clinic_agenda,
            today: to_display_tz(now).format("%Y-%m-%d").to_string(),
            now_utc: to_iso_utc(now),
            server_time: to_display_tz(now).format("%H:%M").to_string(),
            dentists: all_dentists
                .into_iter()
                .filter(|d| d.active)
                .map(dentist_to_dto)
                .collect(),
            chairs: all_chairs
                .into_iter()
                .filter(|c| c.active)
                .map(chair_to_dto)
                .collect(),
            procedures,
            can_manage: actor.role.can(Permission::AgendaManage),
        };

        Ok(AgendaListDto {
            appointments,
            blocks: block_dtos,
            meta,
        })
    }

    pub fn save_appointment(&self, input: AppointmentInput) -> AppResult<SaveAppointmentResult> {
        let actor = self.require_permission(Permission::AgendaManage)?;
        let now = self.now();
        let editing_id = opt_uuid(&input.id, "Agendamento")?;
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let dentist_id = parse_uuid(&input.dentist_id, "Dentista")?;
        let chair_id = opt_uuid(&input.chair_id, "Cadeira")?;
        let procedure_id = opt_uuid(&input.procedure_id, "Procedimento")?;

        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos agendamentos",
            ));
        }
        let dentist = self
            .storage
            .find_dentist_by_id(dentist_id)?
            .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
        if !dentist.active {
            return Err(AppError::validation(
                "Dentista inativo não pode receber agendamentos",
            ));
        }
        if let Some(cid) = chair_id {
            let chair = self
                .storage
                .find_chair_by_id(cid)?
                .ok_or_else(|| AppError::not_found("Cadeira não encontrada"))?;
            if !chair.active {
                return Err(AppError::validation(
                    "Cadeira inativa não pode ser usada em agendamentos",
                ));
            }
        }
        let procedure = match procedure_id {
            Some(pid) => {
                let p = self
                    .storage
                    .find_procedure_by_id(pid)?
                    .ok_or_else(|| AppError::not_found("Procedimento não encontrado"))?;
                if !p.active {
                    return Err(AppError::validation(
                        "Procedimento inativo não pode ser usado em agendamentos",
                    ));
                }
                Some(p)
            }
            None => None,
        };

        let date = parse_local_date(&input.date, "Data")?;
        let (hour, minute) = parse_local_time(&input.start_time, "Horário de início")?;
        let start_at = display_local_to_utc(date, hour, minute)?;
        if !(APPOINTMENT_MIN_DURATION_MIN..=APPOINTMENT_MAX_DURATION_MIN)
            .contains(&input.duration_min)
            || input.duration_min % APPOINTMENT_DURATION_STEP_MIN != 0
        {
            return Err(AppError::validation(
                "Duração inválida: informe um múltiplo de 5 minutos entre 5 e 600.",
            ));
        }
        let notes = opt_text(&input.notes, "Observações", MAX_NOTES_LEN)?;
        let procedure_label = match opt_text(&input.procedure_label, "Descrição do procedimento", MAX_LABEL_LEN)? {
            Some(label) => Some(label),
            None => procedure.as_ref().map(|p| p.name.clone()),
        };

        let current = match editing_id {
            Some(id) => {
                let existing = self
                    .storage
                    .find_appointment_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Agendamento não encontrado"))?;
                if existing.status == "CONCLUIDO" {
                    return Err(AppError::validation(
                        "Atendimento concluído não pode ser editado.",
                    ));
                }
                if existing.status == "CANCELADO" {
                    return Err(AppError::validation(
                        "Agendamento cancelado não pode ser editado.",
                    ));
                }
                Some(existing)
            }
            None => None,
        };

        let clinic_agenda = self.load_clinic_agenda()?;
        let end_at = start_at + Duration::minutes(input.duration_min);
        let from_iso = to_iso_utc(start_at - Duration::hours(CONTEXT_WINDOW_HOURS));
        let to_iso = to_iso_utc(end_at + Duration::hours(CONTEXT_WINDOW_HOURS));
        let rows = self.storage.list_appointments_overlapping(&from_iso, &to_iso)?;
        let blocks = self.storage.list_schedule_blocks_overlapping(&from_iso, &to_iso)?;
        let others: Vec<&AppointmentDetailRow> = rows
            .iter()
            .filter(|r| Some(r.record.id) != editing_id)
            .collect();

        // 1) Paciente com outro agendamento no mesmo horário: conflito rígido (não é encaixe).
        for other in &others {
            if other.record.patient_id == patient_id
                && occupies_slot(&other.record.status)
                && intervals_overlap(
                    start_at,
                    input.duration_min,
                    other.record.start_at,
                    other.record.duration_min,
                )
            {
                let (os, oe) = status_date_time_lists(other);
                return Err(AppError::conflict(format!(
                    "Paciente já possui agendamento neste horário ({os}–{oe}) com {}.",
                    other.dentist_name
                )));
            }
        }

        // 2) Bloqueios de agenda: conflito rígido (não pode ser sobreposto por encaixe).
        for block in &blocks {
            if block_applies(block, dentist_id, chair_id)
                && start_at < block.end_at
                && block.start_at < end_at
            {
                let bs = to_display_tz(block.start_at).format("%H:%M").to_string();
                let be = to_display_tz(block.end_at).format("%H:%M").to_string();
                return Err(AppError::conflict(format!(
                    "Horário bloqueado: {} ({bs}–{be}).",
                    block.title
                )));
            }
        }

        // 3) Sobreposição com dentista/cadeira: bloqueia, salvo quando marcado como encaixe.
        let mut conflicts: Vec<AppointmentConflictDto> = Vec::new();
        let mut hard_reason: Option<String> = None;
        for other in &others {
            if !occupies_slot(&other.record.status)
                || !intervals_overlap(
                    start_at,
                    input.duration_min,
                    other.record.start_at,
                    other.record.duration_min,
                )
            {
                continue;
            }
            let (os, oe) = status_date_time_lists(other);
            if other.record.dentist_id == dentist_id {
                conflicts.push(AppointmentConflictDto {
                    kind: "DENTIST".into(),
                    id: other.record.id.to_string(),
                    label: format!("{} — {}", other.patient_name, other.dentist_name),
                    start_time: os.clone(),
                    end_time: oe.clone(),
                });
                if hard_reason.is_none() {
                    hard_reason = Some(format!(
                        "Conflito com a agenda de {} às {os} ({}). Marque como encaixe para sobrepor.",
                        other.dentist_name, other.patient_name
                    ));
                }
            }
            if chair_id.is_some() && other.record.chair_id == chair_id {
                let chair_name = other
                    .chair_name
                    .clone()
                    .unwrap_or_else(|| "Cadeira".to_string());
                conflicts.push(AppointmentConflictDto {
                    kind: "CHAIR".into(),
                    id: other.record.id.to_string(),
                    label: format!("{chair_name} — {}", other.patient_name),
                    start_time: os.clone(),
                    end_time: oe.clone(),
                });
                if hard_reason.is_none() {
                    hard_reason = Some(format!(
                        "Cadeira {chair_name} ocupada às {os} ({}). Marque como encaixe para sobrepor.",
                        other.patient_name
                    ));
                }
            }
        }
        if !input.fit_in {
            if let Some(msg) = hard_reason {
                return Err(AppError::conflict(msg));
            }
        }

        // 4) Fora do expediente/intervalo da clínica: permitido apenas como encaixe.
        if let Some(reason) = clinic_outside_reason(&clinic_agenda, start_at, input.duration_min) {
            if !input.fit_in {
                return Err(AppError::conflict(format!(
                    "Horário {reason}. Marque como encaixe para agendar mesmo assim."
                )));
            }
            let start_sp = to_display_tz(start_at);
            let end_sp = to_display_tz(end_at);
            conflicts.push(AppointmentConflictDto {
                kind: "OUTSIDE_HOURS".into(),
                id: String::new(),
                label: format!("Horário {reason}"),
                start_time: start_sp.format("%H:%M").to_string(),
                end_time: end_sp.format("%H:%M").to_string(),
            });
        }

        let time_changed = current.as_ref().is_some_and(|c| {
            c.start_at != start_at
                || c.duration_min != input.duration_min
                || c.dentist_id != dentist_id
                || c.chair_id != chair_id
        });
        let status = match &current {
            // Reagendamento/redimensionamento exige nova confirmação do paciente.
            Some(_) if time_changed => "AGENDADO".to_string(),
            Some(c) => c.status.clone(),
            None => {
                let raw = input.status.trim();
                if raw.is_empty() {
                    "AGENDADO".to_string()
                } else {
                    normalize_status(raw)?
                }
            }
        };

        let appt_id = editing_id.unwrap_or_else(Uuid::new_v4);
        let record = AppointmentRecord {
            id: appt_id,
            patient_id,
            dentist_id,
            chair_id,
            procedure_id,
            procedure_label: procedure_label.clone(),
            start_at,
            duration_min: input.duration_min,
            status: status.clone(),
            notes: notes.clone(),
            fit_in: input.fit_in,
            cancel_reason: current.as_ref().and_then(|c| c.cancel_reason.clone()),
            created_by: current
                .as_ref()
                .and_then(|c| c.created_by)
                .or(Some(actor.id)),
            created_at: current.as_ref().map(|c| c.created_at).unwrap_or(now),
            updated_at: now,
        };

        if let Some(cur) = &current {
            let unchanged = cur.patient_id == record.patient_id
                && cur.dentist_id == record.dentist_id
                && cur.chair_id == record.chair_id
                && cur.procedure_id == record.procedure_id
                && cur.procedure_label == record.procedure_label
                && cur.start_at == record.start_at
                && cur.duration_min == record.duration_min
                && cur.notes == record.notes
                && cur.fit_in == record.fit_in;
            if unchanged {
                return Ok(SaveAppointmentResult {
                    appointment: self.appointment_dto_with_conflicts(appt_id)?,
                    conflicts,
                });
            }
        }

        let start_sp = format_datetime_br(start_at);
        let suffix = if input.fit_in { " (encaixe)" } else { "" };
        let status_from = current
            .as_ref()
            .filter(|c| c.status != record.status)
            .map(|c| c.status.clone());
        let status_to = status_from.as_ref().map(|_| record.status.clone());

        let (history_action, summary, audit_action) = match &current {
            None => (
                "CREATED",
                format!(
                    "Consulta agendada: {} — {} em {start_sp}{suffix}",
                    patient.display_name(), dentist.nome
                ),
                AuditAction::Create,
            ),
            Some(_) if time_changed => (
                "RESCHEDULED",
                format!(
                    "Consulta reagendada: {} — {} para {start_sp}{suffix}",
                    patient.display_name(), dentist.nome
                ),
                AuditAction::Update,
            ),
            Some(_) => (
                "UPDATED",
                format!(
                    "Consulta atualizada: {} — {} em {start_sp}{suffix}",
                    patient.display_name(), dentist.nome
                ),
                AuditAction::Update,
            ),
        };

        let history = AppointmentHistoryRecord {
            id: Uuid::new_v4(),
            appointment_id: appt_id,
            action: history_action.into(),
            from_status: status_from,
            to_status: status_to,
            summary,
            changed_by: Some(actor.id),
            changed_by_name: Some(actor.display_name.clone()),
            created_at: now,
        };

        self.storage.save_appointment(&record, &history, current.is_none())?;

        let after = json!({
            "patient_id": record.patient_id.to_string(),
            "dentist_id": record.dentist_id.to_string(),
            "chair_id": record.chair_id.map(|u| u.to_string()),
            "procedure_id": record.procedure_id.map(|u| u.to_string()),
            "start_at": to_iso_utc(record.start_at),
            "duration_min": record.duration_min,
            "status": record.status,
            "fit_in": record.fit_in,
        });
        // Histórico clínico pode citar paciente/dentista; a auditoria registra só datas e ids (sem PII).
        let audit_summary = if current.is_none() {
            format!("Consulta agendada em {start_sp}{suffix}")
        } else if time_changed {
            format!("Consulta reagendada para {start_sp}{suffix}")
        } else {
            format!("Consulta atualizada em {start_sp}{suffix}")
        };
        let mut audit = self.make_audit(
            Some(&actor),
            audit_action,
            "appointment",
            Some(appt_id.to_string()),
            audit_summary,
        );
        if let Some(cur) = &current {
            audit.before_json = Some(
                json!({
                    "dentist_id": cur.dentist_id.to_string(),
                    "chair_id": cur.chair_id.map(|u| u.to_string()),
                    "start_at": to_iso_utc(cur.start_at),
                    "duration_min": cur.duration_min,
                    "status": cur.status,
                    "fit_in": cur.fit_in,
                })
                .to_string(),
            );
        }
        audit.after_json = Some(after.to_string());
        self.storage.append_audit(&audit)?;

        Ok(SaveAppointmentResult {
            appointment: self.appointment_dto_with_conflicts(appt_id)?,
            conflicts,
        })
    }

    pub fn set_appointment_status(
        &self,
        input: AppointmentStatusInput,
    ) -> AppResult<AppointmentDto> {
        let actor = self.require_permission(Permission::AgendaManage)?;
        let id = parse_uuid(&input.id, "Agendamento")?;
        let new_status = normalize_status(&input.status)?;
        let current = self
            .storage
            .find_appointment_by_id(id)?
            .ok_or_else(|| AppError::not_found("Agendamento não encontrado"))?;
        if current.status == new_status {
            return self.appointment_dto_with_conflicts(id);
        }
        if is_final_status(&current.status) {
            return Err(AppError::validation(match current.status.as_str() {
                "CONCLUIDO" => "Atendimento concluído não pode ter o status alterado.",
                _ => "Agendamento cancelado não pode ter o status alterado.",
            }));
        }
        if !allowed_status_transition(&current.status, &new_status) {
            return Err(AppError::validation(format!(
                "Transição de status não permitida: {} → {}",
                appointment_status_label(&current.status),
                appointment_status_label(&new_status)
            )));
        }
        let reason = opt_text(&input.reason, "Motivo do cancelamento", MAX_CANCEL_REASON_LEN)?;
        let now = self.now();
        let mut updated = current.clone();
        updated.status = new_status.clone();
        updated.updated_at = now;

        let (history_action, summary, audit_action) = if new_status == "CANCELADO" {
            updated.cancel_reason = reason.clone();
            (
                "CANCELLED",
                match &reason {
                    Some(r) => format!("Consulta cancelada: {r}"),
                    None => "Consulta cancelada".to_string(),
                },
                AuditAction::Cancel,
            )
        } else {
            (
                "STATUS_CHANGED",
                format!(
                    "Status alterado de {} para {}",
                    appointment_status_label(&current.status),
                    appointment_status_label(&new_status)
                ),
                AuditAction::Update,
            )
        };

        let history = AppointmentHistoryRecord {
            id: Uuid::new_v4(),
            appointment_id: id,
            action: history_action.into(),
            from_status: Some(current.status.clone()),
            to_status: Some(new_status.clone()),
            summary: summary.clone(),
            changed_by: Some(actor.id),
            changed_by_name: Some(actor.display_name.clone()),
            created_at: now,
        };
        self.storage.save_appointment(&updated, &history, false)?;

        // Histórico clínico guarda o motivo do cancelamento; a auditoria não duplica texto livre/PII.
        let audit_summary = if new_status == "CANCELADO" {
            "Consulta cancelada".to_string()
        } else {
            format!(
                "Status alterado de {} para {}",
                appointment_status_label(&current.status),
                appointment_status_label(&new_status)
            )
        };
        let mut audit = self.make_audit(
            Some(&actor),
            audit_action,
            "appointment",
            Some(id.to_string()),
            audit_summary,
        );
        audit.before_json = Some(json!({ "status": current.status }).to_string());
        audit.after_json = Some(
            json!({
                "status": updated.status,
                "start_at": to_iso_utc(updated.start_at),
                "fit_in": updated.fit_in,
                "has_cancel_reason": updated.cancel_reason.is_some(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.appointment_dto_with_conflicts(id)
    }

    pub fn list_appointment_history(
        &self,
        appointment_id: &str,
    ) -> AppResult<Vec<AppointmentHistoryDto>> {
        self.require_permission(Permission::AgendaView)?;
        let id = parse_uuid(appointment_id, "Agendamento")?;
        if self.storage.find_appointment_by_id(id)?.is_none() {
            return Err(AppError::not_found("Agendamento não encontrado"));
        }
        Ok(self
            .storage
            .list_appointment_history(id)?
            .into_iter()
            .map(history_to_dto)
            .collect())
    }

    pub fn save_schedule_block(&self, input: ScheduleBlockInput) -> AppResult<ScheduleBlockDto> {
        let actor = self.require_permission(Permission::AgendaManage)?;
        let now = self.now();
        let editing_id = opt_uuid(&input.id, "Bloqueio")?;
        let title = input.title.trim().to_string();
        validate_non_empty("Título do bloqueio", &title, MAX_BLOCK_TITLE_LEN)?;
        let dentist_id = opt_uuid(&input.dentist_id, "Dentista")?;
        let chair_id = opt_uuid(&input.chair_id, "Cadeira")?;
        if let Some(did) = dentist_id {
            let dentist = self
                .storage
                .find_dentist_by_id(did)?
                .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
            if !dentist.active {
                return Err(AppError::validation(
                    "Dentista inativo não pode receber bloqueios de agenda",
                ));
            }
        }
        if let Some(cid) = chair_id {
            let chair = self
                .storage
                .find_chair_by_id(cid)?
                .ok_or_else(|| AppError::not_found("Cadeira não encontrada"))?;
            if !chair.active {
                return Err(AppError::validation(
                    "Cadeira inativa não pode receber bloqueios de agenda",
                ));
            }
        }

        let start_date = parse_local_date(&input.start_date, "Data inicial")?;
        let (sh, sm) = parse_local_time(&input.start_time, "Hora inicial")?;
        let end_date = if input.end_date.trim().is_empty() {
            start_date
        } else {
            parse_local_date(&input.end_date, "Data final")?
        };
        let (eh, em) = parse_local_time(&input.end_time, "Hora final")?;
        let start_at = display_local_to_utc(start_date, sh, sm)?;
        let end_at = display_local_to_utc(end_date, eh, em)?;
        if end_at <= start_at {
            return Err(AppError::validation(
                "O término do bloqueio deve ser posterior ao início",
            ));
        }
        if end_at - start_at > Duration::days(BLOCK_MAX_DURATION_DAYS) {
            return Err(AppError::validation(
                "Um bloqueio de agenda pode durar no máximo 7 dias",
            ));
        }
        let recurrence = match input.recurrence.trim().to_uppercase().as_str() {
            "" | "NONE" => "NONE".to_string(),
            _ => {
                return Err(AppError::validation(
                    "Recorrência de bloqueio inválida (use NONE)",
                ))
            }
        };
        let notes = opt_text(&input.notes, "Observações", MAX_NOTES_LEN)?;

        let current = match editing_id {
            Some(id) => Some(
                self.storage
                    .find_schedule_block_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Bloqueio não encontrado"))?,
            ),
            None => None,
        };
        let record = ScheduleBlockRecord {
            id: editing_id.unwrap_or_else(Uuid::new_v4),
            dentist_id,
            chair_id,
            title: title.clone(),
            start_at,
            end_at,
            recurrence,
            notes,
            created_by: current
                .as_ref()
                .and_then(|c| c.created_by)
                .or(Some(actor.id)),
            created_at: current.as_ref().map(|c| c.created_at).unwrap_or(now),
            updated_at: now,
        };
        match &current {
            Some(_) => self.storage.update_schedule_block(&record)?,
            None => self.storage.insert_schedule_block(&record)?,
        }

        let start_sp = format_datetime_br(start_at);
        let end_sp = to_display_tz(end_at).format("%H:%M").to_string();
        let action = if current.is_some() {
            AuditAction::Update
        } else {
            AuditAction::Create
        };
        let mut audit = self.make_audit(
            Some(&actor),
            action,
            "schedule_block",
            Some(record.id.to_string()),
            format!(
                "{}: {start_sp} até {end_sp}",
                if current.is_some() {
                    "Bloqueio atualizado"
                } else {
                    "Bloqueio criado"
                }
            ),
        );
        let payload = json!({
            "dentist_id": record.dentist_id.map(|u| u.to_string()),
            "chair_id": record.chair_id.map(|u| u.to_string()),
            "start_at": to_iso_utc(record.start_at),
            "end_at": to_iso_utc(record.end_at),
            "recurrence": record.recurrence,
        })
        .to_string();
        if current.is_some() {
            audit.before_json = Some(payload.clone());
        }
        audit.after_json = Some(payload);
        self.storage.append_audit(&audit)?;

        let dentist_name = match record.dentist_id {
            Some(id) => self.storage.find_dentist_by_id(id)?.map(|d| d.nome),
            None => None,
        };
        let chair_name = match record.chair_id {
            Some(id) => self.storage.find_chair_by_id(id)?.map(|c| c.name),
            None => None,
        };
        Ok(block_to_dto(record, dentist_name, chair_name))
    }

    pub fn delete_schedule_block(&self, id: &str) -> AppResult<()> {
        let actor = self.require_permission(Permission::AgendaManage)?;
        let block_id = parse_uuid(id, "Bloqueio")?;
        let current = self
            .storage
            .find_schedule_block_by_id(block_id)?
            .ok_or_else(|| AppError::not_found("Bloqueio não encontrado"))?;
        self.storage.delete_schedule_block(block_id)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Delete,
            "schedule_block",
            Some(block_id.to_string()),
            "Bloqueio removido".to_string(),
        );
        audit.before_json = Some(
            json!({
                "dentist_id": current.dentist_id.map(|u| u.to_string()),
                "chair_id": current.chair_id.map(|u| u.to_string()),
                "start_at": to_iso_utc(current.start_at),
                "end_at": to_iso_utc(current.end_at),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(())
    }

    pub fn whatsapp_link(&self, phone: &str, message: &str) -> AppResult<WhatsappLinkDto> {
        self.require_permission(Permission::WhatsappUse)?;
        let (url, phone) = build_whatsapp_link(phone, message)?;
        Ok(WhatsappLinkDto { url, phone })
    }

    /// Ao abrir/copiar uma mensagem de WhatsApp, o usuário responde explicitamente se a
    /// consulta deve ser marcada como confirmada. Sempre registra auditoria (usuário, data,
    /// tipo e modelo usado); o status só muda com `mark_confirmed = true` e transição válida.
    pub fn register_whatsapp_contact(
        &self,
        input: AppointmentWhatsappInput,
    ) -> AppResult<AppointmentDto> {
        let actor = self.require_permission(Permission::WhatsappUse)?;
        self.require_permission(Permission::AgendaManage)?;
        let id = parse_uuid(&input.appointment_id, "Agendamento")?;
        let current = self
            .storage
            .find_appointment_by_id(id)?
            .ok_or_else(|| AppError::not_found("Agendamento não encontrado"))?;
        let kind = match input.kind.trim().to_uppercase().as_str() {
            "CONFIRMACAO" | "CONFIRM" => "CONFIRMACAO",
            "LEMBRETE" | "REMINDER" => "LEMBRETE",
            "REAGENDAMENTO" | "RESCHEDULE" => "REAGENDAMENTO",
            other => {
                return Err(AppError::validation(format!(
                    "Tipo de mensagem de WhatsApp inválido: {other}"
                )))
            }
        };
        let channel = match input.channel.trim().to_uppercase().as_str() {
            "OPEN" => "OPEN",
            "COPY" => "COPY",
            "LINK" => "LINK",
            other => {
                return Err(AppError::validation(format!(
                    "Canal de envio de WhatsApp inválido: {other}"
                )))
            }
        };
        let template_id = opt_uuid(&input.template_id, "Modelo")?;
        let template_title = match template_id {
            Some(tid) => self
                .storage
                .find_whatsapp_template_by_id(tid)?
                .map(|t| t.title),
            None => None,
        };
        let kind_label = match kind {
            "CONFIRMACAO" => "Confirmação",
            "LEMBRETE" => "Lembrete",
            _ => "Reagendamento",
        };
        let channel_label = match channel {
            "OPEN" => "abertura no WhatsApp",
            "COPY" => "cópia do link",
            _ => "geração de link",
        };
        let now = self.now();
        let mut updated = current.clone();
        let mut confirmed_now = false;
        let summary = if input.mark_confirmed {
            match current.status.as_str() {
                "CONFIRMADO" => format!(
                    "Mensagem de WhatsApp aberta ({kind_label}); consulta já estava confirmada"
                ),
                "AGENDADO" => {
                    updated.status = "CONFIRMADO".into();
                    updated.updated_at = now;
                    confirmed_now = true;
                    let history = AppointmentHistoryRecord {
                        id: Uuid::new_v4(),
                        appointment_id: id,
                        action: "WHATSAPP_CONFIRMED".into(),
                        from_status: Some(current.status.clone()),
                        to_status: Some("CONFIRMADO".into()),
                        summary: format!("Consulta confirmada via WhatsApp ({kind_label})"),
                        changed_by: Some(actor.id),
                        changed_by_name: Some(actor.display_name.clone()),
                        created_at: now,
                    };
                    self.storage.save_appointment(&updated, &history, false)?;
                    format!("Consulta confirmada via WhatsApp ({kind_label})")
                }
                other => {
                    return Err(AppError::validation(format!(
                        "Somente consultas agendadas podem ser confirmadas via WhatsApp (status atual: {}).",
                        appointment_status_label(other)
                    )))
                }
            }
        } else {
            format!(
                "Uso de mensagem de WhatsApp registrado ({kind_label}, {channel_label}); status mantido"
            )
        };

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "appointment",
            Some(id.to_string()),
            summary,
        );
        audit.before_json = Some(json!({ "status": current.status }).to_string());
        audit.after_json = Some(
            json!({
                "status": updated.status,
                "whatsapp_kind": kind,
                "whatsapp_channel": channel,
                "template_id": template_id.map(|u| u.to_string()),
                "template_title": template_title,
                "mark_confirmed": input.mark_confirmed,
                "confirmed_now": confirmed_now,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.appointment_dto_with_conflicts(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn whatsapp_link_normalizes_and_encodes() {
        let (url, phone) = build_whatsapp_link("(11) 98765-4321", "Olá, Ana! Consulta às 10:00.").unwrap();
        assert_eq!(phone, "5511987654321");
        assert_eq!(
            url,
            "https://wa.me/5511987654321?text=Ol%C3%A1%2C%20Ana%21%20Consulta%20%C3%A0s%2010%3A00."
        );
        // Número já com código do país é preservado.
        let (_, phone) = build_whatsapp_link("+55 (11) 98765-4321", "Oi").unwrap();
        assert_eq!(phone, "5511987654321");
        // Fixo com 10 dígitos também recebe 55.
        let (_, phone) = build_whatsapp_link("1130000000", "Oi").unwrap();
        assert_eq!(phone, "551130000000");
        // Inválidos.
        assert_eq!(build_whatsapp_link("123", "Oi").unwrap_err().code, "VALIDATION");
        assert_eq!(build_whatsapp_link("441234567890", "Oi").unwrap_err().code, "VALIDATION");
        assert_eq!(build_whatsapp_link("11987654321", "   ").unwrap_err().code, "VALIDATION");
        assert!(build_whatsapp_link("11987654321", &"a".repeat(1001)).is_err());
    }

    #[test]
    fn outside_reason_checks_hours_break_and_workdays() {
        let agenda = ClinicAgendaDto {
            day_start: "08:00".into(),
            day_end: "18:00".into(),
            slot_minutes: 30,
            work_days: vec![1, 2, 3, 4, 5],
            break_start: "12:00".into(),
            break_end: "13:00".into(),
        };
        // Quarta-feira 30/12/2026 10:00 em São Paulo = 13:00 UTC.
        let ok = display_local_to_utc(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(), 10, 0).unwrap();
        assert!(clinic_outside_reason(&agenda, ok, 30).is_none());

        let early = display_local_to_utc(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(), 7, 30).unwrap();
        let reason = clinic_outside_reason(&agenda, early, 30).unwrap();
        assert!(reason.contains("fora do expediente"), "{reason}");

        // Termina depois do expediente.
        let late = display_local_to_utc(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(), 17, 45).unwrap();
        assert!(clinic_outside_reason(&agenda, late, 30).is_some());

        // Intervalo de almoço.
        let lunch = display_local_to_utc(NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(), 12, 0).unwrap();
        let reason = clinic_outside_reason(&agenda, lunch, 30).unwrap();
        assert!(reason.contains("intervalo de pausa"), "{reason}");

        // Sábado não é dia de funcionamento.
        let sat = display_local_to_utc(NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(), 10, 0).unwrap();
        let reason = clinic_outside_reason(&agenda, sat, 30).unwrap();
        assert!(reason.contains("dia sem expediente"), "{reason}");
    }

    #[test]
    fn block_targeting_rules() {
        let base = Utc.with_ymd_and_hms(2026, 12, 30, 12, 0, 0).unwrap();
        let mk = |dentist: Option<Uuid>, chair: Option<Uuid>| ScheduleBlockRecord {
            id: Uuid::new_v4(),
            dentist_id: dentist,
            chair_id: chair,
            title: "Bloqueio".into(),
            start_at: base,
            end_at: base + Duration::hours(1),
            recurrence: "NONE".into(),
            notes: None,
            created_by: None,
            created_at: base,
            updated_at: base,
        };
        let d1 = Uuid::new_v4();
        let d2 = Uuid::new_v4();
        let c1 = Uuid::new_v4();
        let c2 = Uuid::new_v4();
        assert!(block_applies(&mk(None, None), d1, None));
        assert!(block_applies(&mk(Some(d1), None), d1, Some(c2)));
        assert!(!block_applies(&mk(Some(d1), None), d2, Some(c1)));
        assert!(block_applies(&mk(None, Some(c1)), d2, Some(c1)));
        assert!(!block_applies(&mk(None, Some(c1)), d2, Some(c2)));
        assert!(!block_applies(&mk(None, Some(c1)), d1, None));
        assert!(!block_applies(&mk(Some(d1), Some(c1)), d1, Some(c2)));
        assert!(block_applies(&mk(Some(d1), Some(c1)), d1, Some(c1)));
    }
}
