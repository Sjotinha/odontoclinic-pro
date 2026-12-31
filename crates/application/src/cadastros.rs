//! Casos de uso da Fase 2 (cadastros base): clínica, dentistas, cadeiras, usuários,
//! pacientes + alertas, tabelas de preço, procedimentos e resumo do painel.
//!
//! Toda validação, regra de permissão (RBAC) e auditoria vivem aqui — nunca no frontend.

use crate::core::AppCore;
use crate::ports::{
    ChairRecord, ClinicRecord, DentistRecord, PatientAlertRecord, PatientRecord, PriceTableItemRecord,
    PriceTableRecord, ProcedureRecord, UserRecord,
};
use crate::security::{crypto, vault};
use chrono::{Datelike, NaiveDate};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::cpf::Cpf;
use odontoclinic_domain::role::{Permission, Role};
use odontoclinic_shared::color::{ensure_contrast, normalize_hex_color};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::only_digits;
use odontoclinic_shared::text::names_equivalent;
use odontoclinic_shared::time::{display_local_to_utc, to_iso_utc, today_display};
use odontoclinic_shared::validation::{
    validate_cep, validate_email, validate_non_empty, validate_password, validate_uf,
};
use serde_json::json;
use std::collections::HashMap;
use uuid::Uuid;

const MAX_PRICE_CENTS: i64 = 100_000_000;
const ALERT_TYPES: [&str; 4] = ["ALERGIA", "CONDICAO", "MEDICAMENTO", "OUTRO"];
const ALERT_SEVERITIES: [&str; 3] = ["CRITICO", "ATENCAO", "INFO"];

// ---------------------------------------------------------------------------
// Helpers de validação/normalização
// ---------------------------------------------------------------------------

fn parse_uuid(raw: &str, label: &str) -> AppResult<Uuid> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::validation(format!("{label} inválido")))
}

fn opt_limited(raw: &str, label: &str, max: usize) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        Ok(None)
    } else if t.chars().count() > max {
        Err(AppError::validation(format!("{label} deve ter no máximo {max} caracteres")))
    } else {
        Ok(Some(t.to_string()))
    }
}

fn opt_email(raw: &str, label: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    validate_email(t).map_err(|e| AppError::validation(format!("{label}: {}", e.message)))?;
    Ok(Some(t.to_lowercase()))
}

fn opt_phone(raw: &str, label: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let digits = only_digits(t);
    if !(8..=13).contains(&digits.len()) {
        return Err(AppError::validation(format!(
            "{label} inválido: informe DDD + número (8 a 13 dígitos)"
        )));
    }
    Ok(Some(digits))
}

fn opt_cep(raw: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    validate_cep(t)?;
    Ok(Some(only_digits(t)))
}

fn opt_uf(raw: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    validate_uf(t)?;
    Ok(Some(t.to_uppercase()))
}

fn opt_cpf(raw: &str, label: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let cpf = Cpf::parse(t).map_err(|e| AppError::validation(format!("{label}: {}", e.message)))?;
    Ok(Some(cpf.digits().to_string()))
}

fn normalize_birth_date(raw: &str) -> AppResult<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let parsed = NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(t, "%d/%m/%Y"))
        .map_err(|_| AppError::validation("Data de nascimento inválida (use DD/MM/AAAA)"))?;
    if parsed > today_display() {
        return Err(AppError::validation("Data de nascimento não pode estar no futuro"));
    }
    if parsed.year() < 1900 {
        return Err(AppError::validation("Data de nascimento inválida"));
    }
    Ok(Some(parsed.format("%Y-%m-%d").to_string()))
}

/// Valida CNPJ (14 dígitos) ou CPF (11 dígitos) e devolve apenas os dígitos.
fn validate_cnpj_or_cpf(raw: &str) -> AppResult<String> {
    let digits = only_digits(raw);
    match digits.len() {
        11 => {
            let cpf = Cpf::parse(&digits).map_err(|e| AppError::validation(format!("CNPJ/CPF: {}", e.message)))?;
            Ok(cpf.digits().to_string())
        }
        14 => {
            if valid_cnpj(&digits) {
                Ok(digits)
            } else {
                Err(AppError::validation("CNPJ inválido (dígitos verificadores não conferem)"))
            }
        }
        _ => Err(AppError::validation("CNPJ/CPF deve conter 11 (CPF) ou 14 (CNPJ) dígitos")),
    }
}

