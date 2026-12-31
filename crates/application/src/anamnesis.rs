//! Casos de uso da anamnese: modelo legado (Fase 4) + anamnese CFO em 17 blocos,
//! inventário odontológico e declaração (Anexo 1). Registros são imutáveis (append-only),
//! assinatura segue a capacidade civil do paciente e alergias sincronizam alertas clínicos.

use crate::clinico_util::{
    opt_text, opt_uuid, parse_uuid, required_text, validate_blood_pressure, validate_heart_rate,
};
use crate::core::AppCore;
use crate::odontogram::signature_policy_for_patient;
use crate::ports::{AnamnesisRecord, PatientAlertRecord};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::role::Permission;
use odontoclinic_domain::tooth::ToothCode;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::to_iso_utc;
use serde_json::{json, Map, Value};
use uuid::Uuid;

const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const MAX_DECLARATION_TEXT: usize = 2000;

fn question_label(key: &str) -> &'static str {
    match key {
        "alergias" => "Alergias",
        "medicamentos_em_uso" => "Medicamentos em uso",
        "doencas_sistemicas" => "Doenças sistêmicas",
        "cirurgias_previas" => "Cirurgias prévias",
        _ => "Descrição",
    }
}

fn parse_json_or_empty(raw: &str) -> Value {
    serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!({}))
}

fn anamnesis_to_dto(r: AnamnesisRecord) -> AnamnesisDto {
    let answers = serde_json::from_str::<Value>(&r.answers_json).unwrap_or_else(|_| json!({}));
    AnamnesisDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        dentist_id: r.dentist_id.map(|u| u.to_string()),
        dentist_name: r.dentist_name,
        answers,
        blood_pressure: r.blood_pressure,
        heart_rate_bpm: r.heart_rate_bpm,
        chief_complaint: r.chief_complaint,
        observations: r.observations,
        signed_mode: r.signed_mode,
        signed_at: r.signed_at.map(to_iso_utc),
        signature_data: r.signature_data,
        content_sha256: r.content_sha256,
        created_at: to_iso_utc(r.created_at),
        mode: r.mode,
        blocks: parse_json_or_empty(&r.blocks_json),
        inventory: parse_json_or_empty(&r.inventory_json),
        declaration: parse_json_or_empty(&r.declaration_json),
        signature_meta: parse_json_or_empty(&r.signature_meta_json),
        prefilled_by_patient: r.prefilled_by_patient,
    }
}

fn validate_answers(input: Value) -> AppResult<Value> {
    let obj = match input {
        Value::Null => Map::new(),
        Value::Object(map) => map,
        _ => {
            return Err(AppError::validation(
                "Respostas da anamnese devem ser um objeto JSON",
            ))
        }
    };
    for key in obj.keys() {
        let known = ANAMNESIS_BOOL_QUESTIONS.contains(&key.as_str())
            || ANAMNESIS_TEXT_QUESTIONS.contains(&key.as_str());
        if !known {
            return Err(AppError::validation(format!(
                "Pergunta de anamnese desconhecida: {key}"
            )));
        }
    }

    let mut out = Map::new();
    for key in ANAMNESIS_BOOL_QUESTIONS {
        let value = match obj.get(key) {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                return Err(AppError::validation(format!(
                    "Resposta inválida para '{}': use verdadeiro ou falso",
                    question_label(key)
                )))
            }
        };
        out.insert(key.to_string(), Value::Bool(value));
    }
    for key in ANAMNESIS_TEXT_QUESTIONS {
        let value = match obj.get(key) {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.trim().to_string(),
            Some(_) => {
                return Err(AppError::validation(format!(
                    "Resposta inválida para '{}': use texto",
                    question_label(key)
                )))
            }
        };
        if value.chars().count() > ANAMNESIS_TEXT_ANSWER_MAX {
            return Err(AppError::validation(format!(
                "Resposta de '{}' deve ter no máximo {ANAMNESIS_TEXT_ANSWER_MAX} caracteres",
                question_label(key)
            )));
        }
        out.insert(key.to_string(), Value::String(value));
    }

    for (flag_key, desc_key) in ANAMNESIS_DESCRIPTION_PAIRS {
        let flagged = out.get(flag_key).and_then(Value::as_bool).unwrap_or(false);
        let desc = out.get(desc_key).and_then(Value::as_str).unwrap_or("");
        if flagged && desc.is_empty() {
            return Err(AppError::validation(format!(
                "Descreva {} já que a opção foi assinalada",
                question_label(flag_key).to_lowercase()
            )));
        }
    }

    Ok(Value::Object(out))
}

