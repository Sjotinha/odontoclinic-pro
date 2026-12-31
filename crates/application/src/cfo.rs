//! Casos de uso da Fase 8 — conformidade com o Manual do Prontuário do Paciente (CFO):
//! configuração CFO da clínica, dados complementares do paciente, exame clínico, diagnósticos,
//! anexos 2–10 com emissão imutável em PDF, retenção/capacidade civil, auditoria de acesso
//! (LGPD), exportação da cópia integral e PDF vetorial do odontograma.

use crate::cfo_pdf::{self, AnnexSign, PdfDocMeta};
use crate::clinico_util::{opt_text, opt_uuid, parse_uuid, required_text};
use crate::document_art::{art_doc_type_for_cfo_annex, ArtGenCtx};
use crate::core::AppCore;
use crate::documents::{document_file_name, format_patient_address, issued_to_dto};
use crate::odontogram::parse_birth_date;
use crate::pdf;
use crate::ports::*;
use chrono::{DateTime, Utc};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::cfo;
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::format_brl;
use odontoclinic_shared::time::{format_datetime_br, parse_iso_utc, to_display_tz, to_iso_utc, today_display};
use serde_json::{json, Map, Value};
use uuid::Uuid;

const MAX_SHORT: usize = 160;
const MAX_TEXT: usize = 4000;
const MAX_PAYLOAD_CHARS: usize = 120_000;

fn parse_object(raw: &str) -> Value {
    match serde_json::from_str::<Value>(raw) {
        Ok(v @ Value::Object(_)) => v,
        _ => json!({}),
    }
}

fn text_of(opt: &Option<String>) -> String {
    opt.clone().unwrap_or_default()
}


fn validate_text(raw: &str, label: &str, max: usize) -> AppResult<Option<String>> {
    opt_text(raw, label, max)
}

fn clinic_cfo_to_dto(r: ClinicCfoRecord) -> ClinicCfoDto {
    ClinicCfoDto {
        entity_type: if r.entity_type == "PF" { "PF".to_string() } else { "PJ".to_string() },
        professional_name: text_of(&r.professional_name),
        professional_cro_numero: text_of(&r.professional_cro_numero),
        professional_cro_uf: text_of(&r.professional_cro_uf),
        epao_cro_registration: text_of(&r.epao_cro_registration),
        cnes: text_of(&r.cnes),
        rt_name: text_of(&r.rt_name),
        rt_cro_numero: text_of(&r.rt_cro_numero),
        rt_cro_uf: text_of(&r.rt_cro_uf),
        extra: parse_object(&r.cfo_json),
    }
}

fn patient_extra_to_dto(rec: PatientCfoExtraRecord) -> PatientCfoExtraDto {
    let mut dto: PatientCfoExtraDto = serde_json::from_str(&rec.cfo_json).unwrap_or_default();
    if let Some(ns) = rec.nome_social.filter(|s| !s.trim().is_empty()) {
        dto.nome_social = ns;
    }
    if !dto.extra.is_object() {
        dto.extra = json!({});
    }
    dto
}

fn exam_to_dto(r: PhysicalExamRecord) -> PhysicalExamDto {
    PhysicalExamDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        dentist_id: r.dentist_id.map(|u| u.to_string()),
        dentist_name: r.dentist_name,
        exam_date: to_iso_utc(r.exam_date),
        biotype: text_of(&r.biotype),
        heart_rate_bpm: r.heart_rate_bpm,
        blood_pressure: text_of(&r.blood_pressure),
        ambulation: text_of(&r.ambulation),
        emotional_state: text_of(&r.emotional_state),
        facial_symmetry: text_of(&r.facial_symmetry),
        lymph_nodes: text_of(&r.lymph_nodes),
        extraoral: text_of(&r.extraoral),
        intraoral: text_of(&r.intraoral),
        occlusion_angle: text_of(&r.occlusion_angle),
        anterior_guidance: text_of(&r.anterior_guidance),
        laterality: text_of(&r.laterality),
        occlusal_interferences: text_of(&r.occlusal_interferences),
        dtm: text_of(&r.dtm),
        diagnosis: r.diagnosis,
        notes: text_of(&r.notes),
        extra: parse_object(&r.cfo_json),
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn diagnosis_to_dto(r: ClinicalDiagnosisRecord) -> ClinicalDiagnosisDto {
    ClinicalDiagnosisDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        physical_exam_id: r.physical_exam_id.map(|u| u.to_string()),
        dentist_id: r.dentist_id.map(|u| u.to_string()),
        description: r.description,
        cid: text_of(&r.cid),
        suspected_lesion: r.suspected_lesion,
        referral_required: r.referral_required,
        created_by_name: r.created_by_name,
        created_at: to_iso_utc(r.created_at),
    }
}

fn annex_to_dto(r: CfoAnnexRecord) -> CfoAnnexDto {
    CfoAnnexDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        patient_name: r.patient_name,
        dentist_id: r.dentist_id.map(|u| u.to_string()),
        annex_type: r.annex_type.clone(),
        annex_label: cfo_annex_type_label(&r.annex_type).to_string(),
        title: r.title,
        status: r.status,
        payload: parse_object(&r.payload_json),
        issued_document_id: r.issued_document_id.map(|u| u.to_string()),
        created_by_name: r.created_by_name,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
    }
}

fn normalize_annex_type(raw: &str) -> AppResult<String> {
    let up = raw.trim().to_uppercase();
    if CFO_ANNEX_TYPES.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(AppError::validation("Tipo de anexo CFO inválido"))
    }
}

fn payload_str<'a>(payload: &'a Value, key: &str) -> &'a str {
    payload.get(key).and_then(Value::as_str).map(str::trim).unwrap_or("")
}

fn payload_has_items(payload: &Value, key: &str) -> bool {
    payload
        .get(key)
        .and_then(Value::as_array)
        .map(|a| !a.is_empty())
        .unwrap_or(false)
}

fn payload_items<'a>(payload: &'a Value, key: &str) -> &'a [Value] {
    payload
        .get(key)
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

