//! Casos de uso da Fase 5: motor de documentos (modelos, emissão imutável em PDF,
//! PDF da anamnese, alerta automático de alergia em prescrições) e modelos de WhatsApp
//! com sanitização de telefone e mensagem. Toda regra e RBAC vivem no backend.

use crate::clinico_util::{opt_uuid, parse_uuid, required_text};
use crate::core::AppCore;
use crate::document_art::{art_doc_type_for_template, ArtGenCtx};
use crate::pdf::{self, CalloutTone, PdfImage, PdfSigner, Rgb};
use crate::ports::{
    ClinicRecord, DentistRecord, DocumentTemplateRecord, IssuedDocumentRecord, IssuedDocumentSummaryRecord,
    PatientAlertRecord, PatientRecord, UserRecord, WhatsappTemplateRecord,
};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::{DateTime, NaiveDate, Utc};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::phone::PhoneBr;
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::{format_cpf, only_digits};
use odontoclinic_shared::time::{age_on, format_date_br, format_datetime_br, to_display_tz, to_iso_utc, today_display};
use odontoclinic_shared::validation::validate_non_empty;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use uuid::Uuid;

pub(crate) const DEFAULT_ACCENT: Rgb = [37, 99, 235];
const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const MAX_RENDERED_CHARS: usize = 60_000;

// ---------------------------------------------------------------------------
// Helpers de placeholders e texto
// ---------------------------------------------------------------------------

/// Extrai os placeholders `{{nome}}` na ordem de primeira aparição (nomes normalizados).
/// Rejeita chaves vazias, nomes inválidos ou `{{` sem fechamento.
fn extract_placeholders(body: &str) -> AppResult<Vec<String>> {
    let mut found: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut rest = body;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| AppError::validation("Placeholder não fechado no modelo (use {{nome}})"))?;
        let raw_name = &after[..end];
        let name = raw_name.trim().to_lowercase();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            return Err(AppError::validation(format!(
                "Placeholder inválido no modelo: '{{{{{raw_name}}}}}'"
            )));
        }
        if seen.insert(name.clone()) {
            found.push(name);
        }
        rest = &after[end + 2..];
    }
    Ok(found)
}

/// Substitui `{{nome}}` pelos valores do mapa (ausente = vazio). Preserva o restante do texto.
fn render_placeholders(body: &str, values: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(body.len() + 64);
    let mut rest = body;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("}}") {
            Some(end) => {
                let key = after[..end].trim().to_lowercase();
                if let Some(value) = values.get(&key) {
                    out.push_str(value);
                }
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(after);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Normaliza texto multilinha: remove caracteres de controle (preserva `\n`/`\t`), normaliza
/// quebras de linha e limita o tamanho em caracteres.
fn clean_multiline(raw: &str, max: usize) -> AppResult<String> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let cleaned: String = normalized
        .chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() > max {
        return Err(AppError::validation(format!(
            "Texto deve ter no máximo {max} caracteres"
        )));
    }
    Ok(trimmed.to_string())
}

fn clean_single_line(raw: &str, max: usize) -> AppResult<String> {
    let normalized = raw.replace(['\r', '\n', '\t'], " ");
    let cleaned: String = normalized.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.chars().count() > max {
        return Err(AppError::validation(format!(
            "Valor deve ter no máximo {max} caracteres"
        )));
    }
    Ok(trimmed)
}

fn month_name(month: u32) -> &'static str {
    match month {
        1 => "janeiro",
        2 => "fevereiro",
        3 => "março",
        4 => "abril",
        5 => "maio",
        6 => "junho",
        7 => "julho",
        8 => "agosto",
        9 => "setembro",
        10 => "outubro",
        11 => "novembro",
        _ => "dezembro",
    }
}

/// Data por extenso no fuso de exibição: `30 de dezembro de 2026`.
pub(crate) fn date_extenso(dt: DateTime<Utc>) -> String {
    let local = to_display_tz(dt);
    format!(
        "{} de {} de {}",
        local.format("%d"),
        month_name(chrono::Datelike::month(&local)),
        local.format("%Y")
    )
}

pub(crate) fn parse_hex_rgb(raw: &str, fallback: Rgb) -> Rgb {
    let s = raw.trim().trim_start_matches('#');
    if s.len() == 6 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&s[0..2], 16);
        let g = u8::from_str_radix(&s[2..4], 16);
        let b = u8::from_str_radix(&s[4..6], 16);
        if let (Ok(r), Ok(g), Ok(b)) = (r, g, b) {
            return [r, g, b];
        }
    }
    fallback
}

fn slugify(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for ch in text.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let mapped = match lower {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        };
        if mapped.is_ascii_alphanumeric() {
            out.push(mapped);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= max {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "paciente".to_string()
    } else {
        trimmed
    }
}

pub(crate) fn document_file_name(id: Uuid, category: &str, patient_name: &str, issued_at: DateTime<Utc>) -> String {
    let cat: String = category
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let cat = if cat.is_empty() { "documento".to_string() } else { cat };
    let slug = slugify(patient_name, 28);
    let date = to_display_tz(issued_at).format("%Y%m%d").to_string();
    let short: String = id.simple().to_string().chars().take(8).collect();
    format!("{cat}-{slug}-{date}-{short}.pdf")
}

fn format_birth_date(raw: &Option<String>) -> String {
    match raw.as_deref().and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()) {
        Some(d) => d.format("%d/%m/%Y").to_string(),
        None => String::new(),
    }
}

fn patient_age_label(birth: &Option<String>, today: chrono::NaiveDate) -> String {
    match birth.as_deref().and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()) {
        Some(d) => format!("{} anos", age_on(d, today)),
        None => String::new(),
    }
}

fn join_non_empty(parts: &[String], sep: &str) -> String {
    parts
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

pub(crate) fn format_patient_address(p: &PatientRecord) -> String {
    let mut parts: Vec<String> = Vec::new();
    let street = join_non_empty(
        &[
            p.logradouro.clone().unwrap_or_default(),
            p.numero.clone().unwrap_or_default(),
        ],
        ", ",
    );
    if !street.is_empty() {
        parts.push(street);
    }
    if let Some(c) = p.complemento.as_deref().filter(|s| !s.trim().is_empty()) {
        parts.push(c.trim().to_string());
    }
    if let Some(b) = p.bairro.as_deref().filter(|s| !s.trim().is_empty()) {
        parts.push(b.trim().to_string());
    }
    let city = join_non_empty(
        &[
            p.cidade.clone().unwrap_or_default(),
            p.uf.clone().unwrap_or_default(),
        ],
        "/",
    );
    if !city.is_empty() {
        parts.push(city);
    }
    if let Some(cep) = p.cep.as_deref().filter(|s| !s.trim().is_empty()) {
        let d = only_digits(cep);
        if d.len() == 8 {
            parts.push(format!("CEP {}-{}", &d[0..5], &d[5..8]));
        }
    }
    parts.join(" — ")
}

pub(crate) fn format_clinic_address(clinic: &ClinicRecord) -> String {
    let endereco: ClinicAddressDto = serde_json::from_str(&clinic.endereco_json).unwrap_or_default();
    let street = join_non_empty(&[endereco.logradouro, endereco.numero], ", ");
    let mut parts: Vec<String> = Vec::new();
    if !street.is_empty() {
        parts.push(street);
    }
    if !endereco.complemento.trim().is_empty() {
        parts.push(endereco.complemento.trim().to_string());
    }
    if !endereco.bairro.trim().is_empty() {
        parts.push(endereco.bairro.trim().to_string());
    }
    let city = join_non_empty(&[endereco.cidade, endereco.uf], "/");
    if !city.is_empty() {
        parts.push(city);
    }
    let d = only_digits(&endereco.cep);
    if d.len() == 8 {
        parts.push(format!("CEP {}-{}", &d[0..5], &d[5..8]));
    }
    parts.join(" — ")
}

pub(crate) fn cro_label(dentist: &DentistRecord) -> String {
    let numero = dentist.cro_numero.as_deref().unwrap_or("").trim();
    let uf = dentist.cro_uf.as_deref().unwrap_or("").trim();
    if numero.is_empty() {
        return String::new();
    }
    if uf.is_empty() {
        format!("CRO {numero}")
    } else {
        format!("CRO-{uf} {numero}")
    }
}

pub(crate) fn clinic_pdf_subtitle(clinic: &ClinicRecord) -> String {
    let endereco = format_clinic_address(clinic);
    let mut parts: Vec<String> = Vec::new();
    if let Some(cnpj) = clinic.cnpj_cpf.as_deref().filter(|s| !s.trim().is_empty()) {
        let digits = only_digits(cnpj);
        if digits.len() == 14 {
            parts.push(format!(
                "CNPJ {}.{}.{}/{}-{}",
                &digits[0..2],
                &digits[2..5],
                &digits[5..8],
                &digits[8..12],
                &digits[12..14]
            ));
        } else if digits.len() == 11 {
            parts.push(format!(
                "CPF {}.{}.{}-{}",
                &digits[0..3],
                &digits[3..6],
                &digits[6..9],
                &digits[9..11]
            ));
        } else {
            parts.push(format!("CPF/CNPJ {}", cnpj.trim()));
        }
    }
    if !endereco.is_empty() {
        parts.push(endereco);
    }
    if let Some(tel) = clinic.telefone.as_deref().filter(|s| !s.trim().is_empty()) {
        parts.push(format!("Tel. {}", tel.trim()));
    }
    if let Some(email) = clinic.email.as_deref().filter(|s| !s.trim().is_empty()) {
        parts.push(email.trim().to_string());
    }
    parts.join(" · ")
}

fn sanitize_whatsapp_message(raw: &str) -> AppResult<String> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut text = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        if ch == '\n' {
            text.push('\n');
        } else if ch == '\t' {
            text.push(' ');
        } else if !ch.is_control() {
            text.push(ch);
        }
    }
    // Limita linhas em branco consecutivas e espaços repetidos nas linhas.
    let mut lines: Vec<String> = Vec::new();
    let mut blank_run = 0usize;
    for line in text.lines() {
        let trimmed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 {
                lines.push(String::new());
            }
        } else {
            blank_run = 0;
            lines.push(trimmed);
        }
    }
    let message = lines.join("\n").trim().to_string();
    if message.is_empty() {
        return Err(AppError::validation("Mensagem é obrigatória"));
    }
    if message.chars().count() > WHATSAPP_MESSAGE_MAX {
        return Err(AppError::validation(format!(
            "Mensagem deve ter no máximo {WHATSAPP_MESSAGE_MAX} caracteres"
        )));
    }
    Ok(message)
}