fn validate_signature_data(raw: &str) -> AppResult<String> {
    let data = raw.trim();
    if data.is_empty() {
        return Err(AppError::validation(
            "Desenhe a assinatura na tela ou selecione outra forma de assinatura",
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
    Ok(data.to_string())
}

// ---------------------------------------------------------------------------
// Validação dos blocos CFO, inventário e declaração
// ---------------------------------------------------------------------------

fn validate_cfo_blocks(input: Value) -> AppResult<Value> {
    let obj = match input {
        Value::Null => Map::new(),
        Value::Object(map) => map,
        _ => return Err(AppError::validation("Blocos da anamnese devem ser um objeto JSON")),
    };
    let mut out = Map::new();
    for (block_key, value) in obj {
        if !ANAMNESIS_CFO_BLOCKS.contains(&block_key.as_str()) {
            return Err(AppError::validation(format!(
                "Bloco de anamnese desconhecido: {block_key}"
            )));
        }
        let mut block_map = Map::new();
        match value {
            Value::Null => {}
            Value::String(s) => {
                let t = s.trim().to_string();
                if t.chars().count() > ANAMNESIS_BLOCK_VALUE_MAX {
                    return Err(AppError::validation(format!(
                        "Bloco '{block_key}': texto acima de {ANAMNESIS_BLOCK_VALUE_MAX} caracteres"
                    )));
                }
                block_map.insert("texto".to_string(), Value::String(t));
            }
            Value::Object(items) => {
                if items.len() > ANAMNESIS_BLOCK_ITEMS_MAX {
                    return Err(AppError::validation(format!(
                        "Bloco '{block_key}': máximo de {ANAMNESIS_BLOCK_ITEMS_MAX} itens"
                    )));
                }
                for (item_key, item_val) in items {
                    let item_key_trim = item_key.trim();
                    if item_key_trim.is_empty() || item_key_trim.chars().count() > 80 {
                        return Err(AppError::validation(format!(
                            "Bloco '{block_key}': chave de item inválida"
                        )));
                    }
                    let text = match item_val {
                        Value::Null => String::new(),
                        Value::String(s) => s.trim().to_string(),
                        Value::Bool(b) => {
                            if b { "Sim".to_string() } else { "Não".to_string() }
                        }
                        Value::Number(n) => n.to_string(),
                        _ => {
                            return Err(AppError::validation(format!(
                                "Bloco '{block_key}', item '{item_key_trim}': use texto"
                            )))
                        }
                    };
                    if text.chars().count() > ANAMNESIS_BLOCK_VALUE_MAX {
                        return Err(AppError::validation(format!(
                            "Bloco '{block_key}', item '{item_key_trim}': acima de {ANAMNESIS_BLOCK_VALUE_MAX} caracteres"
                        )));
                    }
                    block_map.insert(item_key_trim.to_string(), Value::String(text));
                }
            }
            _ => {
                return Err(AppError::validation(format!(
                    "Bloco '{block_key}': use texto ou objeto de itens"
                )))
            }
        }
        out.insert(block_key, Value::Object(block_map));
    }
    Ok(Value::Object(out))
}

fn block_text<'a>(blocks: &'a Value, block: &str) -> &'a str {
    let Some(obj) = blocks.get(block).and_then(Value::as_object) else {
        return "";
    };
    let mut parts: Vec<&str> = Vec::new();
    for (_, v) in obj {
        if let Some(s) = v.as_str() {
            if !s.trim().is_empty() {
                parts.push(s);
            }
        }
    }
    // Retorna a primeira string não vazia; para blocos livres (texto) é o próprio valor.
    parts.first().copied().unwrap_or("")
}

fn validate_inventory(input: Value) -> AppResult<Value> {
    let obj = match input {
        Value::Null => Map::new(),
        Value::Object(map) => map,
        _ => return Err(AppError::validation("Inventário odontológico deve ser um objeto JSON")),
    };
    const ALLOWED: [&str; 7] = [
        "estado_denticao",
        "dentes_presentes",
        "dentes_ausentes",
        "restauracoes",
        "protese",
        "aparelho",
        "observacoes",
    ];
    let mut out = Map::new();
    for (key, value) in obj {
        if !ALLOWED.contains(&key.as_str()) {
            return Err(AppError::validation(format!("Campo de inventário desconhecido: {key}")));
        }
        match key.as_str() {
            "dentes_presentes" | "dentes_ausentes" => {
                let arr = match value {
                    Value::Null => Vec::new(),
                    Value::Array(items) => items,
                    _ => {
                        return Err(AppError::validation(format!(
                            "Inventário: '{key}' deve ser uma lista de códigos FDI"
                        )))
                    }
                };
                let mut list: Vec<String> = Vec::new();
                for item in arr {
                    let raw = item
                        .as_str()
                        .ok_or_else(|| AppError::validation(format!("Inventário: '{key}' contém código inválido")))?;
                    let code = ToothCode::parse(raw)?;
                    let s = code.to_string();
                    if !list.contains(&s) {
                        list.push(s);
                    }
                }
                out.insert(key, json!(list));
            }
            _ => match value {
                Value::Null => {
                    out.insert(key, Value::String(String::new()));
                }
                Value::String(s) => {
                    let t = s.trim().to_string();
                    if t.chars().count() > 2000 {
                        return Err(AppError::validation(format!(
                            "Inventário: '{key}' acima de 2000 caracteres"
                        )));
                    }
                    out.insert(key, Value::String(t));
                }
                _ => {
                    return Err(AppError::validation(format!(
                        "Inventário: '{key}' deve ser texto"
                    )))
                }
            },
        }
    }
    Ok(Value::Object(out))
}

fn text_field(obj: &Map<String, Value>, key: &str, max: usize) -> AppResult<String> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => {
            let t = s.trim().to_string();
            if t.chars().count() > max {
                return Err(AppError::validation(format!(
                    "Declaração: '{key}' acima de {max} caracteres"
                )));
            }
            Ok(t)
        }
        _ => Err(AppError::validation(format!("Declaração: '{key}' deve ser texto"))),
    }
}