fn valid_cnpj(digits: &str) -> bool {
    let nums: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if nums.len() != 14 || nums.iter().all(|&n| n == nums[0]) {
        return false;
    }
    const W1: [u32; 12] = [5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    const W2: [u32; 13] = [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    let dv = |len: usize, w: &[u32]| -> u32 {
        let sum: u32 = (0..len).map(|i| nums[i] * w[i]).sum();
        let r = sum % 11;
        if r < 2 {
            0
        } else {
            11 - r
        }
    };
    dv(12, &W1) == nums[12] && dv(13, &W2) == nums[13]
}

/// Cor usada como destaque visual (agenda/cadeira): exige contraste mínimo de 3:1 sobre branco.
fn normalize_accent_color(raw: &str, label: &str) -> AppResult<String> {
    let hex = normalize_hex_color(raw).map_err(|e| AppError::validation(format!("{label}: {}", e.message)))?;
    ensure_contrast(&hex, "#FFFFFF", 3.0, label)?;
    Ok(hex)
}

fn parse_hhmm(raw: &str, label: &str) -> AppResult<u32> {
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
        return Err(AppError::validation(format!("{label} deve estar entre 00:00 e 23:59")));
    }
    Ok(h * 60 + m)
}

fn normalize_address(input: ClinicAddressDto) -> AppResult<ClinicAddressDto> {
    let cep = opt_cep(&input.cep)?.unwrap_or_default();
    let uf = opt_uf(&input.uf)?.unwrap_or_default();
    Ok(ClinicAddressDto {
        cep,
        logradouro: opt_limited(&input.logradouro, "Logradouro", 160)?.unwrap_or_default(),
        numero: opt_limited(&input.numero, "Número", 20)?.unwrap_or_default(),
        complemento: opt_limited(&input.complemento, "Complemento", 80)?.unwrap_or_default(),
        bairro: opt_limited(&input.bairro, "Bairro", 80)?.unwrap_or_default(),
        cidade: opt_limited(&input.cidade, "Cidade", 80)?.unwrap_or_default(),
        uf,
    })
}

fn normalize_agenda(input: ClinicAgendaDto) -> AppResult<ClinicAgendaDto> {
    let start = parse_hhmm(&input.day_start, "Início do expediente")?;
    let end = parse_hhmm(&input.day_end, "Término do expediente")?;
    if end <= start {
        return Err(AppError::validation(
            "O término do expediente deve ser posterior ao início",
        ));
    }
    if !(10..=120).contains(&input.slot_minutes) || input.slot_minutes % 5 != 0 {
        return Err(AppError::validation(
            "Duração da consulta deve estar entre 10 e 120 minutos (múltiplo de 5)",
        ));
    }
    let mut days: Vec<u8> = input.work_days.iter().copied().filter(|d| *d <= 6).collect();
    days.sort_unstable();
    days.dedup();
    if days.is_empty() {
        return Err(AppError::validation("Selecione ao menos um dia de funcionamento"));
    }
    let break_start = input.break_start.trim().to_string();
    let break_end = input.break_end.trim().to_string();
    let (break_start, break_end) = match (break_start.is_empty(), break_end.is_empty()) {
        (true, true) => (String::new(), String::new()),
        (false, false) => {
            let bs = parse_hhmm(&break_start, "Início do intervalo")?;
            let be = parse_hhmm(&break_end, "Fim do intervalo")?;
            if be <= bs {
                return Err(AppError::validation("O fim do intervalo deve ser posterior ao início"));
            }
            if bs < start || be > end {
                return Err(AppError::validation(
                    "O intervalo deve estar dentro do expediente de funcionamento",
                ));
            }
            (break_start, break_end)
        }
        _ => {
            return Err(AppError::validation(
                "Informe início e fim do intervalo ou deixe ambos em branco",
            ))
        }
    };
    Ok(ClinicAgendaDto {
        day_start: input.day_start.trim().to_string(),
        day_end: input.day_end.trim().to_string(),
        slot_minutes: input.slot_minutes,
        work_days: days,
        break_start,
        break_end,
    })
}

// ---------------------------------------------------------------------------
// Mapeadores registro -> DTO
// ---------------------------------------------------------------------------

fn clinic_to_dto(r: ClinicRecord) -> ClinicSettingsDto {
    let endereco: ClinicAddressDto = serde_json::from_str(&r.endereco_json).unwrap_or_default();
    let agenda: ClinicAgendaDto = serde_json::from_str(&r.agenda_json).unwrap_or_default();
    ClinicSettingsDto {
        razao_social: r.razao_social,
        nome_fantasia: r.nome_fantasia,
        cnpj_cpf: r.cnpj_cpf.unwrap_or_default(),
        cro_cl: r.cro_cl.unwrap_or_default(),
        telefone: r.telefone.unwrap_or_default(),
        whatsapp: r.whatsapp.unwrap_or_default(),
        email: r.email.unwrap_or_default(),
        site: r.site.unwrap_or_default(),
        instagram: r.instagram.unwrap_or_default(),
        rodape_pdf: r.rodape_pdf.unwrap_or_default(),
        cor_pdf_hex: r.cor_pdf_hex.unwrap_or_else(|| "#2563EB".to_string()),
        endereco,
        agenda,
    }
}

pub(crate) fn dentist_to_dto(r: DentistRecord) -> DentistDto {
    DentistDto {
        id: r.id.to_string(),
        nome: r.nome,
        cro_numero: r.cro_numero.unwrap_or_default(),
        cro_uf: r.cro_uf.unwrap_or_default(),
        especialidade: r.especialidade.unwrap_or_default(),
        telefone: r.telefone.unwrap_or_default(),
        email: r.email.unwrap_or_default(),
        agenda_color: r.agenda_color,
        default_commission_bps: r.default_commission_bps,
        commission_basis: r.commission_basis,
        deduct_lab_fee: r.deduct_lab_fee,
        deduct_card_fee: r.deduct_card_fee,
        active: r.active,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

pub(crate) fn chair_to_dto(r: ChairRecord) -> ChairDto {
    ChairDto {
        id: r.id.to_string(),
        name: r.name,
        color: r.color,
        sort_order: r.sort_order,
        active: r.active,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn alert_to_dto(r: PatientAlertRecord) -> PatientAlertDto {
    PatientAlertDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        tipo: r.tipo,
        descricao: r.descricao,
        severidade: r.severidade,
        ativo: r.ativo,
        source: r.source,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn patient_to_dto(r: PatientRecord, alerts: Vec<PatientAlertRecord>) -> PatientDto {
    PatientDto {
        id: r.id.to_string(),
        nome_completo: r.nome_completo,
        nome_social: r.nome_social,
        cpf: r.cpf,
        rg: r.rg,
        data_nascimento: r.data_nascimento,
        sexo: r.sexo,
        estado_civil: r.estado_civil,
        profissao: r.profissao,
        telefone: r.telefone,
        whatsapp: r.whatsapp,
        email: r.email,
        cep: r.cep,
        logradouro: r.logradouro,
        numero: r.numero,
        complemento: r.complemento,
        bairro: r.bairro,
        cidade: r.cidade,
        uf: r.uf,
        responsavel_nome: r.responsavel_nome,
        responsavel_cpf: r.responsavel_cpf,
        responsavel_telefone: r.responsavel_telefone,
        price_table_id: r.price_table_id.map(|u| u.to_string()),
        price_table_name: r.price_table_name,
        origem: r.origem,
        notas_administrativas: r.notas_administrativas,
        active: r.active,
        archived_at: r.archived_at,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
        alerts: alerts.into_iter().map(alert_to_dto).collect(),
    }
}

fn price_table_to_dto(r: PriceTableRecord) -> PriceTableDto {
    PriceTableDto {
        id: r.id.to_string(),
        name: r.name,
        table_type: r.table_type,
        active: r.active,
        is_default: r.is_default,
        item_count: r.item_count,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn price_item_to_dto(r: PriceTableItemRecord) -> PriceTableItemDto {
    PriceTableItemDto {
        id: r.id.to_string(),
        price_table_id: r.price_table_id.to_string(),
        procedure_id: r.procedure_id.to_string(),
        procedure_name: r.procedure_name,
        procedure_category: r.procedure_category,
        procedure_code: r.procedure_code,
        default_duration_min: r.default_duration_min,
        price_cents: r.price_cents,
        lab_cost_cents: r.lab_cost_cents,
        commission_override_bps: r.commission_override_bps,
        active: r.active,
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn procedure_to_dto(r: ProcedureRecord) -> ProcedureDto {
    ProcedureDto {
        id: r.id.to_string(),
        category: r.category,
        code: r.code,
        name: r.name,
        description: r.description,
        default_duration_min: r.default_duration_min,
        active: r.active,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn user_audit_json(u: &UserRecord) -> String {
    json!({
        "role": u.role.as_str(),
        "active": u.active,
        "dentist_id": u.dentist_id.map(|d| d.to_string()),
    })
    .to_string()
}

impl AppCore {
    pub(crate) fn require_any_permission(&self, perms: &[Permission]) -> AppResult<UserRecord> {
        let user = self.require_authenticated()?;
        if perms.iter().any(|p| user.role.can(*p)) {
            Ok(user)
        } else {
            Err(AppError::forbidden("Seu perfil não tem permissão para esta operação"))
        }
    }

    /// Perfis que podem criar/editar alertas clínicos do paciente: precisam gerenciar pacientes
    /// E ter acesso clínico (administrador e dentista). Recepção não cria alertas clínicos.
    pub(crate) fn require_clinical_editor(&self) -> AppResult<UserRecord> {
        let user = self.require_authenticated()?;
        if user.role.can(Permission::PatientsManage) && user.role.can(Permission::PatientsViewClinical) {
            Ok(user)
        } else {
            Err(AppError::forbidden(
                "Seu perfil não tem permissão para gerenciar alertas clínicos",
            ))
        }
    }

    // -----------------------------------------------------------------------
    // Clínica
    // -----------------------------------------------------------------------

    pub fn get_clinic_settings(&self) -> AppResult<ClinicSettingsDto> {
        self.require_authenticated()?;
        let record = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        Ok(clinic_to_dto(record))
    }

    /// Atualiza os dados da clínica (apenas administrador) e sincroniza o nome no cofre.
    pub fn update_clinic_settings(&self, input: ClinicSettingsDto) -> AppResult<ClinicSettingsDto> {
        let actor = self.require_permission(Permission::SettingsClinicManage)?;
        validate_non_empty("Razão social", &input.razao_social, 160)?;
        validate_non_empty("Nome fantasia", &input.nome_fantasia, 120)?;

        let cnpj_raw = input.cnpj_cpf.trim();
        let cnpj_cpf = if cnpj_raw.is_empty() {
            None
        } else {
            Some(validate_cnpj_or_cpf(cnpj_raw)?)
        };
        let cro_cl = opt_limited(&input.cro_cl, "CRO/CL", 40)?;
        let telefone = opt_phone(&input.telefone, "Telefone")?;
        let whatsapp = opt_phone(&input.whatsapp, "WhatsApp")?;
        let email = opt_email(&input.email, "E-mail")?;
        let site = opt_limited(&input.site, "Site", 200)?;
        let instagram = opt_limited(&input.instagram, "Instagram", 200)?;
        let rodape_pdf = opt_limited(&input.rodape_pdf, "Rodapé do PDF", 500)?;
        let cor_pdf_hex = normalize_hex_color(&input.cor_pdf_hex).map_err(|e| AppError::validation(format!("Cor do PDF: {}", e.message)))?;
        let endereco = normalize_address(input.endereco)?;
        let agenda = normalize_agenda(input.agenda)?;

        let endereco_json = serde_json::to_string(&endereco).map_err(|_| AppError::internal("Falha ao serializar endereço"))?;
        let agenda_json = serde_json::to_string(&agenda).map_err(|_| AppError::internal("Falha ao serializar agenda"))?;
        let razao_social = input.razao_social.trim().to_string();
        let nome_fantasia = input.nome_fantasia.trim().to_string();

        let record = ClinicRecord {
            razao_social: razao_social.clone(),
            nome_fantasia: nome_fantasia.clone(),
            cnpj_cpf,
            cro_cl,
            endereco_json,
            telefone,
            whatsapp,
            email,
            site,
            instagram,
            rodape_pdf,
            cor_pdf_hex: Some(cor_pdf_hex),
            agenda_json,
        };

        // Sincroniza o nome exibido no login/sessão (cofre). Em caso de falha no banco, restaura o cofre.
        let mut vault_file = self.read_vault_required()?;
        let old_vault_json = self.storage.read_vault()?.unwrap_or_default();
        vault_file.clinic_name = Some(nome_fantasia.clone());
        let new_vault_json = vault_file.to_json_pretty()?;
        self.storage.write_vault(&new_vault_json)?;
        if let Err(e) = self.storage.save_clinic(&record) {
            let _ = self.storage.write_vault(&old_vault_json);
            return Err(e);
        }
        self.set_clinic_name_memory(nome_fantasia.clone());

        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "clinic",
            None,
            "Dados da clínica atualizados".to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(ClinicSettingsDto {
            razao_social,
            nome_fantasia,
            cnpj_cpf: record.cnpj_cpf.unwrap_or_default(),
            cro_cl: record.cro_cl.unwrap_or_default(),
            telefone: record.telefone.unwrap_or_default(),
            whatsapp: record.whatsapp.unwrap_or_default(),
            email: record.email.unwrap_or_default(),
            site: record.site.unwrap_or_default(),
            instagram: record.instagram.unwrap_or_default(),
            rodape_pdf: record.rodape_pdf.unwrap_or_default(),
            cor_pdf_hex: record.cor_pdf_hex.unwrap_or_else(|| "#2563EB".to_string()),
            endereco,
            agenda,
        })
    }

    // -----------------------------------------------------------------------
    // Dentistas
    // -----------------------------------------------------------------------

    pub fn list_dentists(&self) -> AppResult<Vec<DentistDto>> {
        self.require_authenticated()?;
        Ok(self.storage.list_dentists()?.into_iter().map(dentist_to_dto).collect())
    }

    pub fn save_dentist(&self, input: DentistInput) -> AppResult<DentistDto> {
        let actor = self.require_permission(Permission::SettingsClinicManage)?;
        validate_non_empty("Nome do dentista", &input.nome, 120)?;
        let cro_numero = opt_limited(&input.cro_numero, "Número do CRO", 20)?;
        let cro_uf = opt_uf(&input.cro_uf)?;
        let especialidade = opt_limited(&input.especialidade, "Especialidade", 120)?;
        let telefone = opt_phone(&input.telefone, "Telefone")?;
        let email = opt_email(&input.email, "E-mail")?;
        let agenda_color = normalize_accent_color(&input.agenda_color, "Cor na agenda")?;
        if !(0..=10_000).contains(&input.default_commission_bps) {
            return Err(AppError::validation(
                "Comissão padrão deve estar entre 0% e 100%",
            ));
        }
        let commission_basis = input.commission_basis.trim().to_uppercase();
        if !matches!(commission_basis.as_str(), "CASH" | "COMPETENCE") {
            return Err(AppError::validation(
                "Regime de comissão inválido (use CASH ou COMPETENCE)",
            ));
        }
        let nome = input.nome.trim().to_string();
        let now = self.now();

        let (record, action, summary) = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw_id) => {
                let id = parse_uuid(raw_id, "Dentista")?;
                let current = self
                    .storage
                    .find_dentist_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
                let rec = DentistRecord {
                    id,
                    nome: nome.clone(),
                    cro_numero,
                    cro_uf,
                    especialidade,
                    telefone,
                    email,
                    agenda_color,
                    default_commission_bps: input.default_commission_bps,
                    commission_basis,
                    deduct_lab_fee: input.deduct_lab_fee,
                    deduct_card_fee: input.deduct_card_fee,
                    active: input.active,
                    created_at: current.created_at,
                    updated_at: now,
                };
                self.storage.update_dentist(&rec)?;
                (rec, AuditAction::Update, "Dentista atualizado".to_string())
            }
            None => {
                let rec = DentistRecord {
                    id: Uuid::new_v4(),
                    nome: nome.clone(),
                    cro_numero,
                    cro_uf,
                    especialidade,
                    telefone,
                    email,
                    agenda_color,
                    default_commission_bps: input.default_commission_bps,
                    commission_basis,
                    deduct_lab_fee: input.deduct_lab_fee,
                    deduct_card_fee: input.deduct_card_fee,
                    active: input.active,
                    created_at: now,
                    updated_at: now,
                };
                self.storage.insert_dentist(&rec)?;
                (rec, AuditAction::Create, "Dentista cadastrado".to_string())
            }
        };

        let mut audit = self.make_audit(Some(&actor), action, "dentist", Some(record.id.to_string()), summary);
        audit.after_json = Some(
            json!({
                "cro": record.cro_numero,
                "active": record.active,
                "commission_bps": record.default_commission_bps,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(dentist_to_dto(record))
    }

    // -----------------------------------------------------------------------
    // Cadeiras
    // -----------------------------------------------------------------------

    pub fn list_chairs(&self) -> AppResult<Vec<ChairDto>> {
        self.require_authenticated()?;
        Ok(self.storage.list_chairs()?.into_iter().map(chair_to_dto).collect())
    }

    pub fn save_chair(&self, input: ChairInput) -> AppResult<ChairDto> {
        let actor = self.require_permission(Permission::SettingsClinicManage)?;
        validate_non_empty("Nome da cadeira", &input.name, 80)?;
        let name = input.name.trim().to_string();
        let color = normalize_accent_color(&input.color, "Cor da cadeira")?;
        if !(0..=9999).contains(&input.sort_order) {
            return Err(AppError::validation("Ordem deve estar entre 0 e 9999"));
        }

        let existing = self.storage.list_chairs()?;
        let editing_id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Cadeira")?),
            None => None,
        };
        if existing
            .iter()
            .any(|c| Some(c.id) != editing_id && c.name.trim().eq_ignore_ascii_case(&name))
        {
            return Err(AppError::conflict(format!("Já existe uma cadeira chamada \"{name}\"")));
        }

        let now = self.now();
        let (record, action, summary) = match editing_id {
            Some(id) => {
                let current = existing
                    .iter()
                    .find(|c| c.id == id)
                    .cloned()
                    .ok_or_else(|| AppError::not_found("Cadeira não encontrada"))?;
                let rec = ChairRecord {
                    id,
                    name: name.clone(),
                    color,
                    sort_order: input.sort_order,
                    active: input.active,
                    created_at: current.created_at,
                    updated_at: now,
                };
                self.storage.update_chair(&rec)?;
                (rec, AuditAction::Update, format!("Cadeira atualizada: {name}"))
            }
            None => {
                let rec = ChairRecord {
                    id: Uuid::new_v4(),
                    name: name.clone(),
                    color,
                    sort_order: input.sort_order,
                    active: input.active,
                    created_at: now,
                    updated_at: now,
                };
                self.storage.insert_chair(&rec)?;
                (rec, AuditAction::Create, format!("Cadeira cadastrada: {name}"))
            }
        };

        let audit = self.make_audit(Some(&actor), action, "chair", Some(record.id.to_string()), summary);
        self.storage.append_audit(&audit)?;
        Ok(chair_to_dto(record))
    }

    // -----------------------------------------------------------------------
    // Usuários (administração)
    // -----------------------------------------------------------------------

    pub fn list_users(&self) -> AppResult<Vec<AdminUserDto>> {
        let actor = self.require_permission(Permission::SettingsUsersManage)?;
        let dentists: HashMap<Uuid, String> = self
            .storage
            .list_dentists()?
            .into_iter()
            .map(|d| (d.id, d.nome))
            .collect();
        let users = self.storage.list_all_users()?;
        Ok(users
            .into_iter()
            .map(|u| AdminUserDto {
                id: u.id.to_string(),
                username: u.username,
                display_name: u.display_name,
                role: u.role.as_str().to_string(),
                dentist_id: u.dentist_id.map(|d| d.to_string()),
                dentist_name: u.dentist_id.and_then(|d| dentists.get(&d).cloned()),
                active: u.active,
                is_self: u.id == actor.id,
                created_at: to_iso_utc(u.created_at),
                updated_at: to_iso_utc(u.updated_at),
            })
            .collect())
    }

    fn resolve_user_dentist(&self, role: Role, dentist_id: Option<&str>) -> AppResult<Option<Uuid>> {
        let id_opt = match dentist_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Dentista")?),
            None => None,
        };
        if role == Role::Dentista {
            let did = id_opt.ok_or_else(|| AppError::validation("Selecione o dentista vinculado ao usuário"))?;
            let dentist = self
                .storage
                .find_dentist_by_id(did)?
                .ok_or_else(|| AppError::validation("Dentista vinculado não encontrado"))?;
            if !dentist.active {
                return Err(AppError::validation("O dentista vinculado está inativo"));
            }
            Ok(Some(did))
        } else {
            if id_opt.is_some() {
                return Err(AppError::validation(
                    "Somente usuários com perfil Dentista podem ser vinculados a um dentista",
                ));
            }
            Ok(None)
        }
    }

    pub fn create_user(&self, input: CreateUserInput) -> AppResult<AdminUserDto> {
        let actor = self.require_permission(Permission::SettingsUsersManage)?;
        validate_non_empty("Nome de exibição", &input.display_name, 120)?;
        let display_name = input.display_name.trim().to_string();
        let username = odontoclinic_shared::validation::normalize_username(&input.username)?;
        let role = Role::parse(&input.role)?;
        validate_password(&input.password)?;
        let dentist_id = self.resolve_user_dentist(role, input.dentist_id.as_deref())?;

        let all_users = self.storage.list_all_users()?;
        if all_users.iter().any(|u| u.username.eq_ignore_ascii_case(&username)) {
            return Err(AppError::conflict("Já existe um usuário com este nome de usuário"));
        }
        let vault_file = self.read_vault_required()?;
        if vault_file.password_slot_by_username(&username).is_some() {
            return Err(AppError::conflict("Já existe um usuário com este nome de usuário"));
        }
        let old_vault_json = self.storage.read_vault()?.unwrap_or_default();

        let now = self.now();
        let user_id = Uuid::new_v4();
        let password_hash = crypto::hash_password(&input.password, &self.kdf)?;
        let dek = self.clone_dek()?;
        let slot = vault::create_password_slot(
            user_id,
            &username,
            &display_name,
            role,
            &input.password,
            &dek,
            &self.kdf,
            now,
        )?;
        let mut new_vault = vault_file;
        new_vault.upsert_password_slot(slot);
        let new_vault_json = new_vault.to_json_pretty()?;

        let record = UserRecord {
            id: user_id,
            username: username.clone(),
            password_hash,
            display_name: display_name.clone(),
            role,
            dentist_id,
            active: true,
            created_at: now,
            updated_at: now,
        };

        // 1) grava o cofre com o novo slot; 2) insere o usuário no banco (rollback do cofre se falhar).
        self.storage.write_vault(&new_vault_json)?;
        if let Err(e) = self.storage.insert_user(&record) {
            let _ = self.storage.write_vault(&old_vault_json);
            return Err(e);
        }

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "user",
            Some(user_id.to_string()),
            format!("Usuário criado: {username} ({})", role.as_str()),
        );
        audit.after_json = Some(user_audit_json(&record));
        self.storage.append_audit(&audit)?;
        tracing::info!(code = "ADMIN_USER_CREATED", role = role.as_str());

        Ok(AdminUserDto {
            id: user_id.to_string(),
            username,
            display_name,
            role: role.as_str().to_string(),
            dentist_id: dentist_id.map(|d| d.to_string()),
            dentist_name: None,
            active: true,
            is_self: false,
            created_at: to_iso_utc(now),
            updated_at: to_iso_utc(now),
        })
    }

    pub fn update_user(&self, input: UpdateUserInput) -> AppResult<AdminUserDto> {
        let actor = self.require_permission(Permission::SettingsUsersManage)?;
        let id = parse_uuid(&input.id, "Usuário")?;
        let current = self
            .storage
            .find_user_by_id(id)?
            .ok_or_else(|| AppError::not_found("Usuário não encontrado"))?;
        validate_non_empty("Nome de exibição", &input.display_name, 120)?;
        let display_name = input.display_name.trim().to_string();
        let role = Role::parse(&input.role)?;
        let dentist_id = self.resolve_user_dentist(role, input.dentist_id.as_deref())?;
        let active = input.active;
        let is_self = id == actor.id;

        if is_self && !active {
            return Err(AppError::validation("Você não pode desativar o próprio usuário"));
        }
        if is_self && role != Role::Administrador {
            return Err(AppError::validation("Você não pode alterar o próprio perfil de acesso"));
        }
        if current.active
            && current.role == Role::Administrador
            && (!active || role != Role::Administrador)
            && self.storage.count_other_active_admins(id)? < 1
        {
            return Err(AppError::validation(
                "Não é possível desativar ou rebaixar o último administrador ativo",
            ));
        }

        let new_password = input.new_password.as_deref().filter(|s| !s.is_empty());
        let reactivating = !current.active && active;
        if reactivating && new_password.is_none() {
            return Err(AppError::validation("Defina uma nova senha para reativar o usuário"));
        }
        if let Some(pw) = new_password {
            validate_password(pw)?;
        }

        let old_vault_json = self.storage.read_vault()?.unwrap_or_default();
        let vault_file = self.read_vault_required()?;
        let now = self.now();

        let mut new_vault = vault_file;
        new_vault.update_user_metadata(id, &current.username, &display_name, role);
        if !active {
            // Conta desativada não pode autenticar: o slot de senha é removido do cofre.
            new_vault.remove_password_slot(id);
        }
        let new_hash = match new_password {
            Some(pw) => {
                let dek = self.clone_dek()?;
                let slot = vault::create_password_slot(
                    id,
                    &current.username,
                    &display_name,
                    role,
                    pw,
                    &dek,
                    &self.kdf,
                    now,
                )?;
                new_vault.upsert_password_slot(slot);
                Some(crypto::hash_password(pw, &self.kdf)?)
            }
            None => None,
        };
        let new_vault_json = new_vault.to_json_pretty()?;

        let updated = UserRecord {
            id,
            username: current.username.clone(),
            password_hash: new_hash.clone().unwrap_or_else(|| current.password_hash.clone()),
            display_name: display_name.clone(),
            role,
            dentist_id,
            active,
            created_at: current.created_at,
            updated_at: now,
        };

        // 1) cofre; 2) banco. Qualquer falha no banco restaura o cofre e o registro anterior.
        self.storage.write_vault(&new_vault_json)?;
        let mut db_result = self.storage.update_user_admin(&updated);
        if db_result.is_ok() {
            if let Some(hash) = &new_hash {
                db_result = self.storage.update_password_hash(id, hash);
            }
        }
        if let Err(e) = db_result {
            let _ = self.storage.write_vault(&old_vault_json);
            let _ = self.storage.update_user_admin(&current);
            let _ = self.storage.update_password_hash(id, &current.password_hash);
            return Err(e);
        }

        if is_self {
            self.update_session_user(|u| {
                u.display_name = display_name.clone();
                u.dentist_id = dentist_id;
            });
        }

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "user",
            Some(id.to_string()),
            format!("Usuário atualizado: {} ({})", current.username, role.as_str()),
        );
        audit.before_json = Some(user_audit_json(&current));
        audit.after_json = Some(user_audit_json(&updated));
        self.storage.append_audit(&audit)?;
        tracing::info!(code = "ADMIN_USER_UPDATED", role = role.as_str(), active);

        let dentist_name = match dentist_id {
            Some(did) => self.storage.find_dentist_by_id(did)?.map(|d| d.nome),
            None => None,
        };
        Ok(AdminUserDto {
            id: id.to_string(),
            username: current.username,
            display_name,
            role: role.as_str().to_string(),
            dentist_id: dentist_id.map(|d| d.to_string()),
            dentist_name,
            active,
            is_self,
            created_at: to_iso_utc(current.created_at),
            updated_at: to_iso_utc(now),
        })
    }

    // -----------------------------------------------------------------------
    // Pacientes e alertas
    // -----------------------------------------------------------------------

    pub fn list_patients(&self, filter: PatientFilter) -> AppResult<PatientListDto> {
        self.require_any_permission(&[Permission::PatientsViewAdmin, Permission::PatientsViewClinical])?;
        let status = filter.status.trim().to_lowercase();
        let status = if status.is_empty() { "active".to_string() } else { status };
        if !matches!(status.as_str(), "active" | "archived" | "all") {
            return Err(AppError::validation("Filtro de situação inválido"));
        }
        let query = filter.query.trim();
        let query_opt = if query.is_empty() { None } else { Some(query) };
        let rows = self.storage.list_patients(query_opt, &status)?;
        let (active_total, archived_total) = self.storage.count_patients()?;
        let items: Vec<PatientSummaryDto> = rows
            .into_iter()
            .map(|r| PatientSummaryDto {
                id: r.id.to_string(),
                nome_completo: r.nome_completo,
                nome_social: r.nome_social,
                cpf: r.cpf,
                data_nascimento: r.data_nascimento,
                telefone: r.telefone,
                whatsapp: r.whatsapp,
                email: r.email,
                price_table_id: r.price_table_id.map(|u| u.to_string()),
                price_table_name: r.price_table_name,
                active: r.active,
                archived_at: r.archived_at,
                created_at: to_iso_utc(r.created_at),
                alert_count: r.alert_count,
                critical_alert_count: r.critical_alert_count,
            })
            .collect();
        let total = items.len() as i64;
        Ok(PatientListDto { items, total, active_total, archived_total })
    }

    pub fn get_patient(&self, id: &str) -> AppResult<PatientDto> {
        let actor = self.require_any_permission(&[Permission::PatientsViewAdmin, Permission::PatientsViewClinical])?;
        let patient_id = parse_uuid(id, "Paciente")?;
        let record = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        let full_clinical = actor.role.can(Permission::PatientsViewClinical);
        let basic_alerts = actor.role.can(Permission::PatientsViewAlertsBasic);
        let alerts = self
            .storage
            .list_patient_alerts(patient_id)?
            .into_iter()
            .filter(|a| full_clinical || (basic_alerts && a.ativo && a.severidade == "CRITICO"))
            .collect();
        self.log_patient_access(&actor, patient_id, AuditAction::View, "Dados do paciente visualizados")?;
        Ok(patient_to_dto(record, alerts))
    }

    /// Monta a saudação padrão para contato via WhatsApp na ficha do paciente e registra
    /// auditoria de uso (usuário, data, canal e paciente). Não altera dados clínicos.
    pub fn register_patient_whatsapp_contact(
        &self,
        input: PatientWhatsappInput,
    ) -> AppResult<PatientWhatsappResultDto> {
        let actor = self.require_permission(Permission::WhatsappUse)?;
        self.require_any_permission(&[Permission::PatientsViewAdmin, Permission::PatientsViewClinical])?;
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let record = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !record.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber mensagem de WhatsApp",
            ));
        }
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
        let channel_label = match channel {
            "OPEN" => "abertura no WhatsApp",
            "COPY" => "cópia do link",
            _ => "geração de link",
        };
        let phone_raw = record
            .whatsapp
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| record.telefone.as_deref().map(str::trim).filter(|s| !s.is_empty()))
            .ok_or_else(|| {
                AppError::validation(
                    "Paciente sem WhatsApp ou telefone cadastrado para contato",
                )
            })?;
        let clinic_name = self
            .storage
            .load_clinic()?
            .map(|c| c.nome_fantasia.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "nossa clínica".to_string());
        let patient_name = record.display_name().to_string();
        let first_name = patient_name.split_whitespace().next().unwrap_or(patient_name.as_str());
        let message = format!(
            "Olá, {first_name}! Aqui é da {clinic_name}. Podemos ajudar com seu atendimento odontológico?"
        );
        let (url, phone) = crate::agenda::build_whatsapp_link(phone_raw, &message)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::View,
            "patient_whatsapp",
            Some(patient_id.to_string()),
            format!("Uso de mensagem de WhatsApp registrado na ficha do paciente ({channel_label})"),
        );
        audit.after_json = Some(
            json!({
                "patient_id": patient_id.to_string(),
                "whatsapp_channel": channel,
                "phone": phone,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(PatientWhatsappResultDto {
            patient_id: patient_id.to_string(),
            patient_name,
            phone,
            message,
            url,
        })
    }

    pub fn save_patient(&self, input: PatientInput) -> AppResult<PatientDto> {
        let actor = self.require_permission(Permission::PatientsManage)?;
        validate_non_empty("Nome completo", &input.nome_completo, 140)?;
        let nome_completo = input.nome_completo.trim().to_string();
        let nome_social = opt_limited(&input.nome_social, "Nome social", 140)?;
        let cpf = opt_cpf(&input.cpf, "CPF")?;
        let rg = opt_limited(&input.rg, "RG", 30)?;
        let data_nascimento = normalize_birth_date(&input.data_nascimento)?;
        let sexo = opt_limited(&input.sexo, "Sexo", 30)?;
        let estado_civil = opt_limited(&input.estado_civil, "Estado civil", 30)?;
        let profissao = opt_limited(&input.profissao, "Profissão", 80)?;
        let telefone = opt_phone(&input.telefone, "Telefone")?;
        let whatsapp = opt_phone(&input.whatsapp, "WhatsApp")?;
        let email = opt_email(&input.email, "E-mail")?;
        let cep = opt_cep(&input.cep)?;
        let logradouro = opt_limited(&input.logradouro, "Logradouro", 160)?;
        let numero = opt_limited(&input.numero, "Número", 20)?;
        let complemento = opt_limited(&input.complemento, "Complemento", 80)?;
        let bairro = opt_limited(&input.bairro, "Bairro", 80)?;
        let cidade = opt_limited(&input.cidade, "Cidade", 80)?;
        let uf = opt_uf(&input.uf)?;
        let responsavel_nome = opt_limited(&input.responsavel_nome, "Nome do responsável", 140)?;
        let responsavel_cpf = opt_cpf(&input.responsavel_cpf, "CPF do responsável")?;
        let responsavel_telefone = opt_phone(&input.responsavel_telefone, "Telefone do responsável")?;
        let origem = opt_limited(&input.origem, "Origem", 60)?;
        let notas_administrativas = opt_limited(&input.notas_administrativas, "Notas administrativas", 2000)?;
        if nome_completo.chars().count() < 2 {
            return Err(AppError::validation("Nome completo inválido"));
        }
        if let Some(ref birth) = data_nascimento {
            let b = NaiveDate::parse_from_str(birth, "%Y-%m-%d")
                .map_err(|_| AppError::validation("Data de nascimento inválida"))?;
            let today = today_display();
            let age = today.year()
                - b.year()
                - if (today.month(), today.day()) < (b.month(), b.day()) { 1 } else { 0 };
            if age < 18 {
                if responsavel_nome.as_deref().map(str::trim).unwrap_or("").is_empty() {
                    return Err(AppError::validation(
                        "Paciente menor de idade exige nome do responsável legal",
                    ));
                }
                if responsavel_telefone.as_deref().map(str::trim).unwrap_or("").is_empty() {
                    return Err(AppError::validation(
                        "Paciente menor de idade exige telefone do responsável legal",
                    ));
                }
            }
        }

        let price_table_id = match input.price_table_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let tid = parse_uuid(raw, "Tabela de preços")?;
                let table = self
                    .storage
                    .find_price_table_by_id(tid)?
                    .ok_or_else(|| AppError::validation("Tabela de preços selecionada não existe"))?;
                if !table.active {
                    return Err(AppError::validation("Tabela de preços selecionada está inativa"));
                }
                Some(tid)
            }
            None => None,
        };

        let now = self.now();
        let editing_id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Paciente")?),
            None => None,
        };
        let exclude = editing_id;

        if let Some(ref cpf_digits) = cpf {
            if let Some((_other_id, other_name)) = self.storage.find_patient_by_cpf(cpf_digits, exclude)? {
                return Err(AppError::conflict(format!(
                    "Já existe um paciente cadastrado com este CPF: {other_name}"
                )));
            }
        }
        if let Some(ref birth) = data_nascimento {
            if let Some((_other_id, other_name)) = self
                .storage
                .find_patient_by_name_and_birth(&nome_completo, birth, exclude)?
            {
                return Err(AppError::conflict(format!(
                    "Já existe um paciente cadastrado com este nome e data de nascimento: {other_name}. Confira a ficha antes de cadastrar novamente."
                )));
            }
        }

        let (patient_id, is_create) = match editing_id {
            Some(id) => {
                let current = self
                    .storage
                    .find_patient_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
                if !current.active {
                    return Err(AppError::validation(
                        "Paciente arquivado. Restaure o cadastro antes de editar.",
                    ));
                }
                (id, false)
            }
            None => (Uuid::new_v4(), true),
        };

        let record = PatientRecord {
            id: patient_id,
            nome_completo: nome_completo.clone(),
            nome_social,
            cpf,
            rg,
            data_nascimento,
            sexo,
            estado_civil,
            profissao,
            telefone,
            whatsapp,
            email,
            cep,
            logradouro,
            numero,
            complemento,
            bairro,
            cidade,
            uf,
            responsavel_nome,
            responsavel_cpf,
            responsavel_telefone,
            price_table_id,
            price_table_name: None,
            origem,
            notas_administrativas,
            active: true,
            archived_at: None,
            created_at: now,
            updated_at: now,
        };

        if is_create {
            self.storage.insert_patient(&record)?;
        } else {
            self.storage.update_patient(&record)?;
        }

        // A auditoria nunca recebe nome/CPF ou outros dados do paciente; o vínculo é o entity_id.
        let action = if is_create { AuditAction::Create } else { AuditAction::Update };
        let summary = if is_create {
            "Paciente cadastrado"
        } else {
            "Cadastro do paciente atualizado"
        };
        let audit = self.make_audit(Some(&actor), action, "patient", Some(patient_id.to_string()), summary);
        self.storage.append_audit(&audit)?;

        self.get_patient(&patient_id.to_string())
    }

    pub fn set_patient_archived(&self, id: &str, archived: bool) -> AppResult<PatientDto> {
        let actor = self.require_permission(Permission::PatientsArchive)?;
        let patient_id = parse_uuid(id, "Paciente")?;
        let current = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if archived && !current.active {
            return Err(AppError::conflict("Paciente já está arquivado"));
        }
        if !archived && current.active {
            return Err(AppError::conflict("Paciente já está ativo"));
        }
        let now = self.now();
        self.storage.set_patient_archived(patient_id, archived, now)?;
        let (action, summary) = if archived {
            (AuditAction::Archive, "Paciente arquivado")
        } else {
            (AuditAction::Update, "Paciente restaurado")
        };
        let audit = self.make_audit(Some(&actor), action, "patient", Some(patient_id.to_string()), summary);
        self.storage.append_audit(&audit)?;
        self.get_patient(id)
    }

    pub fn save_patient_alert(&self, input: PatientAlertInput) -> AppResult<PatientAlertDto> {
        let actor = self.require_clinical_editor()?;
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado. Restaure o cadastro antes de editar alertas.",
            ));
        }
        let tipo = input.tipo.trim().to_uppercase();
        if !ALERT_TYPES.contains(&tipo.as_str()) {
            return Err(AppError::validation("Tipo de alerta inválido"));
        }
        let severidade = input.severidade.trim().to_uppercase();
        if !ALERT_SEVERITIES.contains(&severidade.as_str()) {
            return Err(AppError::validation("Severidade do alerta inválida"));
        }
        validate_non_empty("Descrição do alerta", &input.descricao, 500)?;
        let descricao = input.descricao.trim().to_string();
        let now = self.now();

        let editing_id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Alerta")?),
            None => None,
        };

        let (record, action, summary) = match editing_id {
            Some(alert_id) => {
                let current = self
                    .storage
                    .find_patient_alert_by_id(alert_id)?
                    .ok_or_else(|| AppError::not_found("Alerta não encontrado"))?;
                if current.patient_id != patient_id {
                    return Err(AppError::validation("O alerta não pertence ao paciente informado"));
                }
                let rec = PatientAlertRecord {
                    id: alert_id,
                    patient_id,
                    tipo: tipo.clone(),
                    descricao,
                    severidade: severidade.clone(),
                    ativo: input.ativo,
                    source: current.source,
                    created_by: current.created_by,
                    created_at: current.created_at,
                    updated_at: now,
                };
                self.storage.update_patient_alert(&rec)?;
                (
                    rec,
                    AuditAction::Update,
                    format!("Alerta {tipo} ({severidade}) atualizado"),
                )
            }
            None => {
                let rec = PatientAlertRecord {
                    id: Uuid::new_v4(),
                    patient_id,
                    tipo: tipo.clone(),
                    descricao,
                    severidade: severidade.clone(),
                    ativo: input.ativo,
                    source: "MANUAL".to_string(),
                    created_by: Some(actor.id),
                    created_at: now,
                    updated_at: now,
                };
                self.storage.insert_patient_alert(&rec)?;
                (
                    rec,
                    AuditAction::Create,
                    format!("Alerta {tipo} ({severidade}) adicionado"),
                )
            }
        };

        let mut audit = self.make_audit(Some(&actor), action, "patient_alert", Some(record.id.to_string()), summary);
        audit.after_json = Some(json!({ "patient_id": patient_id.to_string(), "tipo": tipo, "severidade": severidade, "ativo": record.ativo }).to_string());
        self.storage.append_audit(&audit)?;
        Ok(alert_to_dto(record))
    }

    pub fn set_patient_alert_active(&self, alert_id: &str, active: bool) -> AppResult<PatientAlertDto> {
        let actor = self.require_clinical_editor()?;
        let id = parse_uuid(alert_id, "Alerta")?;
        let current = self
            .storage
            .find_patient_alert_by_id(id)?
            .ok_or_else(|| AppError::not_found("Alerta não encontrado"))?;
        if self.storage.find_patient_by_id(current.patient_id)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let now = self.now();
        let rec = PatientAlertRecord {
            ativo: active,
            updated_at: now,
            ..current
        };
        self.storage.update_patient_alert(&rec)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "patient_alert",
            Some(id.to_string()),
            format!(
                "Alerta {} {}",
                rec.tipo,
                if active { "reativado" } else { "desativado" }
            ),
        );
        self.storage.append_audit(&audit)?;
        Ok(alert_to_dto(rec))
    }

    // -----------------------------------------------------------------------
    // Tabelas de preço, itens e procedimentos
    // -----------------------------------------------------------------------

    pub fn list_price_tables(&self) -> AppResult<Vec<PriceTableDto>> {
        self.require_permission(Permission::PriceTablesView)?;
        Ok(self.storage.list_price_tables()?.into_iter().map(price_table_to_dto).collect())
    }

    pub fn get_price_table(&self, id: &str) -> AppResult<PriceTableDetailDto> {
        self.require_permission(Permission::PriceTablesView)?;
        let table_id = parse_uuid(id, "Tabela de preços")?;
        let table = self
            .storage
            .find_price_table_by_id(table_id)?
            .ok_or_else(|| AppError::not_found("Tabela de preços não encontrada"))?;
        let items = self.storage.list_price_table_items(table_id)?;
        Ok(PriceTableDetailDto {
            table: price_table_to_dto(table),
            items: items.into_iter().map(price_item_to_dto).collect(),
        })
    }

    pub fn save_price_table(&self, input: PriceTableInput) -> AppResult<PriceTableDto> {
        let actor = self.require_permission(Permission::PriceTablesManage)?;
        validate_non_empty("Nome da tabela de preços", &input.name, 100)?;
        let name = input.name.trim().to_string();
        let table_type = input.table_type.trim().to_uppercase();
        if !matches!(table_type.as_str(), "PARTICULAR" | "CONVENIO") {
            return Err(AppError::validation("Tipo de tabela inválido (use PARTICULAR ou CONVENIO)"));
        }
        let all = self.storage.list_price_tables()?;
        let editing_id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Tabela de preços")?),
            None => None,
        };
        // Nome único sem diferenciar maiúsculas/minúsculas nem acentos ("Convênio" = "convenio").
        if all
            .iter()
            .any(|t| Some(t.id) != editing_id && names_equivalent(&t.name, &name))
        {
            return Err(AppError::conflict(format!("Já existe uma tabela de preços chamada \"{name}\"")));
        }

        let now = self.now();
        let record = match editing_id {
            Some(id) => {
                let current = all
                    .iter()
                    .find(|t| t.id == id)
                    .cloned()
                    .ok_or_else(|| AppError::not_found("Tabela de preços não encontrada"))?;
                if current.is_default && !input.active {
                    return Err(AppError::validation(
                        "A tabela padrão não pode ser desativada. Defina outra tabela como padrão primeiro.",
                    ));
                }
                let rec = PriceTableRecord {
                    id,
                    name: name.clone(),
                    table_type: table_type.clone(),
                    active: input.active,
                    is_default: current.is_default,
                    item_count: current.item_count,
                    created_at: current.created_at,
                    updated_at: now,
                };
                self.storage.update_price_table(&rec)?;
                let audit = self.make_audit(
                    Some(&actor),
                    AuditAction::Update,
                    "price_table",
                    Some(id.to_string()),
                    format!("Tabela de preços atualizada: {name}"),
                );
                self.storage.append_audit(&audit)?;
                rec
            }
            None => {
                let rec = PriceTableRecord {
                    id: Uuid::new_v4(),
                    name: name.clone(),
                    table_type,
                    active: input.active,
                    is_default: false,
                    item_count: 0,
                    created_at: now,
                    updated_at: now,
                };
                self.storage.insert_price_table(&rec)?;
                let audit = self.make_audit(
                    Some(&actor),
                    AuditAction::Create,
                    "price_table",
                    Some(rec.id.to_string()),
                    format!("Tabela de preços criada: {name}"),
                );
                self.storage.append_audit(&audit)?;
                rec
            }
        };
        Ok(price_table_to_dto(record))
    }

    pub fn set_default_price_table(&self, id: &str) -> AppResult<Vec<PriceTableDto>> {
        let actor = self.require_permission(Permission::PriceTablesManage)?;
        let table_id = parse_uuid(id, "Tabela de preços")?;
        let table = self
            .storage
            .find_price_table_by_id(table_id)?
            .ok_or_else(|| AppError::not_found("Tabela de preços não encontrada"))?;
        if !table.active {
            return Err(AppError::validation(
                "Ative a tabela de preços antes de defini-la como padrão",
            ));
        }
        self.storage.set_default_price_table(table_id, self.now())?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "price_table",
            Some(table_id.to_string()),
            format!("Tabela de preços definida como padrão: {}", table.name),
        );
        self.storage.append_audit(&audit)?;
        self.list_price_tables()
    }

    pub fn upsert_price_table_item(&self, input: PriceTableItemInput) -> AppResult<PriceTableItemDto> {
        let actor = self.require_permission(Permission::PriceTablesManage)?;
        let table_id = parse_uuid(&input.table_id, "Tabela de preços")?;
        let procedure_id = parse_uuid(&input.procedure_id, "Procedimento")?;
        if !(0..=MAX_PRICE_CENTS).contains(&input.price_cents) {
            return Err(AppError::validation(
                "Preço inválido: informe um valor entre R$ 0,00 e R$ 1.000.000,00",
            ));
        }
        if let Some(lab) = input.lab_cost_cents {
            if !(0..=MAX_PRICE_CENTS).contains(&lab) {
                return Err(AppError::validation("Custo de laboratório inválido"));
            }
        }
        if let Some(bps) = input.commission_override_bps {
            if !(0..=10_000).contains(&bps) {
                return Err(AppError::validation(
                    "Comissão específica deve estar entre 0% e 100%",
                ));
            }
        }
        let table = self
            .storage
            .find_price_table_by_id(table_id)?
            .ok_or_else(|| AppError::not_found("Tabela de preços não encontrada"))?;
        let procedure = self
            .storage
            .find_procedure_by_id(procedure_id)?
            .ok_or_else(|| AppError::not_found("Procedimento não encontrado"))?;
        if !procedure.active {
            return Err(AppError::validation("Procedimento inativo não pode ser incluído em tabelas"));
        }
        let now = self.now();

        let (item_id, action, summary) = match self.storage.find_price_table_item(table_id, procedure_id)? {
            Some(existing) => {
                let rec = PriceTableItemRecord {
                    price_cents: input.price_cents,
                    lab_cost_cents: input.lab_cost_cents,
                    commission_override_bps: input.commission_override_bps,
                    active: input.active,
                    updated_at: now,
                    ..existing.clone()
                };
                self.storage.update_price_table_item(&rec)?;
                (
                    rec.id,
                    AuditAction::Update,
                    format!("Preço atualizado: {} na tabela {}", procedure.name, table.name),
                )
            }
            None => {
                let rec = PriceTableItemRecord {
                    id: Uuid::new_v4(),
                    price_table_id: table_id,
                    procedure_id,
                    procedure_name: procedure.name.clone(),
                    procedure_category: procedure.category.clone(),
                    procedure_code: procedure.code.clone(),
                    default_duration_min: procedure.default_duration_min,
                    price_cents: input.price_cents,
                    lab_cost_cents: input.lab_cost_cents,
                    commission_override_bps: input.commission_override_bps,
                    active: input.active,
                    updated_at: now,
                };
                self.storage.insert_price_table_item(&rec)?;
                (
                    rec.id,
                    AuditAction::Create,
                    format!("Procedimento incluído na tabela {}: {}", table.name, procedure.name),
                )
            }
        };

        let audit = self.make_audit(Some(&actor), action, "price_table_item", Some(item_id.to_string()), summary);
        self.storage.append_audit(&audit)?;

        let saved = self
            .storage
            .find_price_item_by_id(item_id)?
            .ok_or_else(|| AppError::not_found("Item da tabela de preços não encontrado"))?;
        Ok(price_item_to_dto(saved))
    }

    pub fn remove_price_table_item(&self, item_id: &str) -> AppResult<()> {
        let actor = self.require_permission(Permission::PriceTablesManage)?;
        let id = parse_uuid(item_id, "Item da tabela de preços")?;
        let item = self
            .storage
            .find_price_item_by_id(id)?
            .ok_or_else(|| AppError::not_found("Item da tabela de preços não encontrado"))?;
        self.storage.delete_price_table_item(id)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Delete,
            "price_table_item",
            Some(id.to_string()),
            format!("Procedimento removido da tabela de preços: {}", item.procedure_name),
        );
        self.storage.append_audit(&audit)?;
        Ok(())
    }

    pub fn list_procedures(&self, include_inactive: bool) -> AppResult<Vec<ProcedureDto>> {
        self.require_permission(Permission::PriceTablesView)?;
        Ok(self
            .storage
            .list_procedures(include_inactive)?
            .into_iter()
            .map(procedure_to_dto)
            .collect())
    }

    pub fn save_procedure(&self, input: ProcedureInput) -> AppResult<ProcedureDto> {
        let actor = self.require_permission(Permission::PriceTablesManage)?;
        validate_non_empty("Categoria", &input.category, 60)?;
        validate_non_empty("Nome do procedimento", &input.name, 120)?;
        let category = input.category.trim().to_string();
        let name = input.name.trim().to_string();
        let code = opt_limited(&input.code, "Código", 20)?.map(|c| c.to_uppercase());
        let description = opt_limited(&input.description, "Descrição", 1000)?;
        if !(5..=600).contains(&input.default_duration_min) {
            return Err(AppError::validation(
                "Duração padrão deve estar entre 5 e 600 minutos",
            ));
        }
        let editing_id = match input.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Procedimento")?),
            None => None,
        };
        if self.storage.find_procedure_by_name(&category, &name, editing_id)?.is_some() {
            return Err(AppError::conflict(format!(
                "Já existe um procedimento \"{name}\" nesta categoria"
            )));
        }
        let now = self.now();
        let (record, action, summary) = match editing_id {
            Some(id) => {
                let current = self
                    .storage
                    .find_procedure_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Procedimento não encontrado"))?;
                let rec = ProcedureRecord {
                    id,
                    category,
                    code,
                    name: name.clone(),
                    description,
                    default_duration_min: input.default_duration_min,
                    active: input.active,
                    created_at: current.created_at,
                    updated_at: now,
                };
                self.storage.update_procedure(&rec)?;
                (rec, AuditAction::Update, format!("Procedimento atualizado: {name}"))
            }
            None => {
                let rec = ProcedureRecord {
                    id: Uuid::new_v4(),
                    category,
                    code,
                    name: name.clone(),
                    description,
                    default_duration_min: input.default_duration_min,
                    active: input.active,
                    created_at: now,
                    updated_at: now,
                };
                self.storage.insert_procedure(&rec)?;
                (rec, AuditAction::Create, format!("Procedimento cadastrado: {name}"))
            }
        };
        let audit = self.make_audit(Some(&actor), action, "procedure", Some(record.id.to_string()), summary);
        self.storage.append_audit(&audit)?;
        Ok(procedure_to_dto(record))
    }

    // -----------------------------------------------------------------------
    // Painel
    // -----------------------------------------------------------------------

    pub fn dashboard_summary(&self) -> AppResult<DashboardSummaryDto> {
        self.require_permission(Permission::DashboardView)?;
        let today = odontoclinic_shared::time::to_display_tz(self.now()).date_naive();
        let tomorrow = today
            .succ_opt()
            .ok_or_else(|| AppError::internal("Falha ao calcular o dia seguinte"))?;
        let start_utc = display_local_to_utc(today, 0, 0)?;
        let end_utc = display_local_to_utc(tomorrow, 0, 0)?;
        let day_start = to_iso_utc(start_utc);
        let day_end = to_iso_utc(end_utc);
        let c = self.storage.dashboard_counts(&day_start, &day_end)?;
        let today_local = today.format("%Y-%m-%d").to_string();
        let f = self
            .storage
            .finance_dashboard_counts(&today_local, &day_start, &day_end)?;
        Ok(DashboardSummaryDto {
            patients_active: c.patients_active,
            patients_archived: c.patients_archived,
            dentists_active: c.dentists_active,
            users_active: c.users_active,
            chairs_active: c.chairs_active,
            procedures_active: c.procedures_active,
            price_tables_active: c.price_tables_active,
            appointments_today: c.appointments_today,
            alerts_critical: c.alerts_critical,
            receivables_open_count: f.receivables_open_count,
            receivables_open_cents: f.receivables_open_cents,
            receivables_overdue_count: f.receivables_overdue_count,
            receivables_overdue_cents: f.receivables_overdue_cents,
            received_today_cents: f.received_today_cents,
            expenses_pending_count: f.expenses_pending_count,
            expenses_pending_cents: f.expenses_pending_cents,
            cash_open: f.cash_open,
            commissions_ready_cents: f.commissions_ready_cents,
            inventory_low_count: f.inventory_low_count,
            inventory_expired_count: f.inventory_expired_count,
            inventory_value_cents: f.inventory_value_cents,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cnpj_validation() {
        assert!(valid_cnpj("11222333000181"));
        assert!(!valid_cnpj("11222333000182"));
        assert!(!valid_cnpj("11111111111111"));
        assert_eq!(validate_cnpj_or_cpf("11.222.333/0001-81").unwrap(), "11222333000181");
        assert_eq!(validate_cnpj_or_cpf("529.982.247-25").unwrap(), "52998224725");
        assert!(validate_cnpj_or_cpf("123").is_err());
    }

    #[test]
    fn agenda_validation() {
        let ok = normalize_agenda(ClinicAgendaDto::default()).unwrap();
        assert_eq!(ok.work_days, vec![1, 2, 3, 4, 5]);
        let bad_hours = ClinicAgendaDto { day_start: "18:00".into(), day_end: "08:00".into(), ..ClinicAgendaDto::default() };
        assert!(normalize_agenda(bad_hours).is_err());
        let bad_slot = ClinicAgendaDto { slot_minutes: 7, ..ClinicAgendaDto::default() };
        assert!(normalize_agenda(bad_slot).is_err());
        let no_days = ClinicAgendaDto { work_days: vec![], ..ClinicAgendaDto::default() };
        assert!(normalize_agenda(no_days).is_err());
        let dedup = ClinicAgendaDto { work_days: vec![5, 1, 5, 9, 1], ..ClinicAgendaDto::default() };
        assert_eq!(normalize_agenda(dedup).unwrap().work_days, vec![1, 5]);

        // Intervalo (almoço/pausa): ambos vazios = sem intervalo; senão precisa ser válido e dentro do expediente.
        let with_break = ClinicAgendaDto {
            break_start: "12:00".into(),
            break_end: "13:00".into(),
            ..ClinicAgendaDto::default()
        };
        let norm = normalize_agenda(with_break).unwrap();
        assert_eq!(norm.break_start, "12:00");
        assert_eq!(norm.break_end, "13:00");
        let half = ClinicAgendaDto { break_start: "12:00".into(), ..ClinicAgendaDto::default() };
        assert!(normalize_agenda(half).is_err());
        let inverted = ClinicAgendaDto {
            break_start: "13:00".into(),
            break_end: "12:00".into(),
            ..ClinicAgendaDto::default()
        };
        assert!(normalize_agenda(inverted).is_err());
        let outside = ClinicAgendaDto {
            break_start: "17:30".into(),
            break_end: "18:30".into(),
            ..ClinicAgendaDto::default()
        };
        assert!(normalize_agenda(outside).is_err());
    }

    #[test]
    fn accent_color_contrast() {
        assert_eq!(normalize_accent_color("#0d9488", "Cor").unwrap(), "#0D9488");
        assert!(normalize_accent_color("#FDE68A", "Cor").is_err());
        assert!(normalize_accent_color("roxo", "Cor").is_err());
    }

    #[test]
    fn birth_date_rules() {
        assert_eq!(normalize_birth_date("15/06/1990").unwrap().as_deref(), Some("1990-06-15"));
        assert_eq!(normalize_birth_date("1990-06-15").unwrap().as_deref(), Some("1990-06-15"));
        assert_eq!(normalize_birth_date("").unwrap(), None);
        assert!(normalize_birth_date("31/02/1990").is_err());
        assert!(normalize_birth_date("2999-01-01").is_err());
    }
}