// ---------------------------------------------------------------------------
// Validações e conversões
// ---------------------------------------------------------------------------

fn parse_filter_date(raw: Option<&str>, label: &str) -> AppResult<Option<NaiveDate>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(text) => NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| AppError::validation(format!("{label} inválida (use AAAA-MM-DD)"))),
        None => Ok(None),
    }
}

fn normalize_category(raw: &str) -> AppResult<String> {
    let cat = raw.trim().to_uppercase();
    if DOCUMENT_CATEGORIES.contains(&cat.as_str()) {
        Ok(cat)
    } else {
        Err(AppError::validation("Categoria de documento inválida"))
    }
}

fn remove_banned_phrases(text: &str) -> String {
    const BANNED: [&str; 6] = [
        "para os devidos fins, ",
        "Para os devidos fins, ",
        "para os devidos fins ",
        "Para os devidos fins ",
        "para os devidos fins.",
        "Para os devidos fins.",
    ];
    let mut out = text.to_string();
    for phrase in BANNED {
        out = out.replace(phrase, "");
    }
    out
}

/// Regras completas de conteúdo por categoria de documento (atestados, declarações e TCLE).
fn validate_document_rules(
    template: &DocumentTemplateRecord,
    ctx: &DocContext,
    rendered: &str,
) -> AppResult<()> {
    if rendered.contains("{{") || rendered.contains("}}") {
        return Err(AppError::validation(
            "O documento contém marcadores não preenchidos ({{...}}). Revise o modelo e os campos.",
        ));
    }
    let value = |key: &str| ctx.values.get(key).map(|s| s.trim()).unwrap_or("");
    let template_uses = |key: &str| {
        template_placeholders(&template.body_template)
            .0
            .iter()
            .any(|p| p == key)
    };
    match template.category.as_str() {
        "PRESCRIPTION" | "PRESCRIPTION_CONTROLLED" | "PRESCRIPTION_MAGISTRAL" => {
            if matches!(template.category.as_str(), "PRESCRIPTION_CONTROLLED" | "PRESCRIPTION_MAGISTRAL") && value("endereco").is_empty() {
                return Err(AppError::validation(
                    "Complete o endereço do paciente no cadastro antes de emitir receituário de controle especial ou magistral.",
                ));
            }
            if template_uses("medicamentos") && value("medicamentos").is_empty() {
                return Err(AppError::validation("Informe os medicamentos da receita."));
            }
        }
        "CONSENT_SPECIFIC" => {
            if value("procedimento").is_empty() {
                return Err(AppError::validation("Informe o procedimento do termo de consentimento."));
            }
            if value("conteudo").is_empty() {
                return Err(AppError::validation(
                    "Informe a descrição específica e os riscos do procedimento no TCLE.",
                ));
            }
            for required in ["orientacoes", "dentes"] {
                if template_uses(required) && value(required).is_empty() {
                    return Err(AppError::validation(format!(
                        "Preencha o campo obrigatório do TCLE: {required}."
                    )));
                }
            }
        }
        "CONSENT_GENERAL" => {
            if template_uses("procedimento") && value("procedimento").is_empty() {
                return Err(AppError::validation("Informe o(s) procedimento(s) do termo de consentimento."));
            }
        }
        "CERTIFICATE" => {
            if !template_uses("afastamento") || !template_uses("cid") {
                return Err(AppError::validation(
                    "O modelo de atestado deve conter os marcadores {{afastamento}} e {{cid}}.",
                ));
            }
            if value("afastamento").is_empty() {
                return Err(AppError::validation(
                    "Informe o período de afastamento por extenso no atestado.",
                ));
            }
            if !value("afastamento").chars().any(|c| c.is_alphabetic()) {
                return Err(AppError::validation(
                    "Informe o afastamento por extenso (ex.: sete dias), não apenas em números.",
                ));
            }
            if value("cid").is_empty() {
                return Err(AppError::validation(
                    "Atestado de afastamento exige CID (código e descrição).",
                ));
            }
        }
        "DECLARATION" if template_uses("cid") && !value("cid").is_empty() => {
            return Err(AppError::validation(
                "Declaração de comparecimento não deve informar CID. Use o modelo de atestado.",
            ));
        }
        _ => {}
    }
    Ok(())
}

fn template_placeholders(body: &str) -> (Vec<String>, Vec<String>) {
    let found = extract_placeholders(body).unwrap_or_default();
    let free = found
        .iter()
        .filter(|p| DOCUMENT_FREE_PLACEHOLDERS.contains(&p.as_str()))
        .cloned()
        .collect();
    (found, free)
}

fn template_to_dto(r: DocumentTemplateRecord) -> DocumentTemplateDto {
    let (placeholders, free_placeholders) = template_placeholders(&r.body_template);
    DocumentTemplateDto {
        id: r.id.to_string(),
        category: r.category,
        title: r.title,
        specialty: r.specialty,
        body_template: r.body_template,
        requires_signature: r.requires_signature,
        is_default: r.is_default,
        active: r.active,
        placeholders,
        free_placeholders,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn whatsapp_template_to_dto(r: WhatsappTemplateRecord) -> WhatsappTemplateDto {
    let placeholders = extract_placeholders(&r.body_template).unwrap_or_default();
    WhatsappTemplateDto {
        id: r.id.to_string(),
        category: r.category,
        title: r.title,
        body_template: r.body_template,
        active: r.active,
        sort_order: r.sort_order,
        placeholders,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn alert_to_allergy_dto(r: &PatientAlertRecord) -> AllergyAlertDto {
    AllergyAlertDto {
        id: r.id.to_string(),
        tipo: r.tipo.clone(),
        descricao: r.descricao.clone(),
        severidade: r.severidade.clone(),
        source: r.source.clone(),
    }
}

fn metadata_allergies(metadata_json: &str) -> (Vec<AllergyAlertDto>, bool) {
    let Ok(value) = serde_json::from_str::<Value>(metadata_json) else {
        return (Vec::new(), false);
    };
    let acknowledged = value.get("allergy_acknowledged").and_then(Value::as_bool).unwrap_or(false);
    let alerts = value
        .get("allergy_alerts")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| serde_json::from_value::<AllergyAlertDto>(item.clone()).ok())
                .collect()
        })
        .unwrap_or_default();
    (alerts, acknowledged)
}

fn summary_to_dto(r: IssuedDocumentSummaryRecord) -> IssuedDocumentSummaryDto {
    let (allergy_alerts, allergy_acknowledged) = metadata_allergies(&r.metadata_json);
    IssuedDocumentSummaryDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        patient_name: r.patient_name,
        dentist_id: r.dentist_id.map(|u| u.to_string()),
        dentist_name: r.dentist_name,
        appointment_id: r.appointment_id.map(|u| u.to_string()),
        template_id: r.template_id.map(|u| u.to_string()),
        category: r.category,
        title: r.title,
        signed_mode: r.signed_mode,
        signed_at: r.signed_at.map(to_iso_utc),
        issued_at: to_iso_utc(r.issued_at),
        issued_by_name: r.issued_by_name,
        pdf_sha256: r.pdf_sha256,
        content_sha256: r.content_sha256,
        size_bytes: r.size_bytes,
        allergy_alerts,
        allergy_acknowledged,
    }
}