fn payload_item_text(item: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(s) = item.get(*key).and_then(Value::as_str) {
            let t = s.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    String::new()
}

fn validate_annex_payload(annex_type: &str, payload: &Value) -> AppResult<Value> {
    let obj = match payload {
        Value::Object(map) => map.clone(),
        Value::Null => Map::new(),
        _ => return Err(AppError::validation("Os dados do anexo devem ser um objeto JSON")),
    };
    let mut cleaned = Map::new();
    for (k, v) in obj {
        let key = k.trim().to_string();
        if key.is_empty() || key.len() > 60 {
            return Err(AppError::validation("Campo inválido nos dados do anexo"));
        }
        let value = match v {
            Value::String(s) => Value::String(s.trim().to_string()),
            other => other,
        };
        cleaned.insert(key, value);
    }
    let value = Value::Object(cleaned);
    let require = |key: &str, label: &str| -> AppResult<()> {
        if payload_str(&value, key).is_empty() {
            Err(AppError::validation(format!("{label} é obrigatório no anexo")))
        } else {
            Ok(())
        }
    };
    match annex_type {
        "CONTRACT" => {
            require("object", "Objeto do contrato")?;
            require("payment_terms", "Forma de pagamento")?;
        }
        "TCLE" => {
            require("procedure_name", "Procedimento")?;
            require("procedure_description", "Descrição do procedimento")?;
            require("alternatives", "Alternativas de tratamento")?;
            require("risks", "Riscos e complicações")?;
            require("care", "Cuidados e orientações")?;
        }
        "COMPLEMENTARY_EXAMS" => {
            if !payload_has_items(&value, "items") {
                require("exam_name", "Exame")?;
            }
        }
        "IMAGING" => {
            if !payload_has_items(&value, "items") {
                require("kind", "Tipo de imagem/registro")?;
            }
        }
        "CERTIFICATE" => {
            let kind = payload_str(&value, "certificate_kind");
            const KINDS: [&str; 7] = [
                "ATESTADO",
                "ATESTADO_CID",
                "ATESTADO_MENOR",
                "DECLARACAO_COMPARECIMENTO_PACIENTE",
                "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE",
                "DECLARACAO_ACOMPANHAMENTO",
                "DECLARACAO_TRABALHO",
            ];
            if kind.is_empty() || !KINDS.contains(&kind) {
                return Err(AppError::validation("Tipo de atestado/declaração inválido"));
            }
            require("purpose", "Fim específico")?;
            require("date", "Data")?;
            let is_atestado = kind.starts_with("ATESTADO");
            let is_declaracao = kind.starts_with("DECLARACAO");
            if is_atestado {
                let cid = payload_str(&value, "cid_code");
                if cid.is_empty() {
                    return Err(AppError::validation(
                        "Atestado de afastamento exige o Código CID-11 (código e descrição)",
                    ));
                }
                if !cid.chars().any(|c| c.is_alphabetic()) {
                    return Err(AppError::validation(
                        "Informe o Código CID-11 válido (ex.: K08.8 ou DA08.0)",
                    ));
                }
                if kind == "ATESTADO_MENOR" {
                    let extenso = payload_str(&value, "absence_days_extenso");
                    let days = value.get("absence_days").and_then(Value::as_i64).unwrap_or(0);
                    if days <= 0 || extenso.is_empty() || !extenso.chars().any(|c| c.is_alphabetic()) {
                        return Err(AppError::validation(
                            "Informe os dias de repouso e o período por extenso (ex.: 3 (três) dias)",
                        ));
                    }
                } else {
                    let amount = payload_str(&value, "absence_amount");
                    if amount.is_empty() || !amount.chars().any(|c| c.is_alphabetic()) {
                        return Err(AppError::validation(
                            "Informe o tempo de afastamento por extenso (ex.: 2 (dois) dias)",
                        ));
                    }
                }
            }
            if is_declaracao && !payload_str(&value, "cid_code").is_empty() {
                return Err(AppError::validation(
                    "Declaração de comparecimento não deve informar CID. Use o modelo de atestado.",
                ));
            }
            if kind == "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE" {
                require("companion_name", "Nome do acompanhante")?;
            }
            if kind == "DECLARACAO_ACOMPANHAMENTO" && payload_str(&value, "responsible_name").is_empty() {
                // pode vir do cadastro do paciente; validado na emissão
            }
        }
        "PRESCRIPTION" => {
            let ptype = payload_str(&value, "prescription_type");
            if !ptype.is_empty() && ptype != "SIMPLES" && ptype != "CONTROLE_ESPECIAL" {
                return Err(AppError::validation(
                    "Tipo de receita inválido (use SIMPLES ou CONTROLE_ESPECIAL)",
                ));
            }
            if !payload_has_items(&value, "items") {
                require("medication", "Medicamento")?;
                require("posology", "Posologia")?;
            } else if ptype == "CONTROLE_ESPECIAL" {
                for (idx, item) in payload_items(&value, "items").iter().enumerate() {
                    let med = payload_item_text(item, &["medication", "name"]);
                    let pos = payload_item_text(item, &["posology", "dosage"]);
                    if med.is_empty() {
                        return Err(AppError::validation(format!(
                            "Informe o medicamento do item {} da receita de controle especial",
                            idx + 1
                        )));
                    }
                    if pos.is_empty() {
                        return Err(AppError::validation(format!(
                            "Informe a posologia do item {} da receita de controle especial",
                            idx + 1
                        )));
                    }
                }
            }
        }
        "REFERRAL" => {
            let kind = payload_str(&value, "referral_kind");
            if !kind.is_empty() && kind != "MEDICAL" && kind != "DENTAL" {
                return Err(AppError::validation("Tipo de encaminhamento inválido (MEDICAL ou DENTAL)"));
            }
            require("specialty", "Especialidade")?;
            require("summary", "Resumo clínico")?;
            require("procedure_name", "Procedimento")?;
            let ret = payload_str(&value, "return_intent");
            if ret != "WITH_RETURN" && ret != "WITHOUT_RETURN" {
                return Err(AppError::validation("Informe se o encaminhamento é com ou sem retorno"));
            }
        }
        "DELIVERY_RECEIPT" => {
            require("recipient_name", "Nome do recebedor")?;
            if !payload_has_items(&value, "items") {
                return Err(AppError::validation("Informe ao menos um item entregue"));
            }
            let means = payload_str(&value, "delivery_means");
            if !matches!(means, "PHYSICAL" | "DIGITAL" | "EMAIL") {
                return Err(AppError::validation("Meio de entrega inválido (PHYSICAL, DIGITAL ou EMAIL)"));
            }
            let nature = payload_str(&value, "original_or_copy");
            if !nature.is_empty() && nature != "ORIGINAL" && nature != "COPY" {
                return Err(AppError::validation("Natureza do documento inválida (ORIGINAL ou COPY)"));
            }
        }
        "IMAGE_AUTHORIZATION" => {
            let subject = payload_str(&value, "subject_type");
            if subject != "ADULT" && subject != "MINOR" {
                return Err(AppError::validation("Titular da autorização inválido (ADULT ou MINOR)"));
            }
            require("purposes", "Finalidades")?;
            require("means", "Meios de divulgação")?;
            if subject == "MINOR" {
                require("responsible_name", "Nome do Responsável Legal")?;
            }
        }
        _ => {}
    }
    let serialized = serde_json::to_string(&value)
        .map_err(|_| AppError::internal("Falha ao serializar os dados do anexo"))?;
    if serialized.chars().count() > MAX_PAYLOAD_CHARS {
        return Err(AppError::validation("Dados do anexo excedem o tamanho máximo permitido"));
    }
    Ok(value)
}

fn annex_category(annex_type: &str, payload: &Value) -> &'static str {
    match annex_type {
        "CONTRACT" => "CONTRACT",
        "TCLE" => "TCLE",
        "COMPLEMENTARY_EXAMS" => "COMPLEMENTARY_EXAMS",
        "IMAGING" => "IMAGING",
        "CERTIFICATE" => {
            if payload_str(payload, "certificate_kind") == "DECLARACAO_TRABALHO" {
                "CERTIFICATE_WORK"
            } else {
                "CERTIFICATE_ATTENDANCE"
            }
        }
        "PRESCRIPTION" => "PRESCRIPTION",
        "REFERRAL" => "REFERRAL",
        "DELIVERY_RECEIPT" => "DELIVERY_RECEIPT",
        "IMAGE_AUTHORIZATION" => "IMAGE_AUTHORIZATION",
        _ => "CONTRACT",
    }
}

fn needs_patient_signature(annex_type: &str) -> bool {
    matches!(
        annex_type,
        "CONTRACT" | "TCLE" | "IMAGE_AUTHORIZATION" | "CERTIFICATE" | "DELIVERY_RECEIPT"
    )
}

fn needs_professional_signature(annex_type: &str) -> bool {
    matches!(
        annex_type,
        "CONTRACT" | "TCLE" | "CERTIFICATE" | "PRESCRIPTION" | "REFERRAL"
    )
}

fn decode_png_data_url(raw: &str, label: &str) -> AppResult<Option<(String, pdf::PdfImage)>> {
    let data = raw.trim();
    if data.is_empty() {
        return Ok(None);
    }
    if data.len() > ANAMNESIS_SIGNATURE_MAX_CHARS || !data.starts_with("data:image/png;base64,") {
        return Err(AppError::validation(format!(
            "{label} deve ser uma imagem PNG em data URL"
        )));
    }
    let image = pdf::decode_png_data_url(data)?;
    Ok(Some((data.to_string(), image)))
}

fn normalize_signer_type(raw: &str) -> AppResult<String> {
    let v = raw.trim().to_uppercase();
    if v.is_empty() {
        return Ok("PATIENT".to_string());
    }
    if SIGNER_TYPES.contains(&v.as_str()) {
        Ok(v)
    } else {
        Err(AppError::validation(
            "Tipo de signatário inválido (PATIENT, RESPONSIBLE, PATIENT_RESPONSIBLE ou A_ROGO)",
        ))
    }
}

fn capacity_code_for_patient(patient: &PatientRecord) -> &'static str {
    let cap = cfo::civil_capacity(parse_birth_date(&patient.data_nascimento), today_display());
    cfo::capacity_code(cap)
}

fn block_label(key: &str) -> &'static str {
    match key {
        "identificacao" => "Identificação",
        "queixa_principal" => "Queixa principal",
        "historia_doenca_atual" => "História da doença atual",
        "historia_odontologica" => "História odontológica",
        "historia_medica" => "História médica",
        "historia_cirurgica" => "História cirúrgica",
        "historia_familiar" => "História familiar",
        "habitos" => "Hábitos",
        "condicoes_sistemicas" => "Condições sistêmicas",
        "medicamentos" => "Medicamentos em uso",
        "alergias" => "Alergias",
        "doencas_infectocontagiosas" => "Doenças infectocontagiosas",
        "gestacao" => "Gestação",
        "avaliacao_risco" => "Avaliação de risco",
        "exames_previos" => "Exames prévios",
        "observacoes" => "Observações",
        "declaracao" => "Declaração",
        _ => "Bloco",
    }
}

fn blocks_to_text(blocks: &Value) -> String {
    let Some(obj) = blocks.as_object() else {
        return String::new();
    };
    let mut out = Vec::new();
    for key in ANAMNESIS_CFO_BLOCKS {
        let Some(block) = obj.get(key) else { continue };
        let text = match block {
            Value::Object(items) => items
                .iter()
                .filter_map(|(k, v)| {
                    let val = v.as_str().map(str::trim).unwrap_or("");
                    if val.is_empty() {
                        None
                    } else if k == "texto" {
                        Some(val.to_string())
                    } else {
                        Some(format!("{k}: {val}"))
                    }
                })
                .collect::<Vec<_>>()
                .join("; "),
            Value::String(s) => s.trim().to_string(),
            _ => String::new(),
        };
        if !text.is_empty() {
            out.push(format!("• {}: {}", block_label(key), text));
        }
    }
    out.join("\n")
}

fn legacy_answers_to_text(answers: &Value) -> String {
    let Some(obj) = answers.as_object() else {
        return String::new();
    };
    let mut out = Vec::new();
    for (k, v) in obj {
        let text = match v {
            Value::Bool(b) => {
                if *b {
                    "Sim".to_string()
                } else {
                    "Não".to_string()
                }
            }
            Value::String(s) => s.trim().to_string(),
            _ => String::new(),
        };
        if !text.is_empty() && !(v.is_boolean() && text == "Não") {
            out.push(format!("• {k}: {text}"));
        }
    }
    out.join("\n")
}

fn anamnesis_record_text(r: &AnamnesisRecord) -> String {
    let blocks = parse_object(&r.blocks_json);
    let blocks_text = blocks_to_text(&blocks);
    let answers = parse_object(&r.answers_json);
    let legacy = legacy_answers_to_text(&answers);
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "Registro de {} — modo {} — assinatura {} — hash SHA-256 {}",
        format_datetime_br(r.created_at),
        if r.mode == "SUMMARY" { "resumo" } else { "completa" },
        r.signed_mode,
        r.content_sha256
    ));
    if let Some(d) = r.dentist_name.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Profissional: {d}"));
    }
    if !r.chief_complaint.trim().is_empty() {
        lines.push(format!("Queixa principal: {}", r.chief_complaint.trim()));
    }
    if !blocks_text.is_empty() {
        lines.push(blocks_text);
    } else if !legacy.is_empty() {
        lines.push(legacy);
    }
    if let Some(pa) = r.blood_pressure.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Pressão arterial: {}", pa.trim()));
    }
    if let Some(fc) = r.heart_rate_bpm {
        lines.push(format!("Frequência cardíaca: {} bpm", fc));
    }
    if let Some(obs) = r.observations.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Observações: {}", obs.trim()));
    }
    let decl = parse_object(&r.declaration_json);
    if !payload_str(&decl, "text").is_empty() {
        lines.push(format!("Declaração: {}", payload_str(&decl, "text")));
    }
    if let Some(at) = r.signed_at {
        lines.push(format!(
            "Assinado em {} ({})",
            format_datetime_br(at),
            if r.signed_mode == "PAPER" { "em papel" } else { "eletronicamente" }
        ));
    }
    lines.join("\n")
}