fn normalize_signer(raw: &str) -> AppResult<String> {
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

// ---------------------------------------------------------------------------
// Casos de uso
// ---------------------------------------------------------------------------

impl AppCore {
    pub fn list_anamnesis(&self, patient_id: &str) -> AppResult<Vec<AnamnesisDto>> {
        let actor = self.require_permission(Permission::AnamnesisView)?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let rows = self.storage.list_anamnesis_by_patient(pid)?;
        self.log_patient_access(&actor, pid, AuditAction::View, "Anamnese visualizada")?;
        Ok(rows.into_iter().map(anamnesis_to_dto).collect())
    }

    fn resolve_dentist(
        &self,
        actor: &crate::ports::UserRecord,
        raw_dentist_id: &Option<String>,
    ) -> AppResult<(Option<Uuid>, Option<String>)> {
        let dentist_id = match opt_uuid(raw_dentist_id, "Dentista")? {
            Some(id) => {
                let d = self
                    .storage
                    .find_dentist_by_id(id)?
                    .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
                if !d.active {
                    return Err(AppError::validation("Dentista inativo"));
                }
                Some(id)
            }
            None => actor.dentist_id,
        };
        let dentist_name = match dentist_id {
            Some(id) => self.storage.find_dentist_by_id(id)?.map(|d| d.nome),
            None => None,
        };
        Ok((dentist_id, dentist_name))
    }

    pub fn save_anamnesis(&self, input: AnamnesisInput) -> AppResult<AnamnesisDto> {
        let actor = self.require_permission(Permission::AnamnesisManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros de anamnese",
            ));
        }
        let (dentist_id, dentist_name) = self.resolve_dentist(&actor, &input.dentist_id)?;

        let answers = validate_answers(input.answers)?;
        let chief_complaint = required_text(
            &input.chief_complaint,
            "Queixa principal",
            ANAMNESIS_CHIEF_COMPLAINT_MAX,
        )?;
        let blood_pressure = validate_blood_pressure(&input.blood_pressure)?;
        let heart_rate_bpm = validate_heart_rate(input.heart_rate_bpm)?;
        let observations = opt_text(&input.observations, "Observações", ANAMNESIS_OBSERVATIONS_MAX)?;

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
        let signature_data = if signed_mode == "SCREEN" {
            Some(validate_signature_data(&input.signature_data)?)
        } else {
            None
        };
        let signed_at = if signed_mode == "NONE" { None } else { Some(now) };

        let answers_value = answers.clone();
        let snapshot = json!({
            "schema": "anamnesis-v1",
            "patient_id": patient_id.to_string(),
            "patient_name": patient.display_name(),
            "dentist_id": dentist_id.map(|u| u.to_string()),
            "dentist_name": dentist_name,
            "answers": answers_value,
            "blood_pressure": blood_pressure,
            "heart_rate_bpm": heart_rate_bpm,
            "chief_complaint": chief_complaint,
            "observations": observations,
            "signed_mode": signed_mode,
            "signed_at": signed_at.map(to_iso_utc),
            "signature_data": signature_data,
        });
        let snapshot_json = serde_json::to_string(&snapshot)
            .map_err(|_| AppError::internal("Falha ao serializar o snapshot da anamnese"))?;
        let content_sha256 = crate::security::crypto::sha256_hex(snapshot_json.as_bytes());
        let answers_json = serde_json::to_string(&answers)
            .map_err(|_| AppError::internal("Falha ao serializar as respostas da anamnese"))?;

        let mut alerts: Vec<PatientAlertRecord> = Vec::new();
        let has_allergy = answers.get("alergias").and_then(Value::as_bool).unwrap_or(false);
        if has_allergy {
            if let Some(desc) = answers.get("alergias_descricao").and_then(Value::as_str) {
                let desc = desc.trim();
                if !desc.is_empty() {
                    alerts.push(PatientAlertRecord {
                        id: Uuid::new_v4(),
                        patient_id,
                        tipo: "ALERGIA".into(),
                        descricao: desc.to_string(),
                        severidade: "CRITICO".into(),
                        ativo: true,
                        source: "ANAMNESE".into(),
                        created_by: Some(actor.id),
                        created_at: now,
                        updated_at: now,
                    });
                }
            }
        }

        let record = AnamnesisRecord {
            id: Uuid::new_v4(),
            patient_id,
            dentist_id,
            dentist_name,
            answers_json,
            blood_pressure,
            heart_rate_bpm,
            chief_complaint,
            observations,
            signed_mode: signed_mode.clone(),
            signature_data,
            content_sha256,
            signed_at,
            snapshot_json,
            created_at: now,
            mode: "COMPLETE".to_string(),
            blocks_json: "{}".to_string(),
            inventory_json: "{}".to_string(),
            declaration_json: "{}".to_string(),
            signature_meta_json: "{}".to_string(),
            prefilled_by_patient: false,
        };
        self.storage.insert_anamnesis_with_alerts(&record, &alerts)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "anamnesis",
            Some(record.id.to_string()),
            format!("Anamnese registrada (modo de assinatura: {signed_mode})"),
        );
        audit.after_json = Some(
            json!({
                "signed_mode": signed_mode,
                "alerts_synced": alerts.len(),
                "has_signature": record.signature_data.is_some(),
                "mode": "COMPLETE",
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(anamnesis_to_dto(record))
    }

    /// Anamnese CFO: 17 blocos, inventário odontológico, declaração e assinatura por capacidade civil.
    pub fn save_anamnesis_cfo(&self, input: AnamnesisCfoInput) -> AppResult<AnamnesisDto> {
        let actor = self.require_permission(Permission::AnamnesisManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros de anamnese",
            ));
        }
        let (dentist_id, dentist_name) = self.resolve_dentist(&actor, &input.dentist_id)?;

        let mode_raw = input.mode.trim().to_uppercase();
        let mode = if mode_raw.is_empty() { "COMPLETE".to_string() } else { mode_raw };
        if !ANAMNESIS_CFO_MODES.contains(&mode.as_str()) {
            return Err(AppError::validation("Modo de anamnese inválido (use COMPLETE ou SUMMARY)"));
        }

        let blocks = validate_cfo_blocks(input.blocks.clone())?;
        let inventory = validate_inventory(input.inventory.clone())?;

        let mut chief_complaint = input.chief_complaint.trim().to_string();
        if chief_complaint.is_empty() {
            chief_complaint = block_text(&blocks, "queixa_principal").trim().to_string();
        }
        if chief_complaint.is_empty() {
            return Err(AppError::validation("Queixa principal é obrigatória"));
        }
        if chief_complaint.chars().count() > ANAMNESIS_CHIEF_COMPLAINT_MAX {
            return Err(AppError::validation(format!(
                "Queixa principal deve ter no máximo {ANAMNESIS_CHIEF_COMPLAINT_MAX} caracteres"
            )));
        }
        let blood_pressure = validate_blood_pressure(&input.blood_pressure)?;
        let observations = opt_text(&input.observations, "Observações", ANAMNESIS_OBSERVATIONS_MAX)?;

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
        let signature_data = if signed_mode == "SCREEN" {
            Some(validate_signature_data(&input.signature_data)?)
        } else {
            None
        };
        let signed_at = if signed_mode == "NONE" { None } else { Some(now) };

        // Declaração + política de assinatura por capacidade civil (FAQ 26/40).
        let decl_obj = match &input.declaration {
            Value::Null => Map::new(),
            Value::Object(map) => map.clone(),
            _ => return Err(AppError::validation("Declaração deve ser um objeto JSON")),
        };
        let signer_type = normalize_signer(if input.signer_type.trim().is_empty() {
            decl_obj.get("signer_type").and_then(Value::as_str).unwrap_or("")
        } else {
            &input.signer_type
        })?;
        let signer_name = if input.signer_name.trim().is_empty() {
            text_field(&decl_obj, "signer_name", 160)?
        } else {
            input.signer_name.trim().to_string()
        };
        let signer_document = if input.signer_document.trim().is_empty() {
            text_field(&decl_obj, "signer_document", 40)?
        } else {
            input.signer_document.trim().to_string()
        };
        let responsible_name = text_field(&decl_obj, "responsible_name", 160)?;
        let responsible_document = text_field(&decl_obj, "responsible_document", 40)?;
        let witness_name = text_field(&decl_obj, "witness_name", 160)?;
        let witness_document = text_field(&decl_obj, "witness_document", 40)?;
        let place = text_field(&decl_obj, "place", 120)?;
        let fingerprint_collected = decl_obj
            .get("fingerprint_collected")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let accepted = decl_obj.get("accepted").and_then(Value::as_bool).unwrap_or(signed_mode != "NONE");
        let declaration_text = text_field(&decl_obj, "text", MAX_DECLARATION_TEXT)?;
        if signed_mode != "NONE" && !accepted {
            return Err(AppError::validation(
                "A declaração de veracidade das informações deve ser aceita antes da assinatura",
            ));
        }

        let policy = signature_policy_for_patient(&patient);
        if signed_mode != "NONE" {
            match policy.capacity.as_str() {
                "UNDER_16" => {
                    if signer_type != "RESPONSIBLE" {
                        return Err(AppError::validation(
                            "Paciente menor de 16 anos: a assinatura deve ser exclusivamente do Responsável Legal",
                        ));
                    }
                    if signer_name.is_empty() && responsible_name.is_empty() {
                        return Err(AppError::validation("Informe o nome do Responsável Legal signatário"));
                    }
                }
                "BETWEEN_16_18" => {
                    if signer_type != "PATIENT_RESPONSIBLE" {
                        return Err(AppError::validation(
                            "Paciente entre 16 e 18 anos incompletos: assinatura do paciente corroborada pelo Responsável Legal (PATIENT_RESPONSIBLE)",
                        ));
                    }
                    if signer_name.is_empty() || responsible_name.is_empty() {
                        return Err(AppError::validation(
                            "Informe o nome do paciente e do Responsável Legal para assinatura conjunta",
                        ));
                    }
                }
                _ => {
                    if signer_type != "PATIENT" && signer_type != "A_ROGO" {
                        return Err(AppError::validation(
                            "Paciente maior de 18 anos: assinatura do próprio paciente ou a rogo",
                        ));
                    }
                    if signer_type == "A_ROGO" {
                        if signer_name.is_empty() {
                            return Err(AppError::validation("Informe o nome do signatário a rogo"));
                        }
                        if witness_name.is_empty() || witness_document.is_empty() {
                            return Err(AppError::validation(
                                "Assinatura a rogo exige testemunha com nome e documento",
                            ));
                        }
                        if !fingerprint_collected {
                            return Err(AppError::validation(
                                "Assinatura a rogo exige impressão digital do paciente (além da testemunha)",
                            ));
                        }
                    }
                }
            }
        }

        // Respostas legadas derivadas dos blocos (compatibilidade com alertas e PDF legado).
        let alergias_txt = block_text(&blocks, "alergias").to_string();
        let medicamentos_txt = block_text(&blocks, "medicamentos").to_string();
        let sistemicas_txt = block_text(&blocks, "condicoes_sistemicas").to_string();
        let cirurgias_txt = block_text(&blocks, "historia_cirurgica").to_string();
        let outras_txt = block_text(&blocks, "observacoes").to_string();
        let legacy_answers = validate_answers(json!({
            "alergias": !alergias_txt.trim().is_empty(),
            "alergias_descricao": alergias_txt,
            "medicamentos_em_uso": !medicamentos_txt.trim().is_empty(),
            "medicamentos_descricao": medicamentos_txt,
            "doencas_sistemicas": !sistemicas_txt.trim().is_empty(),
            "doencas_descricao": sistemicas_txt,
            "cirurgias_previas": !cirurgias_txt.trim().is_empty(),
            "cirurgias_descricao": cirurgias_txt,
            "outras_informacoes": outras_txt,
        }))?;

        let declaration = json!({
            "accepted": accepted,
            "text": declaration_text,
            "place": place,
            "signer_type": signer_type,
            "signer_name": signer_name,
            "signer_document": signer_document,
            "responsible_name": responsible_name,
            "responsible_document": responsible_document,
            "witness_name": witness_name,
            "witness_document": witness_document,
            "fingerprint_collected": fingerprint_collected,
        });
        let signature_meta = json!({
            "capacity": policy.capacity,
            "warning": policy.warning,
            "patient_may_sign": policy.patient_may_sign,
            "responsible_required": policy.responsible_required,
            "responsible_corroborates": policy.responsible_corroborates,
            "signer_type": signer_type,
            "signer_name": signer_name,
            "signer_document": signer_document,
            "responsible_name": responsible_name,
            "witness_name": witness_name,
            "fingerprint_collected": fingerprint_collected,
            "signed_mode": signed_mode,
        });

        let snapshot = json!({
            "schema": "anamnesis-cfo-v1",
            "patient_id": patient_id.to_string(),
            "patient_name": patient.display_name(),
            "patient_birth_date": patient.data_nascimento,
            "dentist_id": dentist_id.map(|u| u.to_string()),
            "dentist_name": dentist_name,
            "mode": mode,
            "blocks": blocks,
            "inventory": inventory,
            "declaration": declaration,
            "signature_meta": signature_meta,
            "answers": legacy_answers,
            "blood_pressure": blood_pressure,
            "chief_complaint": chief_complaint,
            "observations": observations,
            "signed_mode": signed_mode,
            "signed_at": signed_at.map(to_iso_utc),
            "signature_data": signature_data,
        });
        let snapshot_json = serde_json::to_string(&snapshot)
            .map_err(|_| AppError::internal("Falha ao serializar o snapshot da anamnese"))?;
        let content_sha256 = crate::security::crypto::sha256_hex(snapshot_json.as_bytes());

        let mut alerts: Vec<PatientAlertRecord> = Vec::new();
        {
            let block_key = "alergias";
            let tipo = "ALERGIA";
            let desc = block_text(&blocks, block_key).trim();
            if !desc.is_empty() {
                alerts.push(PatientAlertRecord {
                    id: Uuid::new_v4(),
                    patient_id,
                    tipo: tipo.into(),
                    descricao: desc.to_string(),
                    severidade: "CRITICO".into(),
                    ativo: true,
                    source: "ANAMNESE".into(),
                    created_by: Some(actor.id),
                    created_at: now,
                    updated_at: now,
                });
            }
        }

        let record = AnamnesisRecord {
            id: Uuid::new_v4(),
            patient_id,
            dentist_id,
            dentist_name,
            answers_json: serde_json::to_string(&legacy_answers)
                .map_err(|_| AppError::internal("Falha ao serializar respostas da anamnese"))?,
            blood_pressure,
            // Na anamnese CFO a frequência cardíaca é registrada no exame clínico.
            heart_rate_bpm: None,
            chief_complaint,
            observations,
            signed_mode: signed_mode.clone(),
            signature_data,
            content_sha256,
            signed_at,
            snapshot_json,
            created_at: now,
            mode: mode.clone(),
            blocks_json: serde_json::to_string(&blocks)
                .map_err(|_| AppError::internal("Falha ao serializar blocos da anamnese"))?,
            inventory_json: serde_json::to_string(&inventory)
                .map_err(|_| AppError::internal("Falha ao serializar inventário odontológico"))?,
            declaration_json: serde_json::to_string(&declaration)
                .map_err(|_| AppError::internal("Falha ao serializar declaração"))?,
            signature_meta_json: serde_json::to_string(&signature_meta)
                .map_err(|_| AppError::internal("Falha ao serializar metadados de assinatura"))?,
            prefilled_by_patient: input.prefilled_by_patient,
        };
        self.storage.insert_anamnesis_with_alerts(&record, &alerts)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "anamnesis",
            Some(record.id.to_string()),
            format!(
                "Anamnese CFO registrada (modo {mode}, assinatura {signed_mode}, signatário {signer_type})"
            ),
        );
        audit.after_json = Some(
            json!({
                "signed_mode": signed_mode,
                "signer_type": signer_type,
                "capacity": policy.capacity,
                "alerts_synced": alerts.len(),
                "has_signature": record.signature_data.is_some(),
                "mode": mode,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(anamnesis_to_dto(record))
    }
}