pub(crate) fn issued_to_dto(r: &IssuedDocumentRecord, size_bytes: i64) -> IssuedDocumentDto {
    let (allergy_alerts, allergy_acknowledged) = metadata_allergies(&r.metadata_json);
    IssuedDocumentDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        patient_name: r.patient_name.clone(),
        dentist_id: r.dentist_id.map(|u| u.to_string()),
        dentist_name: r.dentist_name.clone(),
        appointment_id: r.appointment_id.map(|u| u.to_string()),
        template_id: r.template_id.map(|u| u.to_string()),
        category: r.category.clone(),
        title: r.title.clone(),
        rendered_content: r.rendered_content_snapshot.clone(),
        signed_mode: r.signed_mode.clone(),
        signed_at: r.signed_at.map(to_iso_utc),
        issued_at: to_iso_utc(r.issued_at),
        issued_by_name: r.issued_by_name.clone(),
        pdf_sha256: r.pdf_sha256.clone(),
        content_sha256: r.content_sha256.clone(),
        size_bytes,
        has_signature: r.signature_image.is_some(),
        allergy_alerts,
        allergy_acknowledged,
    }
}

fn validate_signature_data(raw: &str) -> AppResult<(String, PdfImage)> {
    let data = raw.trim();
    if data.is_empty() {
        return Err(AppError::validation(
            "Desenhe a assinatura na tela ou selecione a assinatura em papel",
        ));
    }
    if data.len() > ANAMNESIS_SIGNATURE_MAX_CHARS {
        return Err(AppError::validation("Assinatura muito grande"));
    }
    let payload = data
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| AppError::validation("Assinatura deve ser uma imagem PNG em data URL"))?;
    let bytes = B64
        .decode(payload)
        .map_err(|_| AppError::validation("Assinatura com codificação inválida"))?;
    if bytes.len() > ANAMNESIS_SIGNATURE_MAX_BYTES {
        return Err(AppError::validation("Assinatura muito grande"));
    }
    if bytes.len() < PNG_SIGNATURE.len() || bytes[..PNG_SIGNATURE.len()] != PNG_SIGNATURE {
        return Err(AppError::validation("Assinatura não é um PNG válido"));
    }
    let image = pdf::decode_png(&bytes)?;
    Ok((data.to_string(), image))
}

/// Contexto resolvido para emissão/prévia de documento.
struct DocContext {
    patient: PatientRecord,
    dentist: DentistRecord,
    appointment_id: Option<Uuid>,
    clinic: ClinicRecord,
    clinic_cfo: Option<ClinicCfoDto>,
    allergies: Vec<PatientAlertRecord>,
    values: BTreeMap<String, String>,
    free_used: Vec<String>,
    now: DateTime<Utc>,
}

impl AppCore {
    // -----------------------------------------------------------------------
    // Modelos de documento
    // -----------------------------------------------------------------------