fn evolution_text(r: &EvolutionRecord) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "{} — {} — {}",
        format_datetime_br(r.created_at),
        r.dentist_name.clone().unwrap_or_else(|| "Profissional não informado".into()),
        if r.parent_evolution_id.is_some() { "ADENDO/RETIFICAÇÃO" } else { "Evolução" }
    ));
    if let Some(scope) = r.tooth_scope.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Localização/dentes: {scope}"));
    }
    if let Some(region) = r.tooth_region.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Região/dentes: {region}"));
    }
    lines.push(r.description.clone());
    if let Some(p) = r.procedures_performed.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Procedimentos realizados: {p}"));
    }
    if let Some(m) = r.materials_used.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Materiais utilizados: {m}"));
    } else {
        let structured = r
            .materials_json
            .as_deref()
            .and_then(|json| serde_json::from_str::<Vec<EvolutionMaterialDto>>(json).ok())
            .unwrap_or_default();
        if !structured.is_empty() {
            let summary = structured
                .iter()
                .map(|m| {
                    let mut line = format!(
                        "{} — {} {}",
                        m.name,
                        m.quantity,
                        if m.unit.trim().is_empty() { "un" } else { m.unit.trim() }
                    );
                    if !m.notes.trim().is_empty() {
                        line.push_str(&format!(" ({})", m.notes.trim()));
                    }
                    line
                })
                .collect::<Vec<_>>()
                .join("; ");
            lines.push(format!("Materiais utilizados: {summary}"));
        }
    }
    if let Some(i) = r.intercurrences.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Intercorrências: {i}"));
    }
    if let Some(g) = r.guidance.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Orientações: {g}"));
    }
    if let Some(e) = r.exams_requested.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Exames solicitados: {e}"));
    }
    if r.justified_absence {
        lines.push("Falta justificada registrada".to_string());
    }
    if r.unjustified_absence {
        lines.push("Falta injustificada registrada".to_string());
    }
    if r.patient_signature_mode != "NONE" {
        lines.push(format!(
            "Assinatura do paciente: {} ({})",
            r.patient_signature_mode,
            r.patient_signer_type
        ));
    }
    if let Some(a) = r.assistant_visto.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Visto do assistente: {a}"));
    }
    if let Some(reason) = r.retification_reason.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("Motivo do adendo/retificação: {reason}"));
    }
    lines.join("\n")
}

impl AppCore {
    // -----------------------------------------------------------------------
    // Configuração CFO da clínica
    // -----------------------------------------------------------------------

    pub fn clinic_cfo_get(&self) -> AppResult<ClinicCfoDto> {
        let _actor = self.require_any_permission(&[
            Permission::SettingsClinicManage,
            Permission::DocumentsIssue,
            Permission::PatientsViewClinical,
            Permission::OdontogramView,
        ])?;
        Ok(clinic_cfo_to_dto(self.storage.load_clinic_cfo()?))
    }

