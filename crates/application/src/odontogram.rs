//! Casos de uso do odontograma: registros legados (Fase 4) + odontograma anatômico em
//! camadas, 3 fases (Inicial/Planejado/Executado), congelamento do inicial com correção
//! por adendo auditado, descritivo editável e integração com orçamentos e evolução.

use crate::clinico_util::{opt_text, opt_uuid, parse_uuid, required_text};
use crate::core::AppCore;
use crate::ports::{
    BudgetEventRecord, OdontogramDescriptiveRecord, OdontogramEntryRecord, OdontogramFreezeRecord, OdontogramLinkRow,
    PatientRecord, UserRecord,
};
use chrono::{DateTime, NaiveDate, Utc};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::cfo;
use odontoclinic_domain::role::Permission;
use odontoclinic_domain::tooth::ToothCode;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{age_on, to_iso_utc, today_display};
use serde_json::json;
use std::collections::HashMap;
use uuid::Uuid;

const MAX_ODONTOGRAM_NOTES: usize = 500;
pub const MAX_ODONTOGRAM_MATERIAL: usize = 80;
pub const MAX_ODONTOGRAM_REASON: usize = 700;
pub const MAX_ODONTOGRAM_DESCRIPTIVE: usize = 8000;

pub(crate) fn parse_birth_date(raw: &Option<String>) -> Option<NaiveDate> {
    raw.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
}

pub(crate) fn signature_policy_for_patient(patient: &PatientRecord) -> SignaturePolicyDto {
    let capacity = cfo::civil_capacity(parse_birth_date(&patient.data_nascimento), today_display());
    let policy = cfo::signature_policy(capacity);
    SignaturePolicyDto {
        capacity: cfo::capacity_code(capacity).to_string(),
        patient_may_sign: policy.patient_may_sign,
        responsible_required: policy.responsible_required,
        responsible_corroborates: policy.responsible_corroborates,
        a_rogo_allowed: policy.a_rogo_allowed,
        warning: policy.warning.to_string(),
    }
}

fn normalize_condition(raw: &str) -> AppResult<String> {
    let c = raw.trim().to_uppercase();
    if cfo::is_valid_condition(&c) {
        Ok(c)
    } else {
        Err(AppError::validation(format!("Condição odontológica inválida: {raw}")))
    }
}

/// Retorna `None` para dente inteiro (`WHOLE` ou vazio) ou o código canônico da face.
fn normalize_surface(raw: &str) -> AppResult<Option<String>> {
    let s = raw.trim().to_uppercase();
    if s.is_empty() || s == "WHOLE" {
        return Ok(None);
    }
    if ODONTOGRAM_SURFACES.contains(&s.as_str()) {
        Ok(Some(s))
    } else {
        Err(AppError::validation(format!("Face dentária inválida: {raw}")))
    }
}

fn validate_layer_target(layer: &str, target: &str) -> AppResult<()> {
    let ok = match layer {
        "PRESENCE" => target == "WHOLE",
        "ROOT_ENDO" | "IMPLANT" => target.starts_with("ROOT_"),
        "CORONAL_FACE" | "PROSTHESIS" | "ORTHO_PERIO" => {
            target == "WHOLE" || target == "CERVICAL" || ODONTOGRAM_SURFACES.contains(&target)
        }
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(AppError::validation(format!(
            "Alvo '{target}' incompatível com a camada '{}'. Use faces para coroa, raízes (ROOT_*) para endodontia/implante ou WHOLE para dente inteiro.",
            odontogram_layer_label(layer)
        )))
    }
}

fn phase_rank(phase: &str) -> u8 {
    match phase {
        "INITIAL" => 0,
        "PLANNED" => 1,
        "EXECUTED" => 2,
        _ => 3,
    }
}