    pub fn list_document_templates(
        &self,
        category: Option<&str>,
        include_inactive: bool,
    ) -> AppResult<Vec<DocumentTemplateDto>> {
        let actor = self.require_any_permission(&[
            Permission::DocumentsView,
            Permission::DocumentsIssue,
            Permission::DocumentTemplatesManage,
        ])?;
        let category_filter = match category.map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(normalize_category(raw)?),
            None => None,
        };
        let include_inactive = include_inactive && actor.role.can(Permission::DocumentTemplatesManage);
        let rows = self
            .storage
            .list_document_templates(category_filter.as_deref(), include_inactive)?;
        Ok(rows.into_iter().map(template_to_dto).collect())
    }

    pub fn save_document_template(&self, input: DocumentTemplateInput) -> AppResult<DocumentTemplateDto> {
        let actor = self.require_permission(Permission::DocumentTemplatesManage)?;
        let now = self.now();
        let category = normalize_category(&input.category)?;
        validate_non_empty("Título", &input.title, DOCUMENT_TEMPLATE_TITLE_MAX)?;
        let title = input.title.trim().to_string();
        let specialty = clean_single_line(&input.specialty, DOCUMENT_TEMPLATE_SPECIALTY_MAX)?;
        let specialty = if specialty.is_empty() { None } else { Some(specialty) };
        let body_template = clean_multiline(&input.body_template, DOCUMENT_TEMPLATE_BODY_MAX)?;
        if body_template.is_empty() {
            return Err(AppError::validation("Conteúdo do modelo é obrigatório"));
        }
        let placeholders = extract_placeholders(&body_template)?;
        for name in &placeholders {
            if !DOCUMENT_ALL_PLACEHOLDERS.contains(&name.as_str()) {
                return Err(AppError::validation(format!(
                    "Placeholder desconhecido no modelo: {{{{{name}}}}}"
                )));
            }
        }
        let mut is_default = input.is_default;
        let active = input.active;
        if !active {
            is_default = false;
        }

        let (record, action, summary) = match opt_uuid(&input.id, "Modelo")? {
            Some(id) => {
                let existing = self
                    .storage
                    .find_document_template_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Modelo de documento não encontrado"))?;
                let record = DocumentTemplateRecord {
                    id: existing.id,
                    category,
                    title,
                    specialty,
                    body_template,
                    requires_signature: input.requires_signature,
                    is_default,
                    active,
                    created_at: existing.created_at,
                    updated_at: now,
                };
                (record, AuditAction::Update, "Modelo de documento atualizado")
            }
            None => {
                let record = DocumentTemplateRecord {
                    id: Uuid::new_v4(),
                    category,
                    title,
                    specialty,
                    body_template,
                    requires_signature: input.requires_signature,
                    is_default,
                    active,
                    created_at: now,
                    updated_at: now,
                };
                (record, AuditAction::Create, "Modelo de documento criado")
            }
        };

        if record.is_default {
            self.storage
                .unset_default_document_templates(&record.category, record.id, now)?;
        }
        if action == AuditAction::Update {
            self.storage.update_document_template(&record)?;
        } else {
            self.storage.insert_document_template(&record)?;
        }

        let mut audit = self.make_audit(
            Some(&actor),
            action,
            "document_template",
            Some(record.id.to_string()),
            format!("{summary} ({})", record.category),
        );
        audit.after_json = Some(
            json!({
                "category": record.category,
                "requires_signature": record.requires_signature,
                "is_default": record.is_default,
                "active": record.active,
                "placeholders": placeholders.len(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(template_to_dto(record))
    }

    // -----------------------------------------------------------------------
    // Contexto de emissão
    // -----------------------------------------------------------------------

    fn active_allergies(&self, patient_id: Uuid) -> AppResult<Vec<PatientAlertRecord>> {
        let alerts = self.storage.list_patient_alerts(patient_id)?;
        Ok(alerts
            .into_iter()
            .filter(|a| a.ativo && a.tipo.eq_ignore_ascii_case("ALERGIA"))
            .collect())
    }

    fn resolve_document_context(
        &self,
        patient_id: &str,
        template: &DocumentTemplateRecord,
        dentist_id: &Option<String>,
        appointment_id: &Option<String>,
        variables: &BTreeMap<String, String>,
        actor: &UserRecord,
    ) -> AppResult<DocContext> {
        let now = self.now();
        let pid = parse_uuid(patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos documentos",
            ));
        }

        let dentist_uuid = match opt_uuid(dentist_id, "Dentista")? {
            Some(id) => Some(id),
            None => actor.dentist_id,
        };
        let dentist_id = dentist_uuid
            .ok_or_else(|| AppError::validation("Selecione o dentista responsável pelo documento"))?;
        let dentist = self
            .storage
            .find_dentist_by_id(dentist_id)?
            .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
        if !dentist.active {
            return Err(AppError::validation("Dentista inativo"));
        }

        let appointment_id = opt_uuid(appointment_id, "Consulta")?;
        if let Some(appt_id) = appointment_id {
            let appt = self
                .storage
                .find_appointment_by_id(appt_id)?
                .ok_or_else(|| AppError::not_found("Consulta não encontrada"))?;
            if appt.patient_id != pid {
                return Err(AppError::validation("A consulta selecionada não pertence ao paciente"));
            }
        }

        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let clinic_cfo = self.load_clinic_cfo_dto();

        let allergies = self.active_allergies(pid)?;

        let mut values: BTreeMap<String, String> = BTreeMap::new();
        values.insert("paciente".into(), patient.display_name().to_string());
        values.insert(
            "cpf".into(),
            patient.cpf.as_deref().map(format_cpf).unwrap_or_default(),
        );
        values.insert("rg".into(), patient.rg.clone().unwrap_or_default());
        values.insert("nascimento".into(), format_birth_date(&patient.data_nascimento));
        values.insert(
            "idade".into(),
            patient_age_label(&patient.data_nascimento, today_display()),
        );
        values.insert("endereco".into(), format_patient_address(&patient));
        values.insert("telefone".into(), patient.telefone.clone().unwrap_or_default());
        values.insert("whatsapp".into(), patient.whatsapp.clone().unwrap_or_default());
        values.insert("email".into(), patient.email.clone().unwrap_or_default());
        values.insert("clinica".into(), clinic.nome_fantasia.clone());
        values.insert("razao_social".into(), clinic.razao_social.clone());
        values.insert("cnpj_clinica".into(), clinic.cnpj_cpf.clone().unwrap_or_default());
        values.insert("endereco_clinica".into(), format_clinic_address(&clinic));
        values.insert(
            "telefone_clinica".into(),
            clinic
                .telefone
                .clone()
                .or_else(|| clinic.whatsapp.clone())
                .unwrap_or_default(),
        );
        values.insert("email_clinica".into(), clinic.email.clone().unwrap_or_default());
        values.insert("site_clinica".into(), clinic.site.clone().unwrap_or_default());
        let endereco_clinica: ClinicAddressDto =
            serde_json::from_str(&clinic.endereco_json).unwrap_or_default();
        values.insert(
            "cidade_clinica".into(),
            join_non_empty(&[endereco_clinica.cidade, endereco_clinica.uf], "/"),
        );
        values.insert("dentista".into(), dentist.nome.clone());
        values.insert("cro".into(), cro_label(&dentist));
        values.insert("especialidade".into(), dentist.especialidade.clone().unwrap_or_default());
        values.insert("data".into(), format_date_br(now));
        values.insert("data_extenso".into(), date_extenso(now));
        values.insert(
            "hora".into(),
            to_display_tz(now).format("%H:%M").to_string(),
        );

        let mut free_used: Vec<String> = (template_placeholders(&template.body_template).1).to_vec();
        for (raw_key, raw_value) in variables {
            let key = raw_key.trim().to_lowercase();
            if !DOCUMENT_FREE_PLACEHOLDERS.contains(&key.as_str()) {
                return Err(AppError::validation(format!(
                    "Campo variável desconhecido: '{raw_key}'"
                )));
            }
            let value = clean_multiline(raw_value, DOCUMENT_VARIABLE_MAX)
                .map_err(|_| AppError::validation(format!("O campo '{key}' deve ter no máximo {DOCUMENT_VARIABLE_MAX} caracteres")))?;
            values.insert(key.clone(), value);
            if !free_used.contains(&key) {
                free_used.push(key);
            }
        }
        // Garante que placeholders livres do modelo existam (vazios quando não informados).
        for key in DOCUMENT_FREE_PLACEHOLDERS {
            if !values.contains_key(key) {
                values.insert(key.to_string(), String::new());
            }
        }
        free_used.retain(|k| DOCUMENT_FREE_PLACEHOLDERS.contains(&k.as_str()));

        Ok(DocContext {
            patient,
            dentist,
            appointment_id,
            clinic,
            clinic_cfo,
            allergies,
            values,
            free_used,
            now,
        })
    }

    fn render_document_body(&self, template: &DocumentTemplateRecord, ctx: &DocContext) -> AppResult<String> {
        let rendered = render_placeholders(&template.body_template, &ctx.values);
        let normalized = rendered.replace("\r\n", "\n").replace('\r', "\n");
        let lines: Vec<String> = normalized.lines().map(|l| l.trim_end().to_string()).collect();
        let content = remove_banned_phrases(lines.join("\n").trim());
        let content = content.trim().to_string();
        if content.chars().count() > MAX_RENDERED_CHARS {
            return Err(AppError::validation("Conteúdo do documento excede o tamanho máximo"));
        }
        validate_document_rules(template, ctx, &content)?;
        Ok(content)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_document_pdf(
        &self,
        ctx: &DocContext,
        template: &DocumentTemplateRecord,
        rendered: &str,
        signer: &PdfSigner,
        allergies: &[PatientAlertRecord],
        allergy_acknowledged: bool,
        preview: bool,
        document_id: Option<String>,
    ) -> AppResult<(Vec<u8>, crate::document_art::ResolvedArt)> {
        let art_doc_type = art_doc_type_for_template(&template.category);
        let art_ctx = ArtGenCtx {
            clinic: &ctx.clinic,
            clinic_cfo: ctx.clinic_cfo.as_ref(),
            dentist: Some(&ctx.dentist),
            patient: Some(&ctx.patient),
            now: ctx.now,
        };
        let art = self.resolve_art_for(art_doc_type, &template.title, &art_ctx)?;
        let clinic_note = ctx.clinic.rodape_pdf.clone().unwrap_or_default();
        let note = if preview {
            if clinic_note.trim().is_empty() {
                "PRÉVIA — documento ainda não emitido.".to_string()
            } else {
                format!("PRÉVIA — documento ainda não emitido. {clinic_note}")
            }
        } else {
            clinic_note
        };
        let subtitle = clinic_pdf_subtitle(&ctx.clinic);
        let rubrica = if DOCUMENT_PRESCRIPTION_CATEGORIES.contains(&template.category.as_str()) {
            format!("{} — {}", ctx.patient.display_name(), art.title)
        } else {
            String::new()
        };
        let mut doc = self.themed_builder(
            &art,
            subtitle,
            note,
            rubrica,
            String::new(),
            "",
            false,
            document_id,
        );
        if !art.header_text.trim().is_empty() {
            doc.muted_line(&art.header_text, 8.6);
        }
        doc.title(&art.title);
        let subtitle_line = join_non_empty(
            &[
                document_category_label(&template.category).to_string(),
                template.specialty.clone().unwrap_or_default(),
            ],
            " · ",
        );
        doc.muted_line(&subtitle_line, 9.0);
        doc.spacer(4.0);

        let is_prescription = DOCUMENT_PRESCRIPTION_CATEGORIES.contains(&template.category.as_str());
        let card_lines = vec![
            ctx.patient.display_name().to_string(),
            format!(
                "CPF: {} · RG: {} · Nascimento: {}",
                ctx.patient.cpf.as_deref().map(format_cpf).unwrap_or_default(),
                ctx.patient.rg.clone().unwrap_or_default(),
                format_birth_date(&ctx.patient.data_nascimento)
            ),
            format_patient_address(&ctx.patient),
        ];
        doc.patient_card(Some("Paciente"), &card_lines);
        if !art.intro_text.trim().is_empty() {
            doc.paragraph(&art.intro_text, 10.2, false);
            doc.spacer(4.0);
        }

        let two_vias = matches!(template.category.as_str(), "PRESCRIPTION_CONTROLLED" | "PRESCRIPTION_MAGISTRAL");
        let copies: &[&str] = if template.category == "PRESCRIPTION_CONTROLLED" {
            &["1ª via - Retenção pela Farmácia", "2ª via Paciente"]
        } else if template.category == "PRESCRIPTION_MAGISTRAL" {
            &["1ª via — Farmácia", "2ª via — Paciente"]
        } else {
            &[]
        };
        let count = if two_vias { 2 } else { 1 };
        for via_idx in 0..count {
            if via_idx > 0 {
                doc.page_break();
                doc.title(&art.title);
                doc.spacer(2.0);
            }
            if let Some(label) = copies.get(via_idx) {
                doc.paragraph(label, 9.4, true);
                doc.spacer(2.0);
            }
            if is_prescription && !allergies.is_empty() && via_idx == 0 {
                let mut lines: Vec<String> = allergies
                    .iter()
                    .map(|a| format!("• {} ({})", a.descricao, a.severidade))
                    .collect();
                if allergy_acknowledged {
                    lines.push("Ciência do alerta registrada pelo profissional no momento da emissão.".to_string());
                }
                doc.callout(
                    "ALERTA DE ALERGIA — PACIENTE COM ALERGIA ATIVA",
                    &lines.join("\n"),
                    CalloutTone::Danger,
                );
            }
            if template.category == "PRESCRIPTION_MAGISTRAL" {
                doc.heading("Uso interno — Fórmula magistral", 10.5);
            }
            doc.paragraph(rendered, 11.0, false);
            if !art.closing_text.trim().is_empty() {
                doc.spacer(4.0);
                doc.paragraph(&art.closing_text, 9.6, false);
            }
            if template.category == "PRESCRIPTION_CONTROLLED" || template.category == "PRESCRIPTION_MAGISTRAL" {
                let _ = via_idx;
            }
        }
        doc.spacer(16.0);
        doc.signature(signer);
        Ok((doc.finish(), art))
    }

    // -----------------------------------------------------------------------
    // Prévia e emissão de documentos
    // -----------------------------------------------------------------------

    pub fn preview_document(&self, input: DocumentPreviewInput) -> AppResult<DocumentPreviewDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        let template_id = parse_uuid(&input.template_id, "Modelo")?;
        let template = self
            .storage
            .find_document_template_by_id(template_id)?
            .ok_or_else(|| AppError::not_found("Modelo de documento não encontrado"))?;
        if !template.active {
            return Err(AppError::validation("Modelo de documento inativo"));
        }
        let ctx = self.resolve_document_context(
            &input.patient_id,
            &template,
            &input.dentist_id,
            &input.appointment_id,
            &input.variables,
            &actor,
        )?;
        let rendered = self.render_document_body(&template, &ctx)?;
        let allergies: Vec<AllergyAlertDto> = ctx.allergies.iter().map(alert_to_allergy_dto).collect();
        let requires_allergy_ack =
            DOCUMENT_PRESCRIPTION_CATEGORIES.contains(&template.category.as_str()) && !allergies.is_empty();
        Ok(DocumentPreviewDto {
            template_id: template.id.to_string(),
            category: template.category.clone(),
            title: template.title.clone(),
            requires_signature: template.requires_signature,
            rendered_content: rendered,
            allergy_alerts: allergies,
            requires_allergy_ack,
            free_placeholders: ctx.free_used,
            patient_id: ctx.patient.id.to_string(),
            patient_name: ctx.patient.display_name().to_string(),
            dentist_id: Some(ctx.dentist.id.to_string()),
            dentist_name: Some(ctx.dentist.nome.clone()),
        })
    }

    /// Renderiza o PDF real do documento sem persistir emissão (prévia para conferência).
    pub fn preview_document_pdf(&self, input: DocumentPreviewInput) -> AppResult<PdfArtifactDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        let template_id = parse_uuid(&input.template_id, "Modelo")?;
        let template = self
            .storage
            .find_document_template_by_id(template_id)?
            .ok_or_else(|| AppError::not_found("Modelo de documento não encontrado"))?;
        if !template.active {
            return Err(AppError::validation("Modelo de documento inativo"));
        }
        let ctx = self.resolve_document_context(
            &input.patient_id,
            &template,
            &input.dentist_id,
            &input.appointment_id,
            &input.variables,
            &actor,
        )?;
        let rendered = self.render_document_body(&template, &ctx)?;
        let is_prescription = DOCUMENT_PRESCRIPTION_CATEGORIES.contains(&template.category.as_str());
        let allergy_ack = is_prescription && !ctx.allergies.is_empty();
        let signer = PdfSigner {
            name: ctx.dentist.nome.clone(),
            cro: cro_label(&ctx.dentist),
            mode: "PAPER".to_string(),
            signed_at: format_datetime_br(ctx.now),
            signature: None,
        };
        let (pdf_bytes, _art) = self.build_document_pdf(
            &ctx,
            &template,
            &rendered,
            &signer,
            &ctx.allergies,
            allergy_ack,
            true,
            None,
        )?;
        let file_name = format!("previa-{}", document_file_name(Uuid::new_v4(), &template.category, ctx.patient.display_name(), ctx.now));
        Ok(PdfArtifactDto {
            file_name,
            pdf_base64: B64.encode(&pdf_bytes),
            page_count: pdf::count_pdf_pages(&pdf_bytes),
            pdf_sha256: crate::security::crypto::sha256_hex(&pdf_bytes),
        })
    }

    pub fn issue_document(&self, input: DocumentIssueInput) -> AppResult<IssuedDocumentDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        let template_id = parse_uuid(&input.template_id, "Modelo")?;
        let template = self
            .storage
            .find_document_template_by_id(template_id)?
            .ok_or_else(|| AppError::not_found("Modelo de documento não encontrado"))?;
        if !template.active {
            return Err(AppError::validation("Modelo de documento inativo"));
        }
        let ctx = self.resolve_document_context(
            &input.patient_id,
            &template,
            &input.dentist_id,
            &input.appointment_id,
            &input.variables,
            &actor,
        )?;
        let rendered = self.render_document_body(&template, &ctx)?;

        let signed_mode_raw = input.signed_mode.trim().to_uppercase();
        let signed_mode = if signed_mode_raw.is_empty() {
            "NONE".to_string()
        } else {
            signed_mode_raw
        };
        if !ANAMNESIS_SIGNED_MODES.contains(&signed_mode.as_str()) {
            return Err(AppError::validation(
                "Modo de assinatura inválido (use NONE, PAPER ou SCREEN)",
            ));
        }
        if template.requires_signature && signed_mode == "NONE" {
            return Err(AppError::validation(
                "Este documento exige assinatura (em papel ou assinatura na tela)",
            ));
        }
        if signed_mode != "NONE" && cro_label(&ctx.dentist).trim().is_empty() {
            return Err(AppError::validation(
                "Cadastre o CRO do cirurgião-dentista responsável antes de emitir este documento.",
            ));
        }
        let (signature_data, signature_image) = if signed_mode == "SCREEN" {
            let (data, image) = validate_signature_data(&input.signature_data)?;
            (Some(data), Some(image))
        } else {
            (None, None)
        };
        let signed_at = if signed_mode == "NONE" { None } else { Some(ctx.now) };

        let is_prescription = DOCUMENT_PRESCRIPTION_CATEGORIES.contains(&template.category.as_str());
        let allergy_alerts: Vec<AllergyAlertDto> = ctx.allergies.iter().map(alert_to_allergy_dto).collect();
        let requires_allergy_ack = is_prescription && !allergy_alerts.is_empty();
        if requires_allergy_ack && !input.allergy_acknowledged {
            let list = ctx
                .allergies
                .iter()
                .map(|a| a.descricao.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(AppError::conflict(format!(
                "Paciente possui alergia ativa registrada ({list}). Confirme a ciência do alerta de alergia para emitir a prescrição."
            )));
        }

        let signer = PdfSigner {
            name: ctx.dentist.nome.clone(),
            cro: cro_label(&ctx.dentist),
            mode: signed_mode.clone(),
            signed_at: format_datetime_br(ctx.now),
            signature: signature_image,
        };
        let issued_id = Uuid::new_v4();
        let (pdf_bytes, art) = self.build_document_pdf(
            &ctx,
            &template,
            &rendered,
            &signer,
            &ctx.allergies,
            requires_allergy_ack && input.allergy_acknowledged,
            false,
            Some(issued_id.to_string()),
        )?;
        let pdf_sha256 = crate::security::crypto::sha256_hex(&pdf_bytes);
        let content_sha256 = crate::security::crypto::sha256_hex(rendered.as_bytes());
        let page_count = pdf::count_pdf_pages(&pdf_bytes);

        let variables_meta: BTreeMap<String, String> = ctx
            .free_used
            .iter()
            .map(|k| (k.clone(), ctx.values.get(k).cloned().unwrap_or_default()))
            .collect();
        let metadata = json!({
            "schema": "document-v1",
            "template_id": template.id.to_string(),
            "category": template.category,
            "patient_id": ctx.patient.id.to_string(),
            "dentist_id": ctx.dentist.id.to_string(),
            "appointment_id": ctx.appointment_id.map(|u| u.to_string()),
            "signed_mode": signed_mode,
            "allergy_alerts": allergy_alerts,
            "allergy_acknowledged": requires_allergy_ack && input.allergy_acknowledged,
            "variables": variables_meta,
            "page_count": page_count,
        });
        let metadata_json = serde_json::to_string(&metadata)
            .map_err(|_| AppError::internal("Falha ao serializar os metadados do documento"))?;

        let record = IssuedDocumentRecord {
            id: issued_id,
            patient_id: ctx.patient.id,
            patient_name: ctx.patient.display_name().to_string(),
            dentist_id: Some(ctx.dentist.id),
            dentist_name: Some(ctx.dentist.nome.clone()),
            appointment_id: ctx.appointment_id,
            template_id: Some(template.id),
            category: template.category.clone(),
            title: template.title.clone(),
            rendered_content_snapshot: rendered,
            metadata_json,
            pdf_blob: pdf_bytes,
            pdf_sha256,
            signed_mode,
            signature_image: signature_data,
            content_sha256,
            signed_at,
            issued_at: ctx.now,
            issued_by: Some(actor.id),
            issued_by_name: Some(actor.display_name.clone()),
            theme_snapshot_json: Some(art.snapshot_json.clone()),
            logo_asset_sha256: art.logo_asset_sha256.clone(),
        };
        let size_bytes = record.pdf_blob.len() as i64;
        self.storage.insert_issued_document(&record)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "issued_document",
            Some(record.id.to_string()),
            format!("Documento emitido ({})", record.category),
        );
        audit.after_json = Some(
            json!({
                "category": record.category,
                "template_id": template.id.to_string(),
                "signed_mode": record.signed_mode,
                "allergy_alerts": allergy_alerts.len(),
                "allergy_acknowledged": requires_allergy_ack && input.allergy_acknowledged,
                "size_bytes": size_bytes,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(issued_to_dto(&record, size_bytes))
    }

    // -----------------------------------------------------------------------
    // PDF da anamnese (Fase 4 + motor PDF da Fase 5)
    // -----------------------------------------------------------------------

    fn anamnesis_rendered_text(
        record: &crate::ports::AnamnesisRecord,
        patient: &PatientRecord,
        dentist: Option<&DentistRecord>,
        clinic: &ClinicRecord,
    ) -> (String, Option<String>) {
        let answers = serde_json::from_str::<Value>(&record.answers_json).unwrap_or_else(|_| json!({}));
        let bool_answer = |key: &str| answers.get(key).and_then(Value::as_bool).unwrap_or(false);
        let text_answer = |key: &str| {
            answers
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let mut out = String::new();
        let _ = writeln!(out, "Paciente: {}", patient.display_name());
        if let Some(cpf) = patient.cpf.as_deref() {
            let _ = writeln!(out, "CPF: {}", format_cpf(cpf));
        }
        if let Some(birth) = patient.data_nascimento.as_deref() {
            let _ = writeln!(out, "Nascimento: {} ({})", format_birth_date(&Some(birth.to_string())), patient_age_label(&Some(birth.to_string()), today_display()));
        }
        if let Some(dentist) = dentist {
            let cro = cro_label(dentist);
            if cro.is_empty() {
                let _ = writeln!(out, "Dentista: {}", dentist.nome);
            } else {
                let _ = writeln!(out, "Dentista: {} ({})", dentist.nome, cro);
            }
        }
        let _ = writeln!(out, "Clínica: {}", clinic.nome_fantasia);
        let _ = writeln!(out);
        let _ = writeln!(out, "Queixa principal: {}", record.chief_complaint);
        if let Some(pa) = record.blood_pressure.as_deref().filter(|s| !s.trim().is_empty()) {
            let _ = writeln!(out, "Pressão arterial: {}", pa.trim());
        }
        if let Some(fc) = record.heart_rate_bpm {
            let _ = writeln!(out, "Frequência cardíaca: {} bpm", fc);
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "Respostas da anamnese:");
        let labels: [(&str, &str); 15] = [
            ("alergias", "Alergias"),
            ("medicamentos_em_uso", "Medicamentos em uso"),
            ("doencas_sistemicas", "Doenças sistêmicas"),
            ("cirurgias_previas", "Cirurgias prévias"),
            ("cardiopatia", "Cardiopatia"),
            ("hipertensao", "Hipertensão arterial"),
            ("diabetes", "Diabetes"),
            ("gestante", "Gestante"),
            ("tabagismo", "Tabagismo"),
            ("etilismo", "Etilismo"),
            ("anticoagulante", "Uso de anticoagulantes"),
            ("asma", "Asma"),
            ("epilepsia", "Epilepsia"),
            ("hepatite", "Hepatite"),
            ("hiv", "HIV"),
        ];
        let descriptions: [(&str, &str); 4] = [
            ("alergias", "alergias_descricao"),
            ("medicamentos_em_uso", "medicamentos_descricao"),
            ("doencas_sistemicas", "doencas_descricao"),
            ("cirurgias_previas", "cirurgias_descricao"),
        ];
        for (key, label) in labels {
            let yes = bool_answer(key);
            let desc_key = descriptions.iter().find(|(k, _)| *k == key).map(|(_, d)| *d);
            let desc = desc_key.map(text_answer).unwrap_or_default();
            if yes {
                if desc.is_empty() {
                    let _ = writeln!(out, "- {label}: Sim");
                } else {
                    let _ = writeln!(out, "- {label}: Sim — {desc}");
                }
            } else {
                let _ = writeln!(out, "- {label}: Não");
            }
        }
        let outras = text_answer("outras_informacoes");
        let _ = writeln!(out, "- Outras informações: {}", if outras.is_empty() { "Não informado".to_string() } else { outras });
        if let Some(obs) = record.observations.as_deref().filter(|s| !s.trim().is_empty()) {
            let _ = writeln!(out);
            let _ = writeln!(out, "Observações: {}", obs.trim());
        }
        let _ = writeln!(out);
        let signed_label = match record.signed_mode.as_str() {
            "SCREEN" => "Assinado na tela",
            "PAPER" => "Assinado em papel",
            _ => "Rascunho sem assinatura",
        };
        let _ = writeln!(out, "Assinatura: {signed_label}");
        if let Some(at) = record.signed_at {
            let _ = writeln!(out, "Assinado em: {}", format_datetime_br(at));
        }
        let _ = writeln!(out, "Registrado em: {}", format_datetime_br(record.created_at));
        let _ = writeln!(out, "Hash de integridade (SHA-256): {}", record.content_sha256);
        let allergy_warning = if bool_answer("alergias") {
            let desc = text_answer("alergias_descricao");
            if desc.is_empty() { None } else { Some(desc) }
        } else {
            None
        };
        (out, allergy_warning)
    }

    pub fn issue_anamnesis_pdf(&self, input: AnamnesisPdfInput) -> AppResult<IssuedDocumentDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        if !actor.role.can(Permission::AnamnesisView) {
            return Err(AppError::forbidden("Seu perfil não tem permissão para acessar a anamnese"));
        }
        let anamnesis_id = parse_uuid(&input.anamnesis_id, "Anamnese")?;
        let record = self
            .storage
            .find_anamnesis_by_id(anamnesis_id)?
            .ok_or_else(|| AppError::not_found("Registro de anamnese não encontrado"))?;
        let patient = self
            .storage
            .find_patient_by_id(record.patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let dentist = match record.dentist_id {
            Some(id) => self.storage.find_dentist_by_id(id)?,
            None => None,
        };
        let now = self.now();
        let (rendered, allergy_warning) = Self::anamnesis_rendered_text(&record, &patient, dentist.as_ref(), &clinic);

        let clinic_cfo = self.load_clinic_cfo_dto();
        let art_ctx = ArtGenCtx {
            clinic: &clinic,
            clinic_cfo: clinic_cfo.as_ref(),
            dentist: dentist.as_ref(),
            patient: Some(&patient),
            now,
        };
        let art = self.resolve_art_for("FICHA_CLINICA", "Ficha de anamnese", &art_ctx)?;
        let issued_id = Uuid::new_v4();
        let mut doc = self.themed_builder(
            &art,
            clinic_pdf_subtitle(&clinic),
            clinic.rodape_pdf.clone().unwrap_or_default(),
            String::new(),
            String::new(),
            "",
            false,
            Some(issued_id.to_string()),
        );
        if !art.header_text.trim().is_empty() {
            doc.muted_line(&art.header_text, 8.6);
        }
        doc.title(&art.title);
        doc.muted_line(
            &join_non_empty(
                &[
                    document_category_label("ANAMNESIS").to_string(),
                    format!("Registro de {}", format_datetime_br(record.created_at)),
                ],
                " · ",
            ),
            9.0,
        );
        doc.spacer(6.0);
        if !art.intro_text.trim().is_empty() {
            doc.paragraph(&art.intro_text, 10.0, false);
        }
        let card_lines = vec![
            patient.display_name().to_string(),
            format!(
                "CPF: {} · Nascimento: {}",
                patient.cpf.as_deref().map(format_cpf).unwrap_or_default(),
                format_birth_date(&patient.data_nascimento)
            ),
            format_patient_address(&patient),
        ];
        doc.patient_card(Some("Paciente"), &card_lines);
        if let Some(desc) = allergy_warning.as_deref() {
            doc.callout(
                "ALERGIA DECLARADA NA ANAMNESE",
                desc,
                CalloutTone::Danger,
            );
        }
        doc.paragraph(&rendered, 10.5, false);
        if !art.closing_text.trim().is_empty() {
            doc.spacer(4.0);
            doc.paragraph(&art.closing_text, 9.6, false);
        }
        doc.spacer(14.0);

        let signature_image = if record.signed_mode == "SCREEN" {
            record
                .signature_data
                .as_deref()
                .and_then(|data| pdf::decode_png_data_url(data).ok())
        } else {
            None
        };
        let signer = PdfSigner {
            name: dentist.as_ref().map(|d| d.nome.clone()).unwrap_or_else(|| clinic.nome_fantasia.clone()),
            cro: dentist.as_ref().map(cro_label).unwrap_or_default(),
            mode: record.signed_mode.clone(),
            signed_at: record.signed_at.map(format_datetime_br).unwrap_or_default(),
            signature: signature_image,
        };
        doc.signature(&signer);
        let pdf_bytes = doc.finish();
        let pdf_sha256 = crate::security::crypto::sha256_hex(&pdf_bytes);
        let page_count = pdf::count_pdf_pages(&pdf_bytes);
        let metadata = json!({
            "schema": "issued-anamnesis-v1",
            "anamnesis_id": record.id.to_string(),
            "anamnesis_content_sha256": record.content_sha256,
            "signed_mode": record.signed_mode,
            "has_signature": record.signature_data.is_some(),
            "allergy_alerts": [],
            "allergy_acknowledged": false,
            "page_count": page_count,
        });
        let metadata_json = serde_json::to_string(&metadata)
            .map_err(|_| AppError::internal("Falha ao serializar os metadados do PDF da anamnese"))?;

        let issued = IssuedDocumentRecord {
            id: issued_id,
            patient_id: patient.id,
            patient_name: patient.display_name().to_string(),
            dentist_id: record.dentist_id,
            dentist_name: dentist.as_ref().map(|d| d.nome.clone()),
            appointment_id: None,
            template_id: None,
            category: "ANAMNESIS".into(),
            title: "Ficha de anamnese".into(),
            rendered_content_snapshot: rendered,
            metadata_json,
            pdf_blob: pdf_bytes,
            pdf_sha256,
            signed_mode: record.signed_mode.clone(),
            signature_image: record.signature_data.clone(),
            content_sha256: record.content_sha256.clone(),
            signed_at: record.signed_at,
            issued_at: now,
            issued_by: Some(actor.id),
            issued_by_name: Some(actor.display_name.clone()),
            theme_snapshot_json: Some(art.snapshot_json.clone()),
            logo_asset_sha256: art.logo_asset_sha256.clone(),
        };
        let size_bytes = issued.pdf_blob.len() as i64;
        self.storage.insert_issued_document(&issued)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "issued_document",
            Some(issued.id.to_string()),
            "PDF da anamnese gerado",
        );
        audit.after_json = Some(
            json!({
                "category": "ANAMNESIS",
                "anamnesis_id": record.id.to_string(),
                "signed_mode": record.signed_mode,
                "size_bytes": size_bytes,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(issued_to_dto(&issued, size_bytes))
    }

    // -----------------------------------------------------------------------
    // Documentos emitidos
    // -----------------------------------------------------------------------

    fn load_issued_for_actor(&self, id: &str, actor: &UserRecord) -> AppResult<IssuedDocumentRecord> {
        let doc_id = parse_uuid(id, "Documento")?;
        let record = self
            .storage
            .find_issued_document_by_id(doc_id)?
            .ok_or_else(|| AppError::not_found("Documento emitido não encontrado"))?;
        if record.category == "ANAMNESIS" && !actor.role.can(Permission::AnamnesisView) {
            return Err(AppError::forbidden(
                "Seu perfil não tem permissão para acessar o PDF da anamnese",
            ));
        }
        Ok(record)
    }

    pub fn list_issued_documents(&self, filter: DocumentFilter) -> AppResult<Vec<IssuedDocumentSummaryDto>> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        let patient_id = match filter.patient_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => Some(parse_uuid(raw, "Paciente")?),
            None => None,
        };
        let category = match filter.category.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let up = raw.to_uppercase();
                if up == "ANAMNESIS" || document_category_label(&up) != "Documento" {
                    Some(up)
                } else {
                    return Err(AppError::validation("Categoria de documento inválida"));
                }
            }
            None => None,
        };
        let date_from = parse_filter_date(filter.date_from.as_deref(), "Data inicial")?;
        let date_to = parse_filter_date(filter.date_to.as_deref(), "Data final")?;
        if let (Some(from), Some(to)) = (date_from, date_to) {
            if from > to {
                return Err(AppError::validation(
                    "A data inicial do filtro não pode ser posterior à data final",
                ));
            }
        }
        let signed_mode = match filter.signed_mode.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let up = raw.to_uppercase();
                if ["PAPER", "SCREEN", "NONE"].contains(&up.as_str()) {
                    Some(up)
                } else {
                    return Err(AppError::validation(
                        "Situação de assinatura inválida (use PAPER, SCREEN ou NONE)",
                    ));
                }
            }
            None => None,
        };
        let can_anamnesis = actor.role.can(Permission::AnamnesisView);
        let rows = self
            .storage
            .list_issued_documents(patient_id, category.as_deref())?;
        Ok(rows
            .into_iter()
            .filter(|r| r.category != "ANAMNESIS" || can_anamnesis)
            .filter(|r| {
                if let Some(mode) = signed_mode.as_deref() {
                    if r.signed_mode != mode {
                        return false;
                    }
                }
                if date_from.is_some() || date_to.is_some() {
                    let day = to_display_tz(r.issued_at).date_naive();
                    if let Some(from) = date_from {
                        if day < from {
                            return false;
                        }
                    }
                    if let Some(to) = date_to {
                        if day > to {
                            return false;
                        }
                    }
                }
                true
            })
            .map(summary_to_dto)
            .collect())
    }

    pub fn get_issued_document(&self, id: &str) -> AppResult<IssuedDocumentDto> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        let record = self.load_issued_for_actor(id, &actor)?;
        self.log_patient_access(
            &actor,
            record.patient_id,
            AuditAction::View,
            "Documento emitido visualizado",
        )?;
        let size_bytes = record.pdf_blob.len() as i64;
        Ok(issued_to_dto(&record, size_bytes))
    }

    pub fn document_pdf(&self, id: &str) -> AppResult<IssuedDocumentPdfDto> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        let record = self.load_issued_for_actor(id, &actor)?;
        self.log_patient_access(
            &actor,
            record.patient_id,
            AuditAction::View,
            "PDF do documento emitido visualizado",
        )?;
        let page_count = pdf::count_pdf_pages(&record.pdf_blob);
        let file_name = document_file_name(record.id, &record.category, &record.patient_name, record.issued_at);
        Ok(IssuedDocumentPdfDto {
            id: record.id.to_string(),
            file_name,
            pdf_base64: B64.encode(&record.pdf_blob),
            size_bytes: record.pdf_blob.len() as i64,
            pdf_sha256: record.pdf_sha256,
            page_count,
        })
    }

    pub fn save_document_copy(&self, id: &str) -> AppResult<SavedDocumentDto> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        let record = self.load_issued_for_actor(id, &actor)?;
        let file_name = document_file_name(record.id, &record.category, &record.patient_name, record.issued_at);
        let path = self.storage.save_document_copy(&file_name, &record.pdf_blob)?;
        let size_bytes = record.pdf_blob.len() as i64;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "issued_document",
            Some(record.id.to_string()),
            format!("Cópia do PDF salva em data/documents ({})", record.category),
        );
        self.storage.append_audit(&audit)?;
        Ok(SavedDocumentDto {
            file_name,
            path,
            size_bytes,
        })
    }

    /// Salva cópia fora do banco criptografado exigindo finalidade declarada e auditoria detalhada.
    pub fn save_document_copy_audited(&self, id: &str, reason: &str) -> AppResult<SavedDocumentDto> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        let reason = required_text(reason, "Finalidade da cópia", 300)?;
        let record = self.load_issued_for_actor(id, &actor)?;
        let file_name = document_file_name(record.id, &record.category, &record.patient_name, record.issued_at);
        let path = self.storage.save_document_copy(&file_name, &record.pdf_blob)?;
        let size_bytes = record.pdf_blob.len() as i64;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "issued_document",
            Some(record.id.to_string()),
            format!(
                "Cópia do PDF salva em data/documents ({}) — finalidade: {reason}",
                record.category
            ),
        );
        audit.after_json = Some(
            json!({
                "document_id": record.id.to_string(),
                "category": record.category,
                "patient_id": record.patient_id.to_string(),
                "reason": reason,
                "path": path,
                "file_name": file_name,
                "size_bytes": size_bytes,
                "outside_encrypted_db": true,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(SavedDocumentDto {
            file_name,
            path,
            size_bytes,
        })
    }

    /// Salva a cópia em `data/documents/` antes de enviar à impressora e audita como impressão.
    pub fn prepare_document_print(&self, id: &str) -> AppResult<SavedDocumentDto> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        let record = self.load_issued_for_actor(id, &actor)?;
        let file_name = document_file_name(record.id, &record.category, &record.patient_name, record.issued_at);
        let path = self.storage.save_document_copy(&file_name, &record.pdf_blob)?;
        let size_bytes = record.pdf_blob.len() as i64;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Print,
            "issued_document",
            Some(record.id.to_string()),
            format!("PDF enviado para impressão ({})", record.category),
        );
        self.storage.append_audit(&audit)?;
        Ok(SavedDocumentDto {
            file_name,
            path,
            size_bytes,
        })
    }

    // -----------------------------------------------------------------------
    // Modelos e mensagens de WhatsApp
    // -----------------------------------------------------------------------

    pub fn list_whatsapp_templates(&self, include_inactive: bool) -> AppResult<Vec<WhatsappTemplateDto>> {
        let actor = self.require_any_permission(&[Permission::WhatsappUse, Permission::WhatsappTemplatesManage])?;
        let include_inactive = include_inactive && actor.role.can(Permission::WhatsappTemplatesManage);
        let rows = self.storage.list_whatsapp_templates(include_inactive)?;
        Ok(rows.into_iter().map(whatsapp_template_to_dto).collect())
    }

    pub fn save_whatsapp_template(&self, input: WhatsappTemplateInput) -> AppResult<WhatsappTemplateDto> {
        let actor = self.require_permission(Permission::WhatsappTemplatesManage)?;
        let now = self.now();
        let category = input.category.trim().to_uppercase();
        if !WHATSAPP_TEMPLATE_CATEGORIES.contains(&category.as_str()) {
            return Err(AppError::validation("Categoria de modelo de WhatsApp inválida"));
        }
        validate_non_empty("Título", &input.title, WHATSAPP_TEMPLATE_TITLE_MAX)?;
        let title = clean_single_line(&input.title, WHATSAPP_TEMPLATE_TITLE_MAX)?;
        let body_template = clean_multiline(&input.body_template, WHATSAPP_TEMPLATE_BODY_MAX)?;
        if body_template.is_empty() {
            return Err(AppError::validation("Mensagem do modelo é obrigatória"));
        }
        let placeholders = extract_placeholders(&body_template)?;
        for name in &placeholders {
            if !WHATSAPP_PLACEHOLDERS.contains(&name.as_str()) {
                return Err(AppError::validation(format!(
                    "Placeholder desconhecido no modelo de WhatsApp: {{{{{name}}}}}"
                )));
            }
        }
        if !(0..=9999).contains(&input.sort_order) {
            return Err(AppError::validation("Ordem do modelo deve estar entre 0 e 9999"));
        }

        let (record, action, summary) = match opt_uuid(&input.id, "Modelo")? {
            Some(id) => {
                let existing = self
                    .storage
                    .find_whatsapp_template_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Modelo de WhatsApp não encontrado"))?;
                let record = WhatsappTemplateRecord {
                    id: existing.id,
                    category,
                    title,
                    body_template,
                    active: input.active,
                    sort_order: input.sort_order,
                    created_at: existing.created_at,
                    updated_at: now,
                };
                (record, AuditAction::Update, "Modelo de WhatsApp atualizado")
            }
            None => {
                let record = WhatsappTemplateRecord {
                    id: Uuid::new_v4(),
                    category,
                    title,
                    body_template,
                    active: input.active,
                    sort_order: input.sort_order,
                    created_at: now,
                    updated_at: now,
                };
                (record, AuditAction::Create, "Modelo de WhatsApp criado")
            }
        };

        if action == AuditAction::Update {
            self.storage.update_whatsapp_template(&record)?;
        } else {
            self.storage.insert_whatsapp_template(&record)?;
        }
        let mut audit = self.make_audit(
            Some(&actor),
            action,
            "whatsapp_template",
            Some(record.id.to_string()),
            format!("{summary} ({})", record.category),
        );
        audit.after_json = Some(
            json!({
                "category": record.category,
                "active": record.active,
                "sort_order": record.sort_order,
                "placeholders": placeholders.len(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(whatsapp_template_to_dto(record))
    }

    pub fn render_whatsapp_template(&self, input: WhatsappRenderInput) -> AppResult<WhatsappRenderDto> {
        let actor = self.require_permission(Permission::WhatsappUse)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;

        // Sanitização e validação do telefone: entrada explícita ou cadastro do paciente.
        let raw_phone = if !input.phone.trim().is_empty() {
            input.phone.clone()
        } else {
            patient
                .whatsapp
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| patient.telefone.clone().filter(|s| !s.trim().is_empty()))
                .unwrap_or_default()
        };
        if raw_phone.trim().is_empty() {
            return Err(AppError::validation(
                "Paciente não possui WhatsApp ou telefone cadastrado",
            ));
        }
        let phone = PhoneBr::parse_whatsapp(&raw_phone)?;

        let (template_id, base_body): (Option<Uuid>, String) = match input
            .template_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw_id) => {
                let id = parse_uuid(raw_id, "Modelo")?;
                let template = self
                    .storage
                    .find_whatsapp_template_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Modelo de WhatsApp não encontrado"))?;
                if !template.active {
                    return Err(AppError::validation("Modelo de WhatsApp inativo"));
                }
                (Some(id), template.body_template)
            }
            None => (None, input.body.clone()),
        };
        if base_body.trim().is_empty() {
            return Err(AppError::validation("Mensagem é obrigatória"));
        }
        // Valida placeholders mesmo em mensagem personalizada (evita chaves inválidas).
        let placeholders = extract_placeholders(&base_body)?;
        for name in &placeholders {
            if !WHATSAPP_PLACEHOLDERS.contains(&name.as_str()) {
                return Err(AppError::validation(format!(
                    "Placeholder desconhecido na mensagem: {{{{{name}}}}}"
                )));
            }
        }

        let clinic = self.storage.load_clinic()?;
        let clinic_name = clinic
            .as_ref()
            .map(|c| c.nome_fantasia.clone())
            .unwrap_or_else(|| "clínica".to_string());
        let mut values: BTreeMap<String, String> = BTreeMap::new();
        for key in WHATSAPP_PLACEHOLDERS {
            values.insert(key.to_string(), String::new());
        }
        values.insert("paciente".into(), patient.display_name().to_string());
        values.insert("clinica".into(), clinic_name);
        values.insert("data_extenso".into(), date_extenso(now));
        if let Some(c) = clinic.as_ref() {
            values.insert("endereco".into(), format_clinic_address(c));
            values.insert(
                "telefone".into(),
                c.telefone.clone().or_else(|| c.whatsapp.clone()).unwrap_or_default(),
            );
            values.insert("whatsapp".into(), c.whatsapp.clone().unwrap_or_default());
            values.insert("email".into(), c.email.clone().unwrap_or_default());
        }
        if let Some(dentist_id) = opt_uuid(&input.dentist_id, "Dentista")? {
            if let Some(dentist) = self.storage.find_dentist_by_id(dentist_id)? {
                values.insert("dentista".into(), dentist.nome);
            }
        }
        for (raw_key, raw_value) in &input.variables {
            let key = raw_key.trim().to_lowercase();
            if !WHATSAPP_PLACEHOLDERS.contains(&key.as_str()) {
                return Err(AppError::validation(format!(
                    "Campo variável desconhecido: '{raw_key}'"
                )));
            }
            let value = clean_single_line(raw_value, WHATSAPP_VARIABLE_MAX)?;
            values.insert(key, value);
        }
        let rendered = render_placeholders(&base_body, &values);
        let message = sanitize_whatsapp_message(&rendered)?;
        let url = phone.whatsapp_url(&message);
        let _ = actor;
        Ok(WhatsappRenderDto {
            template_id: template_id.map(|u| u.to_string()),
            patient_id: patient.id.to_string(),
            patient_name: patient.display_name().to_string(),
            message,
            phone: phone.as_str().to_string(),
            url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_and_renders_placeholders() {
        let found = extract_placeholders("Olá {{paciente}}, {{ clinica }} e {{paciente}}! {{vazio}}").unwrap();
        assert_eq!(found, vec!["paciente", "clinica", "vazio"]);
        let mut values = BTreeMap::new();
        values.insert("paciente".to_string(), "Maria".to_string());
        values.insert("clinica".to_string(), "Sorriso".to_string());
        assert_eq!(
            render_placeholders("Olá {{paciente}} da {{clinica}} — {{ausente}}!", &values),
            "Olá Maria da Sorriso — !"
        );
        assert!(extract_placeholders("Olá {{paciente").is_err());
        assert!(extract_placeholders("Olá {{nome inválido}}").is_err());
        assert!(extract_placeholders("Olá {{}}").is_err());
    }

    #[test]
    fn sanitizes_whatsapp_messages_and_rejects_empty() {
        let msg = sanitize_whatsapp_message("  Olá,\r\n\r\n\r\n  tudo   bem?\tSim  ").unwrap();
        assert_eq!(msg, "Olá,\n\ntudo bem? Sim");
        assert!(sanitize_whatsapp_message("   \n  ").is_err());
        let long = "a".repeat(WHATSAPP_MESSAGE_MAX + 1);
        assert!(sanitize_whatsapp_message(&long).is_err());
    }

    #[test]
    fn formats_dates_and_slugs() {
        let dt = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 30, 21, 5, 0).unwrap();
        assert_eq!(date_extenso(dt), "30 de dezembro de 2026");
        assert_eq!(slugify("Maria da Silva Santos", 28), "maria-da-silva-santos");
        assert_eq!(slugify("José Álvares Ç", 28), "jose-alvares-c");
        assert_eq!(slugify("!!!", 28), "paciente");
        let file = document_file_name(Uuid::nil(), "PRESCRIPTION", "Ana", dt);
        assert!(file.starts_with("prescription-ana-20261230-"));
        assert!(file.ends_with(".pdf"));
    }

    #[test]
    fn parses_hex_color_and_metadata() {
        assert_eq!(parse_hex_rgb("#2563EB", [0, 0, 0]), [0x25, 0x63, 0xEB]);
        assert_eq!(parse_hex_rgb("inválida", [1, 2, 3]), [1, 2, 3]);
        let (alerts, ack) = metadata_allergies(
            &json!({"allergy_alerts":[{"id":"a","tipo":"ALERGIA","descricao":"Dipirona","severidade":"CRITICO","source":"ANAMNESE"}],"allergy_acknowledged":true}).to_string(),
        );
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].descricao, "Dipirona");
        assert!(ack);
        let (a2, k2) = metadata_allergies("não é json");
        assert!(a2.is_empty() && !k2);
    }

    #[test]
    fn birth_date_and_age_labels() {
        assert_eq!(format_birth_date(&Some("1990-05-20".into())), "20/05/1990");
        assert_eq!(format_birth_date(&Some("x".into())), "");
        let today = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        assert_eq!(patient_age_label(&Some("1990-05-20".into()), today), "36 anos");
    }
}