    pub fn clinic_cfo_save(&self, input: ClinicCfoDto) -> AppResult<ClinicCfoDto> {
        let actor = self.require_permission(Permission::SettingsClinicManage)?;
        let entity_type = input.entity_type.trim().to_uppercase();
        if entity_type != "PF" && entity_type != "PJ" {
            return Err(AppError::validation("Tipo de pessoa inválido (use PF ou PJ)"));
        }
        if !input.extra.is_object() && !input.extra.is_null() {
            return Err(AppError::validation("Dados extras da clínica devem ser um objeto JSON"));
        }
        let extra = if input.extra.is_null() { json!({}) } else { input.extra.clone() };
        let record = ClinicCfoRecord {
            entity_type,
            professional_name: validate_text(&input.professional_name, "Nome do profissional", MAX_SHORT)?,
            professional_cro_numero: validate_text(&input.professional_cro_numero, "Número do CRO", 30)?,
            professional_cro_uf: validate_text(&input.professional_cro_uf.trim().to_uppercase(),
                "UF do CRO",
                2,
            )?,
            epao_cro_registration: validate_text(&input.epao_cro_registration, "Registro EPAO", 60)?,
            cnes: validate_text(&input.cnes, "CNES", 30)?,
            rt_name: validate_text(&input.rt_name, "Nome do Responsável Técnico", MAX_SHORT)?,
            rt_cro_numero: validate_text(&input.rt_cro_numero, "CRO do Responsável Técnico", 30)?,
            rt_cro_uf: validate_text(&input.rt_cro_uf.trim().to_uppercase(), "UF do RT", 2)?,
            cfo_json: serde_json::to_string(&extra)
                .map_err(|_| AppError::internal("Falha ao serializar dados extras da clínica"))?,
        };
        self.storage.save_clinic_cfo(&record)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "clinic_cfo",
            None,
            "Configuração CFO da clínica atualizada",
        );
        self.storage.append_audit(&audit)?;
        Ok(clinic_cfo_to_dto(self.storage.load_clinic_cfo()?))
    }

    // -----------------------------------------------------------------------
    // Dados complementares do paciente
    // -----------------------------------------------------------------------

    pub fn patient_cfo_get(&self, patient_id: &str) -> AppResult<PatientCfoExtraDto> {
        let actor = self.require_permission(Permission::PatientsViewClinical)?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let rec = self
            .storage
            .load_patient_cfo_extra(pid)?
            .unwrap_or(PatientCfoExtraRecord {
                nome_social: None,
                cfo_json: "{}".to_string(),
            });
        self.log_patient_access(&actor, pid, AuditAction::View, "Dados complementares do paciente visualizados")?;
        Ok(patient_extra_to_dto(rec))
    }

    pub fn patient_cfo_save(&self, patient_id: &str, input: PatientCfoExtraDto) -> AppResult<PatientCfoExtraDto> {
        let actor = self.require_clinical_editor()?;
        let now = self.now();
        let pid = parse_uuid(patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode ter os dados complementares alterados",
            ));
        }
        if !input.extra.is_object() && !input.extra.is_null() {
            return Err(AppError::validation("Dados extras do paciente devem ser um objeto JSON"));
        }
        let dto = PatientCfoExtraDto {
            nome_social: validate_text(&input.nome_social, "Nome social", MAX_SHORT)?.unwrap_or_default(),
            contato_emergencia_nome: validate_text(&input.contato_emergencia_nome, "Contato de emergência", MAX_SHORT)?
                .unwrap_or_default(),
            contato_emergencia_parentesco: opt_text(
                &input.contato_emergencia_parentesco,
                "Parentesco do contato",
                80,
            )?
            .unwrap_or_default(),
            contato_emergencia_telefone: opt_text(
                &input.contato_emergencia_telefone,
                "Telefone do contato",
                40,
            )?
            .unwrap_or_default(),
            responsavel_parentesco: validate_text(&input.responsavel_parentesco, "Parentesco do responsável", 80)?
                .unwrap_or_default(),
            origem_indicacao: validate_text(&input.origem_indicacao, "Origem/indicação", 200)?.unwrap_or_default(),
            observacoes_clinicas: validate_text(&input.observacoes_clinicas, "Observações clínicas", MAX_TEXT)?
                .unwrap_or_default(),
            extra: if input.extra.is_null() { json!({}) } else { input.extra.clone() },
        };
        let cfo_json = serde_json::to_string(&dto)
            .map_err(|_| AppError::internal("Falha ao serializar os dados complementares do paciente"))?;
        let record = PatientCfoExtraRecord {
            nome_social: if dto.nome_social.trim().is_empty() {
                None
            } else {
                Some(dto.nome_social.clone())
            },
            cfo_json,
        };
        self.storage.save_patient_cfo_extra(pid, &record, now)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "patient_cfo",
            Some(pid.to_string()),
            "Dados complementares do paciente atualizados",
        );
        self.storage.append_audit(&audit)?;
        Ok(dto)
    }

    // -----------------------------------------------------------------------
    // Exame clínico (exame físico) e diagnósticos
    // -----------------------------------------------------------------------

    pub fn list_physical_exams(&self, patient_id: &str) -> AppResult<Vec<PhysicalExamDto>> {
        let actor = self.require_permission(Permission::PatientsViewClinical)?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let rows = self.storage.list_physical_exams_by_patient(pid)?;
        self.log_patient_access(&actor, pid, AuditAction::View, "Exames clínicos visualizados")?;
        Ok(rows.into_iter().map(exam_to_dto).collect())
    }

    fn resolve_dentist_for_actor(
        &self,
        actor: &UserRecord,
        raw: &Option<String>,
    ) -> AppResult<Option<Uuid>> {
        if let Some(id) = opt_uuid(raw, "Dentista")? {
            let d = self
                .storage
                .find_dentist_by_id(id)?
                .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
            if !d.active {
                return Err(AppError::validation("Dentista inativo"));
            }
            return Ok(Some(id));
        }
        Ok(actor.dentist_id)
    }

    pub fn save_physical_exam(&self, input: PhysicalExamInput) -> AppResult<PhysicalExamDto> {
        let actor = self.require_clinical_editor()?;
        let now = self.now();
        let pid = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros de exame clínico",
            ));
        }
        let dentist_id = self.resolve_dentist_for_actor(&actor, &input.dentist_id)?;
        let exam_date = parse_iso_utc(input.exam_date.trim())
            .map_err(|_| AppError::validation("Data do exame clínico inválida"))?;
        if let Some(hr) = input.heart_rate_bpm {
            if !(20..=260).contains(&hr) {
                return Err(AppError::validation("Frequência cardíaca deve estar entre 20 e 260 bpm"));
            }
        }
        if !input.extra.is_object() && !input.extra.is_null() {
            return Err(AppError::validation("Dados extras do exame devem ser um objeto JSON"));
        }
        let extra = if input.extra.is_null() { json!({}) } else { input.extra.clone() };
        let existing = match opt_uuid(&input.id, "Exame clínico")? {
            Some(id) => {
                let rec = self
                    .storage
                    .find_physical_exam_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Exame clínico não encontrado"))?;
                if rec.patient_id != pid {
                    return Err(AppError::validation("Exame clínico não pertence a este paciente"));
                }
                Some(rec)
            }
            None => None,
        };
        let record = PhysicalExamRecord {
            id: existing.as_ref().map(|r| r.id).unwrap_or_else(Uuid::new_v4),
            patient_id: pid,
            dentist_id,
            dentist_name: None,
            exam_date,
            biotype: validate_text(&input.biotype, "Biotipo", 80)?,
            heart_rate_bpm: input.heart_rate_bpm,
            blood_pressure: crate::clinico_util::validate_blood_pressure(&input.blood_pressure)?,
            ambulation: validate_text(&input.ambulation, "Deambulação", 80)?,
            emotional_state: validate_text(&input.emotional_state, "Estado emocional", 120)?,
            facial_symmetry: validate_text(&input.facial_symmetry, "Simetria facial", 120)?,
            lymph_nodes: validate_text(&input.lymph_nodes, "Linfonodos", 200)?,
            extraoral: validate_text(&input.extraoral, "Exame extraoral", MAX_TEXT)?,
            intraoral: validate_text(&input.intraoral, "Exame intraoral", MAX_TEXT)?,
            occlusion_angle: validate_text(&input.occlusion_angle, "Classificação de Angle", 80)?,
            anterior_guidance: validate_text(&input.anterior_guidance, "Guia anterior", 160)?,
            laterality: validate_text(&input.laterality, "Lateralidade", 80)?,
            occlusal_interferences: validate_text(&input.occlusal_interferences,
                "Interferências oclusais",
                MAX_TEXT,
            )?,
            dtm: validate_text(&input.dtm, "DTM", MAX_TEXT)?,
            diagnosis: validate_text(&input.diagnosis, "Hipótese diagnóstica", MAX_TEXT)?.unwrap_or_default(),
            notes: validate_text(&input.notes, "Observações", MAX_TEXT)?,
            cfo_json: serde_json::to_string(&extra)
                .map_err(|_| AppError::internal("Falha ao serializar dados extras do exame"))?,
            created_by: existing.as_ref().and_then(|r| r.created_by).or(Some(actor.id)),
            created_at: existing.as_ref().map(|r| r.created_at).unwrap_or(now),
            updated_at: now,
        };
        let action = if existing.is_some() {
            self.storage.update_physical_exam(&record)?;
            AuditAction::Update
        } else {
            self.storage.insert_physical_exam(&record)?;
            AuditAction::Create
        };
        let audit = self.make_audit(
            Some(&actor),
            action,
            "physical_exam",
            Some(record.id.to_string()),
            "Exame clínico registrado",
        );
        self.storage.append_audit(&audit)?;
        let saved = self
            .storage
            .find_physical_exam_by_id(record.id)?
            .ok_or_else(|| AppError::internal("Falha ao recarregar o exame clínico"))?;
        Ok(exam_to_dto(saved))
    }

    pub fn list_clinical_diagnoses(&self, patient_id: &str) -> AppResult<Vec<ClinicalDiagnosisDto>> {
        let actor = self.require_permission(Permission::PatientsViewClinical)?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let rows = self.storage.list_clinical_diagnoses_by_patient(pid)?;
        self.log_patient_access(&actor, pid, AuditAction::View, "Diagnósticos clínicos visualizados")?;
        Ok(rows.into_iter().map(diagnosis_to_dto).collect())
    }

    pub fn add_clinical_diagnosis(&self, input: ClinicalDiagnosisInput) -> AppResult<ClinicalDiagnosisDto> {
        let actor = self.require_clinical_editor()?;
        let now = self.now();
        let pid = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros de diagnóstico",
            ));
        }
        let description = required_text(&input.description, "Descrição do diagnóstico", MAX_TEXT)?;
        let cid = validate_text(&input.cid, "CID", 30)?;
        let exam_id = opt_uuid(&input.physical_exam_id, "Exame clínico")?;
        if let Some(eid) = exam_id {
            let exam = self
                .storage
                .find_physical_exam_by_id(eid)?
                .ok_or_else(|| AppError::not_found("Exame clínico não encontrado"))?;
            if exam.patient_id != pid {
                return Err(AppError::validation("Exame clínico não pertence a este paciente"));
            }
        }
        let dentist_id = self.resolve_dentist_for_actor(&actor, &input.dentist_id)?;
        let record = ClinicalDiagnosisRecord {
            id: Uuid::new_v4(),
            patient_id: pid,
            physical_exam_id: exam_id,
            dentist_id,
            description,
            cid,
            suspected_lesion: input.suspected_lesion,
            referral_required: input.referral_required,
            created_by: Some(actor.id),
            created_by_name: Some(actor.display_name.clone()),
            created_at: now,
        };
        self.storage.insert_clinical_diagnosis(&record)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "clinical_diagnosis",
            Some(record.id.to_string()),
            "Diagnóstico clínico registrado",
        );
        audit.after_json = Some(
            json!({
                "suspected_lesion": record.suspected_lesion,
                "referral_required": record.referral_required,
                "physical_exam_id": exam_id.map(|u| u.to_string()),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(diagnosis_to_dto(record))
    }

    // -----------------------------------------------------------------------
    // Anexos CFO 2–10
    // -----------------------------------------------------------------------

    pub fn cfo_annex_templates(&self) -> AppResult<Vec<CfoAnnexTemplateDto>> {
        let _actor = self.require_any_permission(&[
            Permission::DocumentsView,
            Permission::DocumentsIssue,
            Permission::DocumentTemplatesManage,
        ])?;
        Ok(cfo_pdf::annex_templates())
    }

    pub fn list_cfo_annexes(&self, patient_id: &str) -> AppResult<Vec<CfoAnnexDto>> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        if !actor.role.can(Permission::PatientsViewClinical) {
            return Err(AppError::forbidden(
                "Anexos CFO são documentos clínicos e exigem acesso clínico ao prontuário",
            ));
        }
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let rows = self.storage.list_cfo_annexes_by_patient(pid)?;
        self.log_patient_access(&actor, pid, AuditAction::View, "Anexos CFO visualizados")?;
        Ok(rows.into_iter().map(annex_to_dto).collect())
    }

    pub fn get_cfo_annex(&self, id: &str) -> AppResult<CfoAnnexDto> {
        let actor = self.require_permission(Permission::DocumentsView)?;
        if !actor.role.can(Permission::PatientsViewClinical) {
            return Err(AppError::forbidden(
                "Anexos CFO são documentos clínicos e exigem acesso clínico ao prontuário",
            ));
        }
        let aid = parse_uuid(id, "Anexo CFO")?;
        let rec = self
            .storage
            .find_cfo_annex_by_id(aid)?
            .ok_or_else(|| AppError::not_found("Anexo CFO não encontrado"))?;
        self.log_patient_access(&actor, rec.patient_id, AuditAction::View, "Anexo CFO visualizado")?;
        Ok(annex_to_dto(rec))
    }

    pub fn save_cfo_annex(&self, input: CfoAnnexInput) -> AppResult<CfoAnnexDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        let now = self.now();
        let pid = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos anexos CFO",
            ));
        }
        let annex_type = normalize_annex_type(&input.annex_type)?;
        let payload = validate_annex_payload(&annex_type, &input.payload)?;
        let dentist_id = self.resolve_dentist_for_actor(&actor, &input.dentist_id)?;
        let default_title = cfo_annex_type_label(&annex_type).to_string();
        let title = match validate_text(&input.title, "Título do anexo", MAX_SHORT)? {
            Some(t) => t,
            None => default_title,
        };
        let payload_json = serde_json::to_string(&payload)
            .map_err(|_| AppError::internal("Falha ao serializar os dados do anexo"))?;

        match opt_uuid(&input.id, "Anexo CFO")? {
            Some(id) => {
                let existing = self
                    .storage
                    .find_cfo_annex_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Anexo CFO não encontrado"))?;
                if existing.patient_id != pid {
                    return Err(AppError::validation("Anexo CFO não pertence a este paciente"));
                }
                if existing.status != "DRAFT" {
                    return Err(AppError::conflict(
                        "Anexo já emitido ou encerrado não pode ser editado; emita um novo documento ou registre a revogação",
                    ));
                }
                let record = CfoAnnexRecord {
                    id: existing.id,
                    patient_id: pid,
                    patient_name: patient.display_name().to_string(),
                    dentist_id: dentist_id.or(existing.dentist_id),
                    dentist_name: existing.dentist_name,
                    annex_type,
                    title,
                    status: "DRAFT".to_string(),
                    payload_json,
                    issued_document_id: existing.issued_document_id,
                    created_by: existing.created_by,
                    created_by_name: existing.created_by_name,
                    created_at: existing.created_at,
                    updated_at: now,
                };
                self.storage.update_cfo_annex(&record)?;
                let audit = self.make_audit(
                    Some(&actor),
                    AuditAction::Update,
                    "cfo_annex",
                    Some(record.id.to_string()),
                    format!("Anexo CFO atualizado ({})", record.annex_type),
                );
                self.storage.append_audit(&audit)?;
                Ok(annex_to_dto(record))
            }
            None => {
                let record = CfoAnnexRecord {
                    id: Uuid::new_v4(),
                    patient_id: pid,
                    patient_name: patient.display_name().to_string(),
                    dentist_id,
                    dentist_name: None,
                    annex_type: annex_type.clone(),
                    title,
                    status: "DRAFT".to_string(),
                    payload_json,
                    issued_document_id: None,
                    created_by: Some(actor.id),
                    created_by_name: Some(actor.display_name.clone()),
                    created_at: now,
                    updated_at: now,
                };
                self.storage.insert_cfo_annex(&record)?;
                let audit = self.make_audit(
                    Some(&actor),
                    AuditAction::Create,
                    "cfo_annex",
                    Some(record.id.to_string()),
                    format!("Anexo CFO criado ({annex_type})"),
                );
                self.storage.append_audit(&audit)?;
                let saved = self
                    .storage
                    .find_cfo_annex_by_id(record.id)?
                    .ok_or_else(|| AppError::internal("Falha ao recarregar o anexo CFO"))?;
                Ok(annex_to_dto(saved))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn annex_pdf_meta<'a>(
        &self,
        clinic: &'a ClinicRecord,
        clinic_cfo: &'a ClinicCfoDto,
        patient: &'a PatientRecord,
        extra: &'a PatientCfoExtraDto,
        dentist: Option<&'a DentistRecord>,
        now: DateTime<Utc>,
        art: crate::document_art::ResolvedArt,
        document_id: Option<String>,
    ) -> PdfDocMeta<'a> {
        PdfDocMeta {
            clinic,
            clinic_cfo,
            patient,
            patient_extra: extra,
            dentist,
            now,
            art,
            document_id,
        }
    }

    pub fn issue_cfo_annex(&self, input: CfoAnnexIssueInput) -> AppResult<CfoAnnexDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        let now = self.now();
        let annex_id = parse_uuid(&input.id, "Anexo CFO")?;
        let annex = self
            .storage
            .find_cfo_annex_by_id(annex_id)?
            .ok_or_else(|| AppError::not_found("Anexo CFO não encontrado"))?;
        if annex.status != "DRAFT" {
            return Err(AppError::conflict(
                "Anexo CFO já emitido; para correções registre a revogação e emita um novo documento",
            ));
        }
        let patient = self
            .storage
            .find_patient_by_id(annex.patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode ter novos documentos emitidos",
            ));
        }
        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let clinic_cfo = clinic_cfo_to_dto(self.storage.load_clinic_cfo()?);
        let extra = patient_extra_to_dto(self.storage.load_patient_cfo_extra(annex.patient_id)?.unwrap_or(
            PatientCfoExtraRecord {
                nome_social: None,
                cfo_json: "{}".to_string(),
            },
        ));
        let dentist_id = annex.dentist_id.or(actor.dentist_id);
        let dentist = match dentist_id {
            Some(id) => self.storage.find_dentist_by_id(id)?,
            None => None,
        };
        let payload = parse_object(&annex.payload_json);

        let allergies: Vec<_> = self
            .storage
            .list_patient_alerts(patient.id)?
            .into_iter()
            .filter(|a| a.ativo && a.tipo.eq_ignore_ascii_case("ALERGIA"))
            .collect();
        if annex.annex_type == "PRESCRIPTION"
            && payload_str(&payload, "prescription_type").eq_ignore_ascii_case("CONTROLE_ESPECIAL")
            && format_patient_address(&patient).trim().is_empty()
        {
            return Err(AppError::validation(
                "Receituário de controle especial exige endereço completo do paciente no cadastro (logradouro, número, cidade e UF).",
            ));
        }
        if annex.annex_type == "PRESCRIPTION" && !allergies.is_empty() && !input.allergy_acknowledged {
            let list = allergies
                .iter()
                .map(|a| a.descricao.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(AppError::conflict(format!(
                "Paciente possui alergia ativa registrada ({list}). Confirme a ciência do alerta de alergia para emitir a prescrição."
            )));
        }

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
        let requires_patient = needs_patient_signature(&annex.annex_type);
        let requires_professional = needs_professional_signature(&annex.annex_type);
        if signed_mode == "NONE" {
            return Err(AppError::validation(
                "A emissão final exige assinatura em papel ou na tela. Salve o anexo como rascunho se ainda não for emitir.",
            ));
        }
        let prof_sig = if signed_mode == "SCREEN" {
            decode_png_data_url(&input.signature_data, "Assinatura do profissional")?
        } else {
            None
        };
        if signed_mode == "SCREEN" && requires_professional && prof_sig.is_none() {
            return Err(AppError::validation(
                "Desenhe a assinatura do profissional ou selecione a assinatura em papel",
            ));
        }
        let patient_sig = if signed_mode == "SCREEN" {
            decode_png_data_url(&input.patient_signature_data, "Assinatura do paciente/responsável")?
        } else {
            None
        };
        if signed_mode == "SCREEN" && requires_patient && patient_sig.is_none() {
            return Err(AppError::validation(
                "Desenhe a assinatura do paciente ou do Responsável Legal na tela",
            ));
        }

        let signer_type = normalize_signer_type(&input.signer_type)?;
        let capacity = capacity_code_for_patient(&patient);
        if signed_mode != "NONE" && requires_patient {
            match capacity {
                "UNDER_16" => {
                    if signer_type != "RESPONSIBLE" {
                        return Err(AppError::validation(
                            "Paciente menor de 16 anos: a assinatura deve ser exclusivamente do Responsável Legal",
                        ));
                    }
                }
                "BETWEEN_16_18" => {
                    if signer_type != "PATIENT_RESPONSIBLE" {
                        return Err(AppError::validation(
                            "Paciente entre 16 e 18 anos incompletos: assinatura do paciente corroborada pelo Responsável Legal (PATIENT_RESPONSIBLE)",
                        ));
                    }
                }
                _ => {
                    if signer_type != "PATIENT" && signer_type != "A_ROGO" {
                        return Err(AppError::validation(
                            "Paciente maior de 18 anos: assinatura do paciente ou a rogo",
                        ));
                    }
                    if signer_type == "A_ROGO" {
                        if input.signer_name.trim().is_empty() {
                            return Err(AppError::validation("Informe o nome do signatário a rogo"));
                        }
                        if input.witness_name.trim().is_empty() || input.witness_document.trim().is_empty() {
                            return Err(AppError::validation(
                                "Assinatura a rogo exige testemunha com nome e documento",
                            ));
                        }
                        if !input.fingerprint_collected {
                            return Err(AppError::validation(
                                "Assinatura a rogo exige impressão digital do paciente (além da testemunha)",
                            ));
                        }
                    }
                }
            }
        }
        if signed_mode != "NONE" && annex.annex_type == "IMAGE_AUTHORIZATION" {
            let subject = payload_str(&payload, "subject_type");
            if subject == "MINOR" && capacity != "UNDER_16" && capacity != "BETWEEN_16_18" {
                // Paciente já maior de idade não deve assinar como menor; permite apenas responsável se cadastro indicar menor.
            }
            if subject == "MINOR" && signer_type == "PATIENT" {
                return Err(AppError::validation(
                    "Autorização de imagem do paciente menor: assinatura do Responsável Legal",
                ));
            }
        }

        let signer_name = if input.signer_name.trim().is_empty() {
            match signer_type.as_str() {
                "RESPONSIBLE" | "PATIENT_RESPONSIBLE" => {
                    patient.responsavel_nome.clone().unwrap_or_default()
                }
                _ => patient.display_name().to_string(),
            }
        } else {
            input.signer_name.trim().to_string()
        };
        let signer_document = if input.signer_document.trim().is_empty() {
            match signer_type.as_str() {
                "PATIENT" => patient.cpf.clone().unwrap_or_default(),
                _ => patient.responsavel_cpf.clone().unwrap_or_default(),
            }
        } else {
            input.signer_document.trim().to_string()
        };

        let prof_cro_value = dentist
            .as_ref()
            .map(crate::documents::cro_label)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                let n = clinic_cfo.professional_cro_numero.trim();
                let uf = clinic_cfo.professional_cro_uf.trim();
                if n.is_empty() {
                    String::new()
                } else if uf.is_empty() {
                    format!("CRO {n}")
                } else {
                    format!("CRO-{uf} {n}")
                }
            });
        if requires_professional && prof_cro_value.trim().is_empty() {
            return Err(AppError::validation(
                "Cadastre o CRO do cirurgião-dentista responsável antes de emitir este anexo.",
            ));
        }
        let patient_image = patient_sig.as_ref().map(|(_, img)| img.clone());
        let sign = AnnexSign {
            signed_mode: signed_mode.clone(),
            professional_name: dentist
                .as_ref()
                .map(|d| d.nome.clone())
                .or_else(|| {
                    if clinic_cfo.professional_name.trim().is_empty() {
                        None
                    } else {
                        Some(clinic_cfo.professional_name.clone())
                    }
                })
                .unwrap_or_default(),
            professional_cro: prof_cro_value,
            professional_image: prof_sig.as_ref().map(|(_, img)| img.clone()),
            professional_signed_at: if signed_mode != "NONE" {
                format_datetime_br(now)
            } else {
                String::new()
            },
            patient_image,
            signer_type: signer_type.clone(),
            signer_name: signer_name.clone(),
            signer_document: signer_document.clone(),
            witness_name: input.witness_name.trim().to_string(),
            witness_document: input.witness_document.trim().to_string(),
            fingerprint_collected: input.fingerprint_collected,
            allergy_alerts: allergies
                .iter()
                .map(|a| format!("• {} ({})", a.descricao, a.severidade))
                .collect(),
            allergy_acknowledged: !allergies.is_empty() && input.allergy_acknowledged,
        };
        let prescription_type = payload_str(&payload, "prescription_type");
        let annex_art_type = art_doc_type_for_cfo_annex(&annex.annex_type, prescription_type);
        let art = self.resolve_art_for(
            annex_art_type,
            &annex.title,
            &ArtGenCtx {
                clinic: &clinic,
                clinic_cfo: Some(&clinic_cfo),
                dentist: dentist.as_ref(),
                patient: Some(&patient),
                now,
            },
        )?;
        let issued_id = Uuid::new_v4();
        let meta = self.annex_pdf_meta(
            &clinic,
            &clinic_cfo,
            &patient,
            &extra,
            dentist.as_ref(),
            now,
            art,
            Some(issued_id.to_string()),
        );
        let controlled_prescription = annex.annex_type == "PRESCRIPTION"
            && payload_str(&payload, "prescription_type").eq_ignore_ascii_case("CONTROLE_ESPECIAL");
        // Notificação de Receita B é sempre emitida em 2 vias (farmácia e paciente),
        // geradas pelo próprio modelo; demais anexos seguem a opção de duas vias idênticas.
        let two_copies = if controlled_prescription {
            true
        } else {
            input.two_copies && annex.annex_type != "DELIVERY_RECEIPT"
        };
        let pdf_bytes = cfo_pdf::annex_pdf(&meta, &annex.annex_type, &annex.title, &payload, &sign, two_copies)?;

        let signature_meta = json!({
            "signed_mode": signed_mode,
            "signer_type": signer_type,
            "signer_name": signer_name,
            "signer_document": signer_document,
            "witness_name": sign.witness_name,
            "witness_document": sign.witness_document,
            "fingerprint_collected": input.fingerprint_collected,
            "capacity": capacity,
            "two_copies": two_copies,
            "professional_signed": prof_sig.is_some(),
            "patient_signed": patient_sig.is_some(),
            "allergy_alerts": allergies.iter().map(|a| a.descricao.clone()).collect::<Vec<_>>(),
            "allergy_acknowledged": !allergies.is_empty() && input.allergy_acknowledged,
            "patient_signature_caption": if annex.annex_type == "IMAGE_AUTHORIZATION" && payload_str(&payload, "subject_type") == "MINOR" {
                "Assinatura do Responsável Legal"
            } else {
                ""
            },
        });
        let snapshot = format!(
            "Anexo CFO: {}\nPaciente: {}\nTítulo: {}\nEmitido em: {}\n\n{}\n\nMetadados de assinatura: {}",
            cfo_annex_type_label(&annex.annex_type),
            patient.display_name(),
            annex.title,
            format_datetime_br(now),
            serde_json::to_string_pretty(&payload).unwrap_or_default(),
            signature_meta
        );
        let category = annex_category(&annex.annex_type, &payload);
        let pdf_sha256 = crate::security::crypto::sha256_hex(&pdf_bytes);
        let content_sha256 = crate::security::crypto::sha256_hex(snapshot.as_bytes());
        let page_count = pdf::count_pdf_pages(&pdf_bytes);
        let doc_metadata = json!({
            "schema": "cfo-annex-v1",
            "annex_type": annex.annex_type,
            "annex_id": annex.id.to_string(),
            "patient_id": patient.id.to_string(),
            "dentist_id": dentist_id.map(|u| u.to_string()),
            "category": category,
            "two_copies": two_copies,
            "page_count": page_count,
            "signature_meta": signature_meta,
        });
        let signature_data_url = if patient_sig.is_some() && requires_patient {
            patient_sig.as_ref().map(|(d, _)| d.clone())
        } else {
            prof_sig.as_ref().map(|(d, _)| d.clone())
        };
        let issued = IssuedDocumentRecord {
            id: issued_id,
            patient_id: patient.id,
            patient_name: patient.display_name().to_string(),
            dentist_id,
            dentist_name: dentist.as_ref().map(|d| d.nome.clone()),
            appointment_id: None,
            template_id: None,
            category: category.to_string(),
            title: meta.art.title.clone(),
            rendered_content_snapshot: snapshot,
            metadata_json: serde_json::to_string(&doc_metadata)
                .map_err(|_| AppError::internal("Falha ao serializar metadados do anexo"))?,
            pdf_blob: pdf_bytes,
            pdf_sha256: pdf_sha256.clone(),
            signed_mode: signed_mode.clone(),
            signature_image: signature_data_url,
            content_sha256,
            signed_at: if signed_mode == "NONE" { None } else { Some(now) },
            issued_at: now,
            issued_by: Some(actor.id),
            issued_by_name: Some(actor.display_name.clone()),
            theme_snapshot_json: Some(meta.art.snapshot_json.clone()),
            logo_asset_sha256: meta.art.logo_asset_sha256.clone(),
        };
        self.storage.insert_issued_document(&issued)?;

        let new_status = if annex.annex_type == "IMAGE_AUTHORIZATION" {
            "ACTIVE"
        } else {
            "ISSUED"
        };
        let mut new_payload = payload.clone();
        if let Some(map) = new_payload.as_object_mut() {
            map.insert(
                "_issue".to_string(),
                json!({
                    "issued_at": to_iso_utc(now),
                    "issued_by_name": actor.display_name,
                    "issued_document_id": issued.id.to_string(),
                    "signed_mode": signed_mode,
                    "signer_type": signer_type,
                    "signer_name": signer_name,
                    "signer_document": signer_document,
                    "witness_name": sign.witness_name,
                    "witness_document": sign.witness_document,
                    "fingerprint_collected": input.fingerprint_collected,
                    "capacity": capacity,
                    "two_copies": two_copies,
                }),
            );
        }
        let updated = CfoAnnexRecord {
            status: new_status.to_string(),
            payload_json: serde_json::to_string(&new_payload)
                .map_err(|_| AppError::internal("Falha ao serializar os dados do anexo emitido"))?,
            issued_document_id: Some(issued.id),
            updated_at: now,
            ..annex.clone()
        };
        self.storage.update_cfo_annex(&updated)?;

        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "issued_document",
            Some(issued.id.to_string()),
            format!("Anexo CFO emitido em PDF ({})", cfo_annex_type_label(&updated.annex_type)),
        );
        self.storage.append_audit(&audit)?;
        let access_summary = format!("Anexo CFO emitido: {}", cfo_annex_type_label(&updated.annex_type));
        self.log_patient_access(&actor, patient.id, AuditAction::ExportPdf, access_summary)?;

        let saved = self
            .storage
            .find_cfo_annex_by_id(updated.id)?
            .ok_or_else(|| AppError::internal("Falha ao recarregar o anexo CFO"))?;
        Ok(annex_to_dto(saved))
    }

    pub fn revoke_cfo_annex(&self, input: CfoAnnexRevokeInput) -> AppResult<CfoAnnexDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        let now = self.now();
        let id = parse_uuid(&input.id, "Anexo CFO")?;
        let annex = self
            .storage
            .find_cfo_annex_by_id(id)?
            .ok_or_else(|| AppError::not_found("Anexo CFO não encontrado"))?;
        if annex.status != "ISSUED" && annex.status != "ACTIVE" {
            return Err(AppError::conflict(
                "Somente anexos emitidos/ativos podem ser revogados",
            ));
        }
        let reason = required_text(&input.reason, "Motivo da revogação", 1000)?;
        let mut payload = parse_object(&annex.payload_json);
        if let Some(map) = payload.as_object_mut() {
            map.insert(
                "_revocation".to_string(),
                json!({
                    "reason": reason,
                    "revoked_at": to_iso_utc(now),
                    "revoked_by_name": actor.display_name,
                    "revoked_by": actor.id.to_string(),
                }),
            );
        }
        let updated = CfoAnnexRecord {
            status: "REVOKED".to_string(),
            payload_json: serde_json::to_string(&payload)
                .map_err(|_| AppError::internal("Falha ao serializar a revogação do anexo"))?,
            updated_at: now,
            ..annex.clone()
        };
        self.storage.update_cfo_annex(&updated)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "cfo_annex",
            Some(updated.id.to_string()),
            format!("Anexo CFO revogado (motivo: {reason})"),
        );
        self.storage.append_audit(&audit)?;
        self.log_patient_access(
            &actor,
            updated.patient_id,
            AuditAction::Update,
            format!("Anexo CFO revogado: {}", cfo_annex_type_label(&updated.annex_type)),
        )?;
        let saved = self
            .storage
            .find_cfo_annex_by_id(updated.id)?
            .ok_or_else(|| AppError::internal("Falha ao recarregar o anexo CFO"))?;
        Ok(annex_to_dto(saved))
    }

    // -----------------------------------------------------------------------
    // Auditoria de acesso (LGPD)
    // -----------------------------------------------------------------------

    pub fn list_patient_access(&self, patient_id: &str, limit: Option<u32>) -> AppResult<Vec<PatientAccessDto>> {
        let actor = self.require_any_permission(&[
            Permission::AuditView,
            Permission::AuditViewOwnPatients,
        ])?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        if !actor.role.can(Permission::AuditView) {
            let dentist_id = actor
                .dentist_id
                .ok_or_else(|| AppError::forbidden("Seu usuário não está vinculado a um dentista"))?;
            if !self.storage.patient_linked_to_dentist(pid, dentist_id)? {
                return Err(AppError::forbidden(
                    "Você só pode consultar a trilha de pacientes vinculados ao seu atendimento",
                ));
            }
        }
        let limit = limit.unwrap_or(200).clamp(1, 500);
        let rows = self
            .storage
            .list_audit_by_entity("patient_record_access", &pid.to_string(), limit)?;
        self.storage.append_audit(&self.make_audit(
            Some(&actor),
            AuditAction::View,
            "patient_access_audit",
            Some(pid.to_string()),
            "Trilha de acesso ao prontuário consultada",
        ))?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push(PatientAccessDto {
                id: r.id.to_string(),
                timestamp: to_iso_utc(r.timestamp_utc),
                user_name: None,
                user_role: r.user_role.clone(),
                action: r.action.clone(),
                summary: r.summary.clone(),
            });
        }
        // Preenche o nome do usuário a partir do cadastro local quando disponível.
        for item in &mut out {
            if let Some(uid) = rows
                .iter()
                .find(|r| r.id.to_string() == item.id)
                .and_then(|r| r.user_id)
            {
                if let Ok(Some(u)) = self.storage.find_user_by_id(uid) {
                    item.user_name = Some(u.display_name);
                }
            }
        }
        Ok(out)
    }

    // -----------------------------------------------------------------------
    // Cópia integral do prontuário
    // -----------------------------------------------------------------------

    pub fn export_patient_record(&self, input: PatientRecordExportInput) -> AppResult<PatientRecordExportDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        if !actor.role.can(Permission::PatientsViewClinical) {
            return Err(AppError::forbidden(
                "Seu perfil não tem permissão para exportar a cópia integral do prontuário",
            ));
        }
        let now = self.now();
        let pid = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let clinic_cfo = clinic_cfo_to_dto(self.storage.load_clinic_cfo()?);
        let extra = patient_extra_to_dto(self.storage.load_patient_cfo_extra(pid)?.unwrap_or(
            PatientCfoExtraRecord {
                nome_social: None,
                cfo_json: "{}".to_string(),
            },
        ));
        let dentist = match actor.dentist_id {
            Some(id) => self.storage.find_dentist_by_id(id)?,
            None => None,
        };
        let reason = required_text(&input.reason, "Finalidade da cópia", 500)?;

        // 1. Identificação
        let p = &patient;
        let mut ident = vec![
            format!("Nome: {}", p.display_name()),
            format!("Nome social: {}", if extra.nome_social.trim().is_empty() { "não informado" } else { extra.nome_social.trim() }),
            format!("CPF: {}", p.cpf.clone().unwrap_or_else(|| "não informado".into())),
            format!("RG: {}", p.rg.clone().unwrap_or_else(|| "não informado".into())),
            format!("Nascimento: {}", p.data_nascimento.clone().unwrap_or_else(|| "não informado".into())),
            format!("Sexo: {}", p.sexo.clone().unwrap_or_else(|| "não informado".into())),
            format!("Estado civil: {}", p.estado_civil.clone().unwrap_or_else(|| "não informado".into())),
            format!("Profissão: {}", p.profissao.clone().unwrap_or_else(|| "não informado".into())),
            format!(
                "Telefone/WhatsApp: {} / {}",
                p.telefone.clone().unwrap_or_else(|| "-".into()),
                p.whatsapp.clone().unwrap_or_else(|| "-".into())
            ),
            format!("E-mail: {}", p.email.clone().unwrap_or_else(|| "não informado".into())),
            format!("Endereço: {}", {
                let a = crate::documents::format_patient_address(p);
                if a.is_empty() { "não informado".into() } else { a }
            }),
            format!(
                "Responsável legal: {} — CPF: {} — Telefone: {}",
                p.responsavel_nome.clone().unwrap_or_else(|| "não informado".into()),
                p.responsavel_cpf.clone().unwrap_or_else(|| "não informado".into()),
                p.responsavel_telefone.clone().unwrap_or_else(|| "não informado".into())
            ),
            format!(
                "Contato de emergência: {} ({}) — {}",
                if extra.contato_emergencia_nome.trim().is_empty() { "não informado" } else { extra.contato_emergencia_nome.trim() },
                if extra.contato_emergencia_parentesco.trim().is_empty() { "-" } else { extra.contato_emergencia_parentesco.trim() },
                if extra.contato_emergencia_telefone.trim().is_empty() { "-" } else { extra.contato_emergencia_telefone.trim() }
            ),
            format!("Origem/indicação: {}", if extra.origem_indicacao.trim().is_empty() { "não informada" } else { extra.origem_indicacao.trim() }),
            format!("Observações clínicas: {}", if extra.observacoes_clinicas.trim().is_empty() { "sem observações" } else { extra.observacoes_clinicas.trim() }),
            format!("Paciente ativo: {}", if p.active { "sim" } else { "não (arquivado)" }),
        ];
        ident.push(format!(
            "Capacidade civil considerada: {}",
            match capacity_code_for_patient(p) {
                "UNDER_16" => "menor de 16 anos (assinatura exclusiva do Responsável Legal)",
                "BETWEEN_16_18" => "entre 16 e 18 anos incompletos (paciente + Responsável Legal)",
                "ADULT" => "maior de 18 anos",
                _ => "não determinada (data de nascimento não informada)",
            }
        ));

        // 2. Anamnese
        let anamneses = self.storage.list_anamnesis_by_patient(pid)?;
        let anamnesis_text = if anamneses.is_empty() {
            "Nenhuma anamnese registrada.".to_string()
        } else {
            anamneses.iter().map(anamnesis_record_text).collect::<Vec<_>>().join("\n\n")
        };

        // 3. Odontograma
        let odonto = self.odontogram_state(pid)?;
        let mut odonto_lines: Vec<String> = Vec::new();
        if let Some(f) = &odonto.freeze {
            odonto_lines.push(format!(
                "Odontograma inicial congelado em {} por {} — SHA-256 {} ({} achados iniciais, {} adendos)",
                format_datetime_br(
                    odontoclinic_shared::time::parse_iso_utc(&f.frozen_at).unwrap_or(now)
                ),
                f.frozen_by_name.clone().unwrap_or_else(|| "profissional".into()),
                f.content_sha256,
                f.entries_count,
                f.addendums_count
            ));
        } else {
            odonto_lines.push("Odontograma inicial não congelado.".to_string());
        }
        odonto_lines.push(format!(
            "Odontograma inicial: {} | Planejado: {} | Executado: {}",
            odonto.entries.iter().filter(|e| e.is_current && e.phase == "INITIAL").count(),
            odonto.entries.iter().filter(|e| e.is_current && e.phase == "PLANNED").count(),
            odonto.entries.iter().filter(|e| e.is_current && e.phase == "EXECUTED").count()
        ));
        for e in odonto.entries.iter().filter(|e| e.is_current) {
            let mut line = format!(
                "- [{}] {} — {} / {} ({})",
                odontogram_phase_label(&e.phase),
                e.tooth_code.as_deref().unwrap_or("geral"),
                odontogram_condition_label(&e.condition),
                odontogram_target_label(&e.target_part),
                format_datetime_br(
                    odontoclinic_shared::time::parse_iso_utc(&e.recorded_at).unwrap_or(now)
                )
            );
            if let Some(mat) = e.material.as_deref().filter(|m| !m.trim().is_empty()) {
                line.push_str(&format!(" — material: {mat}"));
            }
            if let Some(state) = e.implant_state.as_deref() {
                line.push_str(&format!(" — implante: {}", odontogram_implant_state_label(state)));
            }
            if e.entry_kind == "ADDENDUM" {
                line.push_str(&format!(" — ADENDO: {}", e.reason.as_deref().unwrap_or("")));
            }
            odonto_lines.push(line);
        }
        odonto_lines.push(String::new());
        odonto_lines.push("Descritivo do odontograma:".to_string());
        odonto_lines.push(odonto.descriptive.clone());
        odonto_lines.push(String::new());
        odonto_lines.push("Desenhos vetoriais (arcadas, 3 vistas por dente e legenda) anexados nas páginas seguintes.".to_string());

        // 4. Exame clínico e diagnósticos
        let exams = self.storage.list_physical_exams_by_patient(pid)?;
        let mut exam_lines: Vec<String> = Vec::new();
        if exams.is_empty() {
            exam_lines.push("Nenhum exame clínico registrado.".to_string());
        }
        for e in &exams {
            exam_lines.push(format!("Exame de {} — biotipo {}", format_datetime_br(e.exam_date), e.biotype.clone().unwrap_or_default()));
            let pairs: [(&str, &Option<String>); 15] = [
                ("Frequência cardíaca", &e.heart_rate_bpm.as_ref().map(|v| format!("{v} bpm"))),
                ("Pressão arterial", &e.blood_pressure),
                ("Deambulação", &e.ambulation),
                ("Estado emocional", &e.emotional_state),
                ("Simetria facial", &e.facial_symmetry),
                ("Linfonodos", &e.lymph_nodes),
                ("Exame extraoral", &e.extraoral),
                ("Exame intraoral", &e.intraoral),
                ("Classificação de Angle", &e.occlusion_angle),
                ("Guia anterior", &e.anterior_guidance),
                ("Lateralidade", &e.laterality),
                ("Interferências oclusais", &e.occlusal_interferences),
                ("DTM", &e.dtm),
                ("Hipótese diagnóstica", &Some(e.diagnosis.clone())),
                ("Observações", &e.notes),
            ];
            for (label, val) in pairs {
                if let Some(v) = val.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    exam_lines.push(format!("  {label}: {v}"));
                }
            }
            exam_lines.push(String::new());
        }
        let diagnoses = self.storage.list_clinical_diagnoses_by_patient(pid)?;
        if diagnoses.is_empty() {
            exam_lines.push("Nenhum diagnóstico clínico registrado.".to_string());
        } else {
            exam_lines.push("Diagnósticos clínicos:".to_string());
            for d in &diagnoses {
                let mut line = format!("- {} — {}", format_datetime_br(d.created_at), d.description);
                if let Some(cid) = d.cid.as_deref().filter(|s| !s.trim().is_empty()) {
                    line.push_str(&format!(" (CID {})", cid.trim()));
                }
                if d.suspected_lesion {
                    line.push_str(" [suspeita de lesão]");
                }
                if d.referral_required {
                    line.push_str(" [encaminhamento necessário]");
                }
                exam_lines.push(line);
            }
        }

        // 5. Evoluções
        let evolutions = self.storage.list_evolutions_by_patient(pid)?;
        let evo_text = if evolutions.is_empty() {
            "Nenhum registro de evolução clínica.".to_string()
        } else {
            // Ordena raízes e seus adendos (mais recentes primeiro).
            let mut roots: Vec<&EvolutionRecord> = evolutions
                .iter()
                .filter(|e| e.parent_evolution_id.is_none())
                .collect();
            roots.sort_by_key(|e| std::cmp::Reverse(e.created_at));
            let mut parts: Vec<String> = Vec::new();
            for root in roots {
                parts.push(evolution_text(root));
                let mut children: Vec<&EvolutionRecord> = evolutions
                    .iter()
                    .filter(|e| e.parent_evolution_id == Some(root.id))
                    .collect();
                children.sort_by_key(|e| e.created_at);
                for child in children {
                    let indented = evolution_text(child)
                        .lines()
                        .map(|l| format!("    {l}"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    parts.push(indented);
                }
            }
            parts.join("\n\n")
        };

        // 6. Documentos emitidos e anexos CFO
        let mut docs_lines: Vec<String> = Vec::new();
        let issued = self.storage.list_issued_documents(Some(pid), None)?;
        if issued.is_empty() {
            docs_lines.push("Nenhum documento emitido.".to_string());
        }
        for d in &issued {
            docs_lines.push(format!(
                "- {} — {} — {} — hash do PDF: {} ({})",
                format_datetime_br(d.issued_at),
                document_category_label(&d.category),
                d.title,
                d.pdf_sha256,
                d.signed_mode
            ));
        }
        let annexes = self.storage.list_cfo_annexes_by_patient(pid)?;
        docs_lines.push(String::new());
        docs_lines.push("Anexos CFO:".to_string());
        if annexes.is_empty() {
            docs_lines.push("Nenhum anexo CFO registrado.".to_string());
        }
        for a in &annexes {
            docs_lines.push(format!(
                "- {} — {} — {} — situação: {}",
                format_datetime_br(a.created_at),
                cfo_annex_type_label(&a.annex_type),
                a.title,
                match a.status.as_str() {
                    "DRAFT" => "rascunho",
                    "ISSUED" => "emitido",
                    "ACTIVE" => "ativo",
                    "REVOKED" => "revogado",
                    "CANCELLED" => "cancelado",
                    other => other,
                }
            ));
        }

        // 7. Trilha de acesso
        let access_rows = self
            .storage
            .list_audit_by_entity("patient_record_access", &pid.to_string(), 300)?;
        let mut access_lines: Vec<String> = Vec::new();
        if access_rows.is_empty() {
            access_lines.push("Nenhum evento de acesso registrado.".to_string());
        }
        for a in access_rows.iter().take(100) {
            access_lines.push(format!(
                "- {} — {} ({}) — {}",
                format_datetime_br(a.timestamp_utc),
                a.action,
                a.user_role.clone().unwrap_or_else(|| "perfil não informado".into()),
                a.summary
            ));
        }

        let sections: Vec<(String, String)> = vec![
            ("1. Identificação do paciente".to_string(), ident.join("\n")),
            ("2. Anamnese".to_string(), anamnesis_text),
            ("3. Odontograma".to_string(), odonto_lines.join("\n")),
            ("4. Exame clínico e diagnósticos".to_string(), exam_lines.join("\n")),
            ("5. Evolução clínica".to_string(), evo_text),
            ("6. Documentos emitidos e anexos CFO".to_string(), docs_lines.join("\n")),
            ("7. Trilha de acessos ao prontuário (LGPD)".to_string(), access_lines.join("\n")),
        ];
        let section_names: Vec<String> = sections.iter().map(|(t, _)| t.clone()).collect();
        let art = self.resolve_art_for(
            "FICHA_CLINICA",
            "Cópia integral do prontuário",
            &ArtGenCtx {
                clinic: &clinic,
                clinic_cfo: Some(&clinic_cfo),
                dentist: dentist.as_ref(),
                patient: Some(&patient),
                now,
            },
        )?;
        let issued_id = Uuid::new_v4();
        let meta = self.annex_pdf_meta(
            &clinic,
            &clinic_cfo,
            &patient,
            &extra,
            dentist.as_ref(),
            now,
            art,
            Some(issued_id.to_string()),
        );
        let odonto_entries = &odonto.entries;
        let pdf_bytes = cfo_pdf::record_copy_pdf(
            &meta,
            &sections,
            Some((odonto_entries, odonto.descriptive.as_str(), "")),
        );
        let rendered_snapshot = format!(
            "Cópia integral do prontuário — {}\nMotivo/finalidade: {}\n\n{}",
            patient.display_name(),
            reason,
            sections
                .iter()
                .map(|(t, b)| format!("== {t} ==\n{b}"))
                .collect::<Vec<_>>()
                .join("\n\n")
        );
        let pdf_sha256 = crate::security::crypto::sha256_hex(&pdf_bytes);
        let content_sha256 = crate::security::crypto::sha256_hex(rendered_snapshot.as_bytes());
        let page_count = pdf::count_pdf_pages(&pdf_bytes);
        let metadata = json!({
            "schema": "patient-record-export-v1",
            "patient_id": pid.to_string(),
            "reason": reason,
            "sections": section_names,
            "page_count": page_count,
            "legal_basis": "Lei 13.709/2018 (LGPD) e Manual do Prontuário do Paciente (CFO, 2026)",
        });
        let issued_rec = IssuedDocumentRecord {
            id: issued_id,
            patient_id: pid,
            patient_name: patient.display_name().to_string(),
            dentist_id: dentist.as_ref().map(|d| d.id),
            dentist_name: dentist.as_ref().map(|d| d.nome.clone()),
            appointment_id: None,
            template_id: None,
            category: "PATIENT_RECORD_COPY".to_string(),
            title: "Cópia integral do prontuário".to_string(),
            rendered_content_snapshot: rendered_snapshot,
            metadata_json: serde_json::to_string(&metadata)
                .map_err(|_| AppError::internal("Falha ao serializar metadados da cópia integral"))?,
            pdf_blob: pdf_bytes,
            pdf_sha256: pdf_sha256.clone(),
            signed_mode: "NONE".to_string(),
            signature_image: None,
            content_sha256,
            signed_at: None,
            issued_at: now,
            issued_by: Some(actor.id),
            issued_by_name: Some(actor.display_name.clone()),
            theme_snapshot_json: Some(meta.art.snapshot_json.clone()),
            logo_asset_sha256: meta.art.logo_asset_sha256.clone(),
        };
        self.storage.insert_issued_document(&issued_rec)?;
        let file_name = document_file_name(
            issued_rec.id,
            "PATIENT_RECORD_COPY",
            patient.display_name(),
            now,
        );
        let path = self.storage.save_document_copy(&file_name, &issued_rec.pdf_blob)?;
        let size_bytes = issued_rec.pdf_blob.len() as i64;

        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "issued_document",
            Some(issued_rec.id.to_string()),
            "Cópia integral do prontuário exportada em PDF",
        );
        self.storage.append_audit(&audit)?;
        self.log_patient_access(
            &actor,
            pid,
            AuditAction::ExportPdf,
            format!("Cópia integral do prontuário exportada (finalidade: {reason})"),
        )?;

        Ok(PatientRecordExportDto {
            document_id: Some(issued_rec.id.to_string()),
            file_name,
            path: Some(path),
            size_bytes,
            sha256: pdf_sha256,
            sections: section_names,
            generated_at: to_iso_utc(now),
        })
    }

    // -----------------------------------------------------------------------
    // Odontograma em PDF vetorial
    // -----------------------------------------------------------------------

    pub fn odontogram_pdf(&self, input: OdontogramPdfInput) -> AppResult<IssuedDocumentDto> {
        let actor = self.require_permission(Permission::DocumentsIssue)?;
        if !actor.role.can(Permission::OdontogramView) {
            return Err(AppError::forbidden(
                "Seu perfil não tem permissão para acessar o odontograma",
            ));
        }
        let now = self.now();
        let pid = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let clinic_cfo = clinic_cfo_to_dto(self.storage.load_clinic_cfo()?);
        let extra = patient_extra_to_dto(self.storage.load_patient_cfo_extra(pid)?.unwrap_or(
            PatientCfoExtraRecord {
                nome_social: None,
                cfo_json: "{}".to_string(),
            },
        ));
        let dentist = match actor.dentist_id {
            Some(id) => self.storage.find_dentist_by_id(id)?,
            None => None,
        };
        let phase_raw = input.phase.trim().to_uppercase();
        let phase = if phase_raw.is_empty() {
            String::new()
        } else {
            cfo::normalize_phase(&phase_raw)?
        };
        let state = self.odontogram_state(pid)?;
        let art = self.resolve_art_for(
            "FICHA_CLINICA",
            "Odontograma",
            &ArtGenCtx {
                clinic: &clinic,
                clinic_cfo: Some(&clinic_cfo),
                dentist: dentist.as_ref(),
                patient: Some(&patient),
                now,
            },
        )?;
        let issued_id = Uuid::new_v4();
        let meta = self.annex_pdf_meta(
            &clinic,
            &clinic_cfo,
            &patient,
            &extra,
            dentist.as_ref(),
            now,
            art,
            Some(issued_id.to_string()),
        );
        let pdf_bytes = cfo_pdf::odontogram_pdf(&meta, &state.entries, &state.descriptive, &phase);
        let snapshot = format!(
            "Odontograma — {}\nFase: {}\nDescritivo:\n{}\n\nRegistros atuais: {} | Congelado: {}",
            patient.display_name(),
            if phase.is_empty() {
                "todas as fases".to_string()
            } else {
                odontogram_phase_label(&phase).to_string()
            },
            state.descriptive,
            state.entries.iter().filter(|e| e.is_current).count(),
            state.freeze.as_ref().map(|f| f.content_sha256.clone()).unwrap_or_else(|| "não congelado".into())
        );
        let pdf_sha256 = crate::security::crypto::sha256_hex(&pdf_bytes);
        let content_sha256 = crate::security::crypto::sha256_hex(snapshot.as_bytes());
        let page_count = pdf::count_pdf_pages(&pdf_bytes);
        let metadata = json!({
            "schema": "odontogram-pdf-v1",
            "patient_id": pid.to_string(),
            "phase": if phase.is_empty() { "ALL".to_string() } else { phase.clone() },
            "page_count": page_count,
            "freeze_sha256": state.freeze.as_ref().map(|f| f.content_sha256.clone()),
            "signature_policy": state.signature_policy,
            "descriptive_is_custom": state.descriptive_is_custom,
            "total_entries": state.entries.iter().filter(|e| e.is_current).count(),
        });
        let issued = IssuedDocumentRecord {
            id: issued_id,
            patient_id: pid,
            patient_name: patient.display_name().to_string(),
            dentist_id: dentist.as_ref().map(|d| d.id),
            dentist_name: dentist.as_ref().map(|d| d.nome.clone()),
            appointment_id: None,
            template_id: None,
            category: "ODONTOGRAM_PDF".to_string(),
            title: "Odontograma".to_string(),
            rendered_content_snapshot: snapshot,
            metadata_json: serde_json::to_string(&metadata)
                .map_err(|_| AppError::internal("Falha ao serializar metadados do odontograma"))?,
            pdf_blob: pdf_bytes,
            pdf_sha256,
            signed_mode: "NONE".to_string(),
            signature_image: None,
            content_sha256,
            signed_at: None,
            issued_at: now,
            issued_by: Some(actor.id),
            issued_by_name: Some(actor.display_name.clone()),
            theme_snapshot_json: Some(meta.art.snapshot_json.clone()),
            logo_asset_sha256: meta.art.logo_asset_sha256.clone(),
        };
        let size_bytes = issued.pdf_blob.len() as i64;
        self.storage.insert_issued_document(&issued)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "issued_document",
            Some(issued.id.to_string()),
            "PDF vetorial do odontograma gerado",
        );
        self.storage.append_audit(&audit)?;
        self.log_patient_access(&actor, pid, AuditAction::ExportPdf, "Odontograma exportado em PDF")?;
        Ok(issued_to_dto(&issued, size_bytes))
    }
}

#[allow(dead_code)]
fn _format_money(cents: i64) -> String {
    format_brl(cents)
}

#[allow(dead_code)]
fn _local_date(dt: DateTime<Utc>) -> String {
    to_display_tz(dt).format("%d/%m/%Y").to_string()
}