fn auto_descriptive(entries: &[OdontogramEntryRecord]) -> String {
    let mut current: Vec<&OdontogramEntryRecord> = entries
        .iter()
        .filter(|e| e.is_current && e.condition != "SADIO")
        .filter(|e| e.tooth_code.is_some())
        .collect();
    current.sort_by(|a, b| {
        (phase_rank(&a.phase), a.tooth_code.clone(), a.layer.clone(), a.target_part.clone())
            .cmp(&(phase_rank(&b.phase), b.tooth_code.clone(), b.layer.clone(), b.target_part.clone()))
    });
    if current.is_empty() {
        return "Nenhuma alteração registrada no odontograma.".to_string();
    }
    let mut lines = Vec::new();
    let mut last_phase = "";
    for e in current {
        if e.phase != last_phase {
            lines.push(format!("[{}]", odontogram_phase_label(&e.phase)));
            last_phase = &e.phase;
        }
        let mut line = format!(
            "Dente {}: {} — {}",
            e.tooth_code.as_deref().unwrap_or("-"),
            odontogram_condition_label(&e.condition),
            odontogram_target_label(&e.target_part)
        );
        if let Some(state) = e.implant_state.as_deref() {
            line.push_str(&format!(" ({})", odontogram_implant_state_label(state)));
        }
        if let Some(mat) = e.material.as_deref().filter(|m| !m.trim().is_empty()) {
            line.push_str(&format!(" [material: {mat}]"));
        }
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&e.metadata_json) {
            if let Some(extra) = v.get("notes").and_then(|n| n.as_str()).filter(|s| !s.is_empty()) {
                line.push_str(&format!(" — obs.: {extra}"));
            }
        }
        if e.entry_kind == "ADDENDUM" {
            line.push_str(&format!(
                " [ADENDO: {}]",
                e.reason.as_deref().unwrap_or("sem motivo informado")
            ));
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// Normaliza as faces de um item de orçamento: aceita códigos isolados (`M`, `O`, `D`)
/// ou agrupados (`MOD`, `M-O`) e devolve a lista canônica, sem duplicatas e na ordem
/// de `ODONTOGRAM_SURFACES`.
fn parse_item_surfaces(surfaces_json: &Option<String>) -> Vec<String> {
    let raw_list = match surfaces_json {
        Some(raw) if !raw.trim().is_empty() => {
            serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
        }
        _ => Vec::new(),
    };
    let mut out: Vec<String> = Vec::new();
    for token in raw_list {
        for part in token.split(['-', '/', ',', ' ']) {
            let part = part.trim().to_uppercase();
            if part.is_empty() {
                continue;
            }
            if ODONTOGRAM_SURFACES.contains(&part.as_str()) {
                if !out.contains(&part) {
                    out.push(part);
                }
            } else if part.chars().all(|c| ODONTOGRAM_SURFACES.contains(&c.to_string().as_str())) {
                // Grupo de faces (ex.: "MOD" = M, O, D).
                for ch in part.chars() {
                    let code = ch.to_string();
                    if !out.contains(&code) {
                        out.push(code);
                    }
                }
            }
        }
    }
    out.sort_by_key(|c| ODONTOGRAM_SURFACES.iter().position(|x| x == c).unwrap_or(usize::MAX));
    out
}

/// Define os alvos (dente inteiro, raiz ou faces) para aplicar um item de orçamento
/// conforme a camada da condição escolhida. Condições de presença (ex.: exodontia)
/// valem sempre para o dente inteiro; camadas radiculares/implante usam a raiz toda.
fn apply_budget_targets(condition: &str, layer: &str, surfaces: Vec<String>) -> Vec<Option<String>> {
    match layer {
        "PRESENCE" => vec![None],
        "ROOT_ENDO" | "IMPLANT" => vec![Some("ROOT_ALL".to_string())],
        _ if condition == "EXODONTIA" || condition == "EXODONTIA_INDICADA" || condition == "AUSENTE" => {
            vec![None]
        }
        _ if surfaces.is_empty() => vec![None],
        _ => {
            let mut out: Vec<Option<String>> = Vec::new();
            for s in surfaces {
                let target = Some(s);
                if !out.contains(&target) {
                    out.push(target);
                }
            }
            out
        }
    }
}

fn entry_to_dto(e: OdontogramEntryRecord, linked: Vec<OdontogramBudgetLinkDto>) -> OdontogramEntryDto {
    OdontogramEntryDto {
        id: e.id.to_string(),
        patient_id: e.patient_id.to_string(),
        dentition: e.dentition,
        scope: e.scope,
        tooth_code: e.tooth_code,
        surface: e.surface,
        condition: e.condition,
        notes: e.notes,
        source_budget_item_id: e.source_budget_item_id.map(|u| u.to_string()),
        recorded_by_name: e.recorded_by_name,
        recorded_at: to_iso_utc(e.recorded_at),
        is_current: e.is_current,
        superseded_by_id: e.superseded_by_id.map(|u| u.to_string()),
        linked_items: linked,
        phase: e.phase,
        layer: e.layer,
        target_part: e.target_part,
        material: e.material,
        implant_state: e.implant_state,
        origin: e.origin,
        entry_kind: e.entry_kind,
        amends_entry_id: e.amends_entry_id.map(|u| u.to_string()),
        reason: e.reason,
        source_evolution_id: e.source_evolution_id.map(|u| u.to_string()),
    }
}

impl AppCore {
    /// Registra acesso ao prontuário (LGPD) sem dados clínicos sensíveis.
    pub(crate) fn log_patient_access(
        &self,
        actor: &UserRecord,
        patient_id: Uuid,
        action: AuditAction,
        summary: impl Into<String>,
    ) -> AppResult<()> {
        let event = self.make_audit(Some(actor), action, "patient_record_access", Some(patient_id.to_string()), summary);
        self.storage.append_audit(&event)?;
        Ok(())
    }

    pub(crate) fn odontogram_state(&self, patient_id: Uuid) -> AppResult<OdontogramDto> {
        let entries = self.storage.list_odontogram_entries(patient_id)?;
        let links = self.storage.list_odontogram_links(patient_id)?;
        let freeze = self.storage.find_odontogram_freeze(patient_id)?;
        let descriptive = self.storage.find_odontogram_descriptive(patient_id)?;
        let patient = self.storage.find_patient_by_id(patient_id)?;
        let mut links_by_entry: HashMap<Uuid, Vec<OdontogramBudgetLinkDto>> = HashMap::new();
        for l in links {
            links_by_entry.entry(l.entry_id).or_default().push(link_to_dto(l));
        }
        let auto = auto_descriptive(&entries);
        let dtos: Vec<OdontogramEntryDto> = entries
            .into_iter()
            .map(|e| {
                let linked = links_by_entry.remove(&e.id).unwrap_or_default();
                entry_to_dto(e, linked)
            })
            .collect();
        let freeze_dto = freeze.as_ref().map(|f| OdontogramFreezeDto {
            patient_id: f.patient_id.to_string(),
            frozen_at: to_iso_utc(f.frozen_at),
            frozen_by_name: f.frozen_by_name.clone(),
            content_sha256: f.content_sha256.clone(),
            frozen: true,
            entries_count: dtos
                .iter()
                .filter(|e| e.phase == "INITIAL" && e.entry_kind == "BASE" && e.is_current)
                .count() as i64,
            addendums_count: dtos
                .iter()
                .filter(|e| e.phase == "INITIAL" && e.entry_kind == "ADDENDUM")
                .count() as i64,
        });
        Ok(OdontogramDto {
            patient_id: patient_id.to_string(),
            entries: dtos,
            freeze: freeze_dto,
            descriptive: descriptive
                .as_ref()
                .map(|d| d.text.clone())
                .unwrap_or(auto),
            descriptive_is_custom: descriptive.is_some(),
            descriptive_updated_at: descriptive.as_ref().map(|d| to_iso_utc(d.updated_at)),
            descriptive_updated_by_name: descriptive.as_ref().and_then(|d| d.updated_by_name.clone()),
            signature_policy: patient.as_ref().map(signature_policy_for_patient),
        })
    }

    pub fn odontogram_get(&self, patient_id: &str) -> AppResult<OdontogramDto> {
        let actor = self.require_permission(Permission::OdontogramView)?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let state = self.odontogram_state(pid)?;
        self.log_patient_access(&actor, pid, AuditAction::View, "Odontograma visualizado")?;
        Ok(state)
    }

    #[allow(clippy::too_many_arguments)]
    fn add_odontogram_entry(
        &self,
        actor: &UserRecord,
        patient_id: Uuid,
        tooth: ToothCode,
        surface: Option<String>,
        condition: String,
        notes: Option<String>,
        source_budget_item_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<OdontogramEntryRecord> {
        let layer = cfo::default_layer_for_condition(&condition).to_string();
        let target_part = match layer.as_str() {
            "ROOT_ENDO" | "IMPLANT" => "ROOT_ALL".to_string(),
            _ => surface.clone().unwrap_or_else(|| "WHOLE".to_string()),
        };
        let metadata = if let Some(n) = notes.as_deref() {
            json!({ "notes": n }).to_string()
        } else {
            "{}".to_string()
        };
        let record = OdontogramEntryRecord {
            id: Uuid::new_v4(),
            patient_id,
            dentition: if tooth.is_permanent() { "PERMANENT" } else { "DECIDUOUS" }.to_string(),
            scope: "TOOTH".to_string(),
            tooth_code: Some(tooth.to_string()),
            region_code: None,
            surface,
            condition,
            notes: None,
            source_budget_item_id,
            recorded_by: Some(actor.id),
            recorded_by_name: None,
            recorded_at: now,
            is_current: true,
            superseded_by_id: None,
            phase: "INITIAL".to_string(),
            layer,
            target_part,
            material: None,
            implant_state: None,
            origin: "CLINIC".to_string(),
            metadata_json: metadata,
            source_evolution_id: None,
            entry_kind: "BASE".to_string(),
            amends_entry_id: None,
            reason: None,
        };
        self.storage.insert_odontogram_entry_superseding(&record)?;
        Ok(record)
    }

    /// Registro legado (Fase 4): mantém semântica de substituição por dente/face na fase inicial.
    pub fn odontogram_add(&self, input: OdontogramInput) -> AppResult<OdontogramDto> {
        let actor = self.require_permission(Permission::OdontogramManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros no odontograma",
            ));
        }
        let tooth = ToothCode::parse(&input.tooth_code)?;
        let surface = normalize_surface(&input.surface)?;
        let condition = normalize_condition(&input.condition)?;
        let notes = opt_text(&input.notes, "Observações", MAX_ODONTOGRAM_NOTES)?;
        let source_item_id = opt_uuid(&input.source_budget_item_id, "Item de orçamento")?;

        if self.storage.find_odontogram_freeze(patient_id)?.is_some() {
            return Err(AppError::conflict(
                "Odontograma inicial congelado; registre um adendo auditado para corrigir ou complementar",
            ));
        }

        let mut link_event: Option<(Uuid, String)> = None;
        if let Some(item_id) = source_item_id {
            let row = self
                .storage
                .find_budget_item_detail(item_id)?
                .ok_or_else(|| AppError::not_found("Item de orçamento não encontrado"))?;
            let budget = self
                .storage
                .find_budget_by_id(row.budget_id)?
                .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
            if budget.patient_id != patient_id {
                return Err(AppError::validation("Item de orçamento não pertence a este paciente"));
            }
            if budget.status != "APROVADO_TOTAL" && budget.status != "APROVADO_PARCIAL" {
                return Err(AppError::validation(
                    "Somente itens de orçamento aprovado podem ser vinculados ao odontograma",
                ));
            }
            if row.record.approval_status != "APPROVED" {
                return Err(AppError::validation(
                    "Somente itens aprovados podem ser vinculados ao odontograma",
                ));
            }
            if row.record.tooth_code.as_deref() != Some(tooth.to_string().as_str()) {
                return Err(AppError::validation("O dente informado difere do dente do item de orçamento"));
            }
            link_event = Some((
                budget.id,
                format!(
                    "Item '{}' vinculado ao odontograma (dente {tooth})",
                    row.record.procedure_name_snapshot
                ),
            ));
        }

        let record = self.add_odontogram_entry(
            &actor,
            patient_id,
            tooth,
            surface,
            condition.clone(),
            notes,
            source_item_id,
            now,
        )?;

        if let Some((budget_id, summary)) = link_event {
            let event = BudgetEventRecord {
                id: Uuid::new_v4(),
                budget_id,
                action: "ODONTOGRAM_LINKED".into(),
                summary,
                user_id: Some(actor.id),
                user_name: Some(actor.display_name.clone()),
                created_at: now,
            };
            self.storage.insert_budget_event(&event)?;
        }

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "odontogram",
            Some(record.id.to_string()),
            format!("Registro de odontograma criado (dente {tooth}, condição {condition})"),
        );
        audit.after_json = Some(
            json!({
                "tooth_code": tooth.to_string(),
                "surface": record.surface,
                "condition": condition,
                "phase": record.phase,
                "layer": record.layer,
                "target_part": record.target_part,
                "from_budget_item": record.source_budget_item_id.is_some(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.odontogram_state(patient_id)
    }

    /// Registro anatômico em camadas (aditivo): todas as camadas coexistem sem sobrescrita.
    pub fn odontogram_add_layered(&self, input: OdontogramLayerInput) -> AppResult<OdontogramDto> {
        let actor = self.require_permission(Permission::OdontogramManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros no odontograma",
            ));
        }
        let tooth = ToothCode::parse(&input.tooth_code)?;
        let condition = normalize_condition(&input.condition)?;
        let phase = cfo::normalize_phase(&input.phase)?;
        let layer = cfo::normalize_layer(&input.layer, &condition)?;
        let target_part = cfo::normalize_target_part(&layer, &input.target_part)?;
        validate_layer_target(&layer, &target_part)?;
        let material = opt_text(&input.material, "Material", MAX_ODONTOGRAM_MATERIAL)?;
        let implant_state = cfo::normalize_implant_state(&input.implant_state)?;
        if implant_state.is_some() && layer != "IMPLANT" {
            return Err(AppError::validation(
                "Estado do implante só pode ser informado na camada IMPLANT",
            ));
        }
        let origin = cfo::normalize_origin(&input.origin)?;
        let notes = opt_text(&input.notes, "Observações", MAX_ODONTOGRAM_NOTES)?;
        let source_item_id = opt_uuid(&input.source_budget_item_id, "Item de orçamento")?;

        if phase == "INITIAL" && self.storage.find_odontogram_freeze(patient_id)?.is_some() {
            return Err(AppError::conflict(
                "Odontograma inicial congelado; use adendo auditado (motivo obrigatório) para corrigir",
            ));
        }

        if let Some(item_id) = source_item_id {
            let row = self
                .storage
                .find_budget_item_detail(item_id)?
                .ok_or_else(|| AppError::not_found("Item de orçamento não encontrado"))?;
            let budget = self
                .storage
                .find_budget_by_id(row.budget_id)?
                .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
            if budget.patient_id != patient_id {
                return Err(AppError::validation("Item de orçamento não pertence a este paciente"));
            }
        }

        if source_item_id.is_none() {
            let existing = self.storage.list_odontogram_entries(patient_id)?;
            let dup = existing.iter().any(|e| {
                e.is_current
                    && e.phase == phase
                    && e.tooth_code.as_deref() == Some(tooth.to_string().as_str())
                    && e.layer == layer
                    && e.target_part == target_part
                    && e.condition == condition
                    && e.implant_state == implant_state
            });
            if dup {
                return Err(AppError::conflict(
                    "Já existe registro atual com esta condição/alvo nesta fase e camada para o dente",
                ));
            }
        }

        let metadata = match notes.as_deref() {
            Some(n) => json!({ "notes": n }).to_string(),
            None => "{}".to_string(),
        };
        let record = OdontogramEntryRecord {
            id: Uuid::new_v4(),
            patient_id,
            dentition: if tooth.is_permanent() { "PERMANENT" } else { "DECIDUOUS" }.to_string(),
            scope: "TOOTH".to_string(),
            tooth_code: Some(tooth.to_string()),
            region_code: None,
            surface: if ODONTOGRAM_SURFACES.contains(&target_part.as_str()) {
                Some(target_part.clone())
            } else {
                None
            },
            condition: condition.clone(),
            notes: None,
            source_budget_item_id: source_item_id,
            recorded_by: Some(actor.id),
            recorded_by_name: None,
            recorded_at: now,
            is_current: true,
            superseded_by_id: None,
            phase: phase.clone(),
            layer: layer.clone(),
            target_part: target_part.clone(),
            material,
            implant_state,
            origin,
            metadata_json: metadata,
            source_evolution_id: None,
            entry_kind: "BASE".to_string(),
            amends_entry_id: None,
            reason: None,
        };
        self.storage.insert_odontogram_entry_layered(&record)?;

        if let Some(item_id) = source_item_id {
            if let Some(row) = self.storage.find_budget_item_detail(item_id)? {
                let event = BudgetEventRecord {
                    id: Uuid::new_v4(),
                    budget_id: row.budget_id,
                    action: "ODONTOGRAM_LINKED".into(),
                    summary: format!(
                        "Item '{}' vinculado ao odontograma em camadas (dente {tooth}, fase {})",
                        row.record.procedure_name_snapshot,
                        odontogram_phase_label(&phase)
                    ),
                    user_id: Some(actor.id),
                    user_name: Some(actor.display_name.clone()),
                    created_at: now,
                };
                self.storage.insert_budget_event(&event)?;
            }
        }

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "odontogram",
            Some(record.id.to_string()),
            format!(
                "Oddontograma: {} no dente {tooth} (fase {}, camada {}, alvo {})",
                odontogram_condition_label(&condition),
                odontogram_phase_label(&phase),
                odontogram_layer_label(&layer),
                target_part
            ),
        );
        audit.after_json = Some(
            json!({
                "phase": phase,
                "layer": layer,
                "target_part": target_part,
                "condition": condition,
                "tooth_code": tooth.to_string(),
                "from_budget_item": source_item_id.is_some(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.odontogram_state(patient_id)
    }

    /// Adendo/retificação do odontograma inicial: permitido após o congelamento, sempre auditado.
    pub fn odontogram_add_addendum(&self, input: OdontogramAddendumInput) -> AppResult<OdontogramDto> {
        let actor = self.require_permission(Permission::OdontogramManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(patient_id)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let reason = required_text(&input.reason, "Motivo do adendo", MAX_ODONTOGRAM_REASON)?;
        let condition = normalize_condition(&input.condition)?;
        let layer = cfo::normalize_layer(&input.layer, &condition)?;

        let tooth_raw = input.tooth_code.trim();
        let (tooth_code, dentition) = if tooth_raw.is_empty() {
            (None, "PERMANENT".to_string())
        } else {
            let tooth = ToothCode::parse(tooth_raw)?;
            (
                Some(tooth.to_string()),
                if tooth.is_permanent() { "PERMANENT" } else { "DECIDUOUS" }.to_string(),
            )
        };
        let target_part = if tooth_code.is_none() && input.target_part.trim().is_empty() {
            "WHOLE".to_string()
        } else {
            cfo::normalize_target_part(&layer, &input.target_part)?
        };
        if tooth_code.is_some() {
            validate_layer_target(&layer, &target_part)?;
        } else if target_part != "WHOLE" {
            return Err(AppError::validation(
                "Adendo geral (sem dente) deve usar alvo WHOLE",
            ));
        }
        let material = opt_text(&input.material, "Material", MAX_ODONTOGRAM_MATERIAL)?;
        let implant_state = cfo::normalize_implant_state(&input.implant_state)?;
        if implant_state.is_some() && layer != "IMPLANT" {
            return Err(AppError::validation(
                "Estado do implante só pode ser informado na camada IMPLANT",
            ));
        }
        let origin = cfo::normalize_origin(&input.origin)?;
        let notes = opt_text(&input.notes, "Observações", MAX_ODONTOGRAM_NOTES)?;
        let amends_uuid = opt_uuid(&input.amends_entry_id, "Registro corrigido")?;
        if let Some(target_id) = amends_uuid {
            let target = self
                .storage
                .find_odontogram_entry_by_id(target_id)?
                .ok_or_else(|| AppError::not_found("Registro do odontograma a corrigir não encontrado"))?;
            if target.patient_id != patient_id {
                return Err(AppError::validation(
                    "Registro corrigido não pertence a este paciente",
                ));
            }
        }

        let metadata = match notes.as_deref() {
            Some(n) => json!({ "notes": n }).to_string(),
            None => "{}".to_string(),
        };
        let record = OdontogramEntryRecord {
            id: Uuid::new_v4(),
            patient_id,
            dentition,
            scope: if tooth_code.is_some() { "TOOTH".to_string() } else { "GENERAL".to_string() },
            tooth_code,
            region_code: None,
            surface: if ODONTOGRAM_SURFACES.contains(&target_part.as_str()) {
                Some(target_part.clone())
            } else {
                None
            },
            condition: condition.clone(),
            notes: None,
            source_budget_item_id: None,
            recorded_by: Some(actor.id),
            recorded_by_name: None,
            recorded_at: now,
            is_current: true,
            superseded_by_id: None,
            phase: "INITIAL".to_string(),
            layer: layer.clone(),
            target_part: target_part.clone(),
            material,
            implant_state,
            origin,
            metadata_json: metadata,
            source_evolution_id: None,
            entry_kind: "ADDENDUM".to_string(),
            amends_entry_id: amends_uuid,
            reason: Some(reason.clone()),
        };
        self.storage.insert_odontogram_entry_layered(&record)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "odontogram_addendum",
            Some(record.id.to_string()),
            format!("Adendo de odontograma registrado (motivo: {reason})"),
        );
        audit.after_json = Some(
            json!({
                "amends_entry_id": amends_uuid.map(|u| u.to_string()),
                "condition": condition,
                "phase": "INITIAL",
                "entry_kind": "ADDENDUM",
                "tooth_code": record.tooth_code,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.odontogram_state(patient_id)
    }

    /// Congela o odontograma inicial com hash SHA-256 e snapshot imutável.
    pub fn odontogram_freeze(&self, input: OdontogramFreezeInput) -> AppResult<OdontogramDto> {
        let actor = self.require_permission(Permission::OdontogramManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(patient_id)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        if self.storage.find_odontogram_freeze(patient_id)?.is_some() {
            return Err(AppError::conflict(
                "Odontograma inicial já está congelado; correções somente por adendo auditado",
            ));
        }
        let all = self.storage.list_odontogram_entries(patient_id)?;
        let initial: Vec<&OdontogramEntryRecord> = all
            .iter()
            .filter(|e| e.phase == "INITIAL" && e.entry_kind == "BASE" && e.is_current)
            .collect();
        if initial.is_empty() {
            return Err(AppError::validation(
                "Registre ao menos um achado no odontograma inicial antes de congelá-lo",
            ));
        }
        let entries_json: Vec<serde_json::Value> = initial
            .iter()
            .map(|e| {
                json!({
                    "id": e.id.to_string(),
                    "tooth_code": e.tooth_code,
                    "layer": e.layer,
                    "target_part": e.target_part,
                    "condition": e.condition,
                    "material": e.material,
                    "implant_state": e.implant_state,
                    "origin": e.origin,
                    "metadata_json": e.metadata_json,
                    "recorded_at": to_iso_utc(e.recorded_at),
                })
            })
            .collect();
        let snapshot = json!({
            "schema": "odontogram-freeze-v1",
            "patient_id": patient_id.to_string(),
            "frozen_at": to_iso_utc(now),
            "entries": entries_json,
        });
        let snapshot_json = serde_json::to_string(&snapshot)
            .map_err(|_| AppError::internal("Falha ao serializar snapshot do odontograma"))?;
        let content_sha256 = crate::security::crypto::sha256_hex(snapshot_json.as_bytes());
        let freeze = OdontogramFreezeRecord {
            patient_id,
            frozen_at: now,
            frozen_by: Some(actor.id),
            frozen_by_name: Some(actor.display_name.clone()),
            content_sha256: content_sha256.clone(),
            snapshot_json,
        };
        self.storage.insert_odontogram_freeze(&freeze)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Approve,
            "odontogram_freeze",
            Some(patient_id.to_string()),
            "Odontograma inicial congelado",
        );
        audit.after_json = Some(
            json!({
                "content_sha256": content_sha256,
                "entries": initial.len(),
                "frozen_at": to_iso_utc(now),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.odontogram_state(patient_id)
    }

    pub fn odontogram_save_descriptive(&self, input: OdontogramDescriptiveInput) -> AppResult<OdontogramDto> {
        let actor = self.require_permission(Permission::OdontogramManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(patient_id)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let text = input.text.trim().to_string();
        if text.chars().count() > MAX_ODONTOGRAM_DESCRIPTIVE {
            return Err(AppError::validation(format!(
                "Descritivo do odontograma deve ter no máximo {MAX_ODONTOGRAM_DESCRIPTIVE} caracteres"
            )));
        }
        if text.is_empty() {
            return Err(AppError::validation("Descritivo do odontograma é obrigatório"));
        }
        self.storage.upsert_odontogram_descriptive(&OdontogramDescriptiveRecord {
            patient_id,
            text,
            updated_by: Some(actor.id),
            updated_by_name: Some(actor.display_name.clone()),
            updated_at: now,
        })?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "odontogram_descriptive",
            Some(patient_id.to_string()),
            "Descritivo do odontograma atualizado",
        );
        self.storage.append_audit(&audit)?;
        self.odontogram_state(patient_id)
    }

    /// Importa itens de orçamento aprovado como achados PLANEJADOS pendentes no odontograma.
    pub fn odontogram_apply_budget_item(&self, input: OdontogramApplyInput) -> AppResult<OdontogramDto> {
        let actor = self.require_permission(Permission::OdontogramManage)?;
        let now = self.now();
        let item_id = parse_uuid(&input.item_id, "Item de orçamento")?;
        let condition = normalize_condition(&input.condition)?;
        let notes = opt_text(&input.notes, "Observações", MAX_ODONTOGRAM_NOTES)?;

        let row = self
            .storage
            .find_budget_item_detail(item_id)?
            .ok_or_else(|| AppError::not_found("Item de orçamento não encontrado"))?;
        let budget = self
            .storage
            .find_budget_by_id(row.budget_id)?
            .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
        if budget.status != "APROVADO_TOTAL" && budget.status != "APROVADO_PARCIAL" {
            return Err(AppError::validation(
                "Somente itens de orçamento aprovado podem ser aplicados no odontograma",
            ));
        }
        if row.record.approval_status != "APPROVED" {
            return Err(AppError::validation(
                "Somente itens aprovados podem ser aplicados no odontograma",
            ));
        }
        if row.record.execution_status == "CANCELLED" {
            return Err(AppError::validation("Item cancelado não pode ser aplicado no odontograma"));
        }
        let tooth_raw = row
            .record
            .tooth_code
            .as_deref()
            .ok_or_else(|| AppError::validation("Item do orçamento não está vinculado a um dente"))?;
        let tooth = ToothCode::parse(tooth_raw)?;
        let patient = self
            .storage
            .find_patient_by_id(budget.patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros no odontograma",
            ));
        }

        let surfaces = parse_item_surfaces(&row.record.surfaces_json);
        let layer = cfo::default_layer_for_condition(&condition).to_string();
        let targets = apply_budget_targets(&condition, &layer, surfaces);
        for surface in &targets {
            let target_part = match layer.as_str() {
                "ROOT_ENDO" | "IMPLANT" => "ROOT_ALL".to_string(),
                _ => surface.clone().unwrap_or_else(|| "WHOLE".to_string()),
            };
            validate_layer_target(&layer, &target_part)?;
        }

        let current = self.storage.list_odontogram_entries(budget.patient_id)?;
        let mut planned_records = Vec::new();
        for surface in &targets {
            // Faces só fazem sentido em camadas coronais/protéticas/ortodônticas; para dente
            // inteiro o `surface` fica nulo mesmo que o orçamento tenha indicado faces.
            let surface_value = match layer.as_str() {
                "PRESENCE" | "ROOT_ENDO" | "IMPLANT" => None,
                _ => surface.clone(),
            };
            let target_part = match layer.as_str() {
                "ROOT_ENDO" | "IMPLANT" => "ROOT_ALL".to_string(),
                _ => surface.clone().unwrap_or_else(|| "WHOLE".to_string()),
            };
            let same_condition = current.iter().any(|e| {
                e.is_current
                    && e.phase == "PLANNED"
                    && e.tooth_code.as_deref() == Some(tooth.to_string().as_str())
                    && e.target_part == target_part
                    && e.condition == condition
            });
            if same_condition {
                return Err(AppError::conflict(
                    "Já existe um registro planejado atual com esta condição para este dente/face",
                ));
            }
            let metadata = match notes.as_deref() {
                Some(n) => json!({ "notes": n }).to_string(),
                None => "{}".to_string(),
            };
            planned_records.push(OdontogramEntryRecord {
                id: Uuid::new_v4(),
                patient_id: budget.patient_id,
                dentition: if tooth.is_permanent() { "PERMANENT" } else { "DECIDUOUS" }.to_string(),
                scope: "TOOTH".to_string(),
                tooth_code: Some(tooth.to_string()),
                region_code: None,
                surface: surface_value,
                condition: condition.clone(),
                notes: None,
                source_budget_item_id: Some(item_id),
                recorded_by: Some(actor.id),
                recorded_by_name: None,
                recorded_at: now,
                is_current: true,
                superseded_by_id: None,
                phase: "PLANNED".to_string(),
                layer: layer.clone(),
                target_part,
                material: None,
                implant_state: None,
                origin: "CLINIC".to_string(),
                metadata_json: metadata,
                source_evolution_id: None,
                entry_kind: "BASE".to_string(),
                amends_entry_id: None,
                reason: None,
            });
        }

        let mut first_id: Option<Uuid> = None;
        for record in &planned_records {
            self.storage.insert_odontogram_entry_layered(record)?;
            if first_id.is_none() {
                first_id = Some(record.id);
            }
        }

        let event = BudgetEventRecord {
            id: Uuid::new_v4(),
            budget_id: budget.id,
            action: "ODONTOGRAM_LINKED".into(),
            summary: format!(
                "Item '{}' importado ao odontograma como planejado (dente {tooth})",
                row.record.procedure_name_snapshot
            ),
            user_id: Some(actor.id),
            user_name: Some(actor.display_name.clone()),
            created_at: now,
        };
        self.storage.insert_budget_event(&event)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "odontogram",
            first_id.map(|u| u.to_string()),
            format!(
                "Odontograma planejado atualizado a partir do orçamento {} (dente {tooth}, condição {condition})",
                budget.code
            ),
        );
        audit.after_json = Some(
            json!({
                "tooth_code": tooth.to_string(),
                "condition": condition,
                "phase": "PLANNED",
                "budget_id": budget.id.to_string(),
                "budget_item_id": item_id.to_string(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.odontogram_state(budget.patient_id)
    }

    /// Adiciona um achado atual do odontograma como item de um orçamento em rascunho.
    /// Reutiliza as regras de orçamento (`save_budget`, `save_budget_plan`, `save_budget_item`) e
    /// registra o vínculo item ↔ achado (`odontogram_entry_id`) para rastreabilidade e evitar duplicidade.
    pub fn odontogram_add_to_budget(&self, input: OdontogramBudgetInput) -> AppResult<BudgetDto> {
        let actor = self.require_permission(Permission::BudgetsManage)?;
        if !actor.role.can(Permission::OdontogramView) {
            return Err(AppError::forbidden(
                "Seu perfil não tem permissão para acessar o odontograma",
            ));
        }
        let now = self.now();
        let entry_id = parse_uuid(&input.entry_id, "Achado do odontograma")?;
        let procedure_id = parse_uuid(&input.procedure_id, "Procedimento")?;
        let dentist_id = parse_uuid(&input.dentist_id, "Dentista")?;
        let notes = opt_text(&input.notes, "Observações", MAX_ODONTOGRAM_NOTES)?;
        let entry = self
            .storage
            .find_odontogram_entry_by_id(entry_id)?
            .ok_or_else(|| AppError::not_found("Achado do odontograma não encontrado"))?;
        if !entry.is_current {
            return Err(AppError::validation(
                "Somente achados atuais do odontograma podem ser adicionados ao orçamento",
            ));
        }
        let tooth_raw = entry
            .tooth_code
            .as_deref()
            .ok_or_else(|| AppError::validation("O achado do odontograma não está vinculado a um dente"))?;
        let tooth = ToothCode::parse(tooth_raw)?;
        let patient = self
            .storage
            .find_patient_by_id(entry.patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos orçamentos",
            ));
        }

        let face_of = |raw: &str| -> Option<String> {
            let up = raw.trim().to_uppercase();
            if matches!(up.as_str(), "V" | "P" | "L" | "M" | "D" | "O" | "I") {
                Some(up)
            } else {
                None
            }
        };
        let surfaces: Vec<String> = entry
            .surface
            .as_deref()
            .and_then(face_of)
            .or_else(|| face_of(&entry.target_part))
            .into_iter()
            .collect();

        // Orçamento em rascunho: o informado (mesmo paciente) ou um existente do paciente, ou cria um novo.
        let mut created_budget = false;
        let budget_id = match input.budget_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let bid = parse_uuid(raw, "Orçamento")?;
                let budget = self
                    .storage
                    .find_budget_by_id(bid)?
                    .ok_or_else(|| AppError::not_found("Orçamento não encontrado"))?;
                if budget.patient_id != entry.patient_id {
                    return Err(AppError::validation("Orçamento não pertence ao paciente do achado"));
                }
                if budget.status != "RASCUNHO" {
                    return Err(AppError::validation(
                        "Somente orçamentos em rascunho podem receber novos itens; reabra o orçamento enviado",
                    ));
                }
                bid
            }
            None => {
                let drafts = self.list_budgets(BudgetFilter {
                    patient_id: Some(entry.patient_id.to_string()),
                    status: Some("RASCUNHO".to_string()),
                })?;
                match drafts.first() {
                    Some(b) => parse_uuid(&b.id, "Orçamento")?,
                    None => {
                        let created = self.save_budget(BudgetInput {
                            id: None,
                            patient_id: entry.patient_id.to_string(),
                            dentist_id: dentist_id.to_string(),
                            title: "Orçamento — achados do odontograma".to_string(),
                            notes: String::new(),
                            valid_until: String::new(),
                            global_discount_type: None,
                            global_discount_value: 0,
                        })?;
                        created_budget = true;
                        parse_uuid(&created.id, "Orçamento")?
                    }
                }
            }
        };

        let mut budget = self.get_budget(&budget_id.to_string())?;
        let requested_plan = match input.plan_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let pid = parse_uuid(raw, "Plano")?;
                let found = budget
                    .plans
                    .iter()
                    .find(|p| p.id == pid.to_string())
                    .ok_or_else(|| AppError::validation("Plano não pertence ao orçamento informado"))?;
                found.id.clone()
            }
            None => {
                if let Some(p) = budget.plans.iter().find(|p| p.is_selected).or_else(|| budget.plans.first()) {
                    p.id.clone()
                } else {
                    budget = self.save_budget_plan(BudgetPlanInput {
                        id: None,
                        budget_id: budget_id.to_string(),
                        name: "Plano principal".to_string(),
                        discount_type: None,
                        discount_value: 0,
                        installment_count: 1,
                    })?;
                    budget
                        .plans
                        .first()
                        .map(|p| p.id.clone())
                        .ok_or_else(|| AppError::internal("Falha ao criar o plano do orçamento"))?
                }
            }
        };

        let procedure_id_str = procedure_id.to_string();
        let entry_id_str = entry_id.to_string();
        let duplicate = budget.plans.iter().any(|plan| {
            plan.items.iter().any(|item| {
                item.procedure_id.as_deref() == Some(procedure_id_str.as_str())
                    && item.odontogram_entry_id.as_deref() == Some(entry_id_str.as_str())
            })
        });
        if duplicate {
            return Err(AppError::conflict(
                "Este achado já foi adicionado ao orçamento para o procedimento selecionado",
            ));
        }
        let before_ids: Vec<String> = budget
            .plans
            .iter()
            .flat_map(|p| p.items.iter().map(|i| i.id.clone()))
            .collect();

        let updated = self.save_budget_item(BudgetItemInput {
            id: None,
            plan_id: requested_plan.clone(),
            procedure_id: procedure_id_str.clone(),
            dentist_id: Some(dentist_id.to_string()),
            unit_price_cents: input.unit_price_cents,
            discount_cents: 0,
            tooth_code: tooth.to_string(),
            surfaces: surfaces.clone(),
            notes: notes.unwrap_or_default(),
        })?;
        let new_item_id = updated
            .plans
            .iter()
            .flat_map(|p| p.items.iter())
            .find(|i| !before_ids.contains(&i.id))
            .map(|i| i.id.clone())
            .ok_or_else(|| AppError::internal("Falha ao localizar o item criado no orçamento"))?;
        let new_item_uuid = parse_uuid(&new_item_id, "Item do orçamento")?;
        self.storage
            .link_budget_item_odontogram(new_item_uuid, entry_id)?;

        let event = BudgetEventRecord {
            id: Uuid::new_v4(),
            budget_id,
            action: "ODONTOGRAM_LINKED".into(),
            summary: format!(
                "Achado do odontograma (dente {tooth}) adicionado ao orçamento {}",
                updated.code
            ),
            user_id: Some(actor.id),
            user_name: Some(actor.display_name.clone()),
            created_at: now,
        };
        self.storage.insert_budget_event(&event)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "budget",
            Some(budget_id.to_string()),
            format!(
                "Item do orçamento {} criado a partir do achado do odontograma (dente {tooth})",
                updated.code
            ),
        );
        audit.after_json = Some(
            json!({
                "budget_id": budget_id.to_string(),
                "plan_id": requested_plan,
                "item_id": new_item_id,
                "odontogram_entry_id": entry_id_str,
                "procedure_id": procedure_id_str,
                "tooth_code": tooth.to_string(),
                "surfaces": surfaces,
                "created_budget": created_budget,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.get_budget(&budget_id.to_string())
    }

    /// Pacientes com retenção e capacidade civil (FAQ 26/40; Lei 13.787/2018; Parecer 125/92).
    pub fn patient_retention(&self, patient_id: &str) -> AppResult<PatientRetentionDto> {
        self.require_permission(Permission::PatientsViewClinical)?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(pid)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        let birth = parse_birth_date(&patient.data_nascimento);
        let today = today_display();
        let age = birth.map(|b| age_on(b, today) as i64);
        let capacity = cfo::civil_capacity(birth, today);
        let policy = cfo::signature_policy(capacity);
        let last = self.storage.latest_patient_record_at(pid)?;
        let last_date = last.map(|dt| odontoclinic_shared::time::to_display_tz(dt).date_naive());
        let retention_reference = last_date.unwrap_or_else(|| odontoclinic_shared::time::to_display_tz(patient.created_at).date_naive());
        let until = cfo::minimum_retention_until(retention_reference, birth);
        let policy_dto = SignaturePolicyDto {
            capacity: cfo::capacity_code(capacity).to_string(),
            patient_may_sign: policy.patient_may_sign,
            responsible_required: policy.responsible_required,
            responsible_corroborates: policy.responsible_corroborates,
            a_rogo_allowed: policy.a_rogo_allowed,
            warning: policy.warning.to_string(),
        };
        Ok(PatientRetentionDto {
            patient_id: pid.to_string(),
            patient_name: patient.display_name().to_string(),
            birth_date: patient.data_nascimento.clone(),
            age_years: age,
            is_minor: age.map(|a| a < 18).unwrap_or(false),
            signature_policy: policy_dto,
            last_record_at: last.map(to_iso_utc),
            minimum_retention_until: Some(until.format("%Y-%m-%d").to_string()),
            recommendation: "Guarda vitalícia recomendada pelo Manual CFO, mesmo após o prazo mínimo legal.".to_string(),
            legal_basis: "Lei 13.787/2018 (mínimo 20 anos) e Parecer CFO 125/92 (menores: mínimo 10 anos após completar 18 anos).".to_string(),
            notes: "O prontuário é único e indivisível; registros não podem ser apagados ou ocultados (FAQ 08).".to_string(),
        })
    }
}

fn link_to_dto(l: OdontogramLinkRow) -> OdontogramBudgetLinkDto {
    OdontogramBudgetLinkDto {
        item_id: l.item_id.to_string(),
        budget_id: l.budget_id.to_string(),
        budget_code: l.budget_code,
        budget_title: l.budget_title,
        plan_name: l.plan_name,
        procedure_name: l.procedure_name,
        tooth_code: l.tooth_code,
        surface: l.surface,
        approval_status: l.approval_status,
        execution_status: l.execution_status,
    }
}
