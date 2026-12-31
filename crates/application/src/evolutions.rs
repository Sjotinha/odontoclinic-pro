//! Casos de uso da evolução clínica (Fase 8 / FAQ 08): registros imediatamente imutáveis,
//! correções somente por adendo/retificação com motivo, data, autor e trilha de auditoria.
//! Ao registrar a evolução, achados PLANEJADOS vinculados passam a EXECUTADOS (sem tocar o inicial).

use crate::clinico_util::{opt_text, opt_uuid, parse_uuid, required_text};
use crate::core::AppCore;
use crate::odontogram::{parse_birth_date, MAX_ODONTOGRAM_REASON};
use crate::ports::{EvolutionRecord, OdontogramEntryRecord, UserRecord};
use chrono::{DateTime, Utc};
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::cfo;
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::{to_iso_utc, today_display};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const MAX_PROCEDURES: usize = 2000;
const MAX_INTERCURRENCES: usize = 1000;
const MAX_GUIDANCE: usize = 2000;
const MAX_EXAMS: usize = 1000;
const MAX_ASSISTANT: usize = 120;

fn parse_evolution_materials(raw: Option<&str>) -> Vec<EvolutionMaterialDto> {
    raw.and_then(|json| serde_json::from_str::<Vec<EvolutionMaterialDto>>(json).ok())
        .unwrap_or_default()
}

/// Valida a lista estruturada de materiais e gera o resumo textual legado quando vazio.
fn normalize_evolution_materials(
    materials: Vec<EvolutionMaterialDto>,
    materials_used: Option<String>,
) -> AppResult<(Option<String>, Option<String>)> {
    if materials.len() > EVOLUTION_MATERIALS_STRUCTURED_MAX {
        return Err(AppError::validation(format!(
            "Informe no máximo {} materiais utilizados",
            EVOLUTION_MATERIALS_STRUCTURED_MAX
        )));
    }
    if materials.is_empty() {
        return Ok((materials_used, None));
    }
    let mut clean: Vec<EvolutionMaterialDto> = Vec::with_capacity(materials.len());
    for (idx, item) in materials.into_iter().enumerate() {
        let name = item.name.trim();
        if name.is_empty() {
            return Err(AppError::validation(format!(
                "Informe o nome do material {}",
                idx + 1
            )));
        }
        if name.chars().count() > EVOLUTION_MATERIAL_NAME_MAX {
            return Err(AppError::validation(format!(
                "Nome do material {} excede {} caracteres",
                idx + 1,
                EVOLUTION_MATERIAL_NAME_MAX
            )));
        }
        if !(1..=99_999).contains(&item.quantity) {
            return Err(AppError::validation(format!(
                "Quantidade do material '{}' deve ser um inteiro entre 1 e 99999",
                name
            )));
        }
        let unit = item.unit.trim();
        if unit.chars().count() > EVOLUTION_MATERIAL_UNIT_MAX {
            return Err(AppError::validation(format!(
                "Unidade do material '{}' excede {} caracteres",
                name, EVOLUTION_MATERIAL_UNIT_MAX
            )));
        }
        let notes = item.notes.trim();
        if notes.chars().count() > EVOLUTION_MATERIAL_NOTES_MAX {
            return Err(AppError::validation(format!(
                "Observações do material '{}' excedem {} caracteres",
                name, EVOLUTION_MATERIAL_NOTES_MAX
            )));
        }
        clean.push(EvolutionMaterialDto {
            name: name.to_string(),
            quantity: item.quantity,
            unit: if unit.is_empty() { "un".to_string() } else { unit.to_string() },
            notes: notes.to_string(),
        });
    }
    let summary = clean
        .iter()
        .map(|m| {
            let mut line = format!("{} — {} {}", m.name, m.quantity, m.unit);
            if !m.notes.is_empty() {
                line.push_str(&format!(" ({})", m.notes));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("; ");
    // Mantém `materials_used` legível para consumidores antigos (PDF, busca) e o
    // complemento em texto livre, quando houver, sem duplicar o resumo.
    let combined = match materials_used {
        Some(text) if !text.is_empty() && text != summary => format!("{summary}; {text}"),
        _ => summary,
    };
    let json = serde_json::to_string(&clean)?;
    Ok((Some(combined), Some(json)))
}

fn evolution_to_dto(
    r: EvolutionRecord,
    can_manage: bool,
    addendums: Vec<EvolutionDto>,
) -> EvolutionDto {
    let is_addendum = r.parent_evolution_id.is_some();
    let is_retification = is_addendum && r.description.starts_with("RETIFICAÇÃO");
    let created_by_name = if r.created_by_name.trim().is_empty() {
        None
    } else {
        Some(r.created_by_name)
    };
    EvolutionDto {
        id: r.id.to_string(),
        patient_id: r.patient_id.to_string(),
        dentist_id: r.dentist_id.to_string(),
        dentist_name: r.dentist_name,
        appointment_id: r.appointment_id.map(|u| u.to_string()),
        tooth_scope: r.tooth_scope,
        description: r.description,
        materials_used: r.materials_used,
        materials: parse_evolution_materials(r.materials_json.as_deref()),
        parent_evolution_id: r.parent_evolution_id.map(|u| u.to_string()),
        locked_after_at: to_iso_utc(r.locked_after_at),
        is_locked: true,
        can_edit: false,
        can_add_addendum: can_manage && !is_addendum,
        created_by_name,
        created_at: to_iso_utc(r.created_at),
        updated_at: to_iso_utc(r.updated_at),
        addendums,
        tooth_region: r.tooth_region,
        procedures_performed: r.procedures_performed,
        intercurrences: r.intercurrences,
        guidance: r.guidance,
        exams_requested: r.exams_requested,
        justified_absence: r.justified_absence,
        unjustified_absence: r.unjustified_absence,
        patient_signature_mode: r.patient_signature_mode,
        patient_signer_type: r.patient_signer_type,
        has_patient_signature: r.patient_signature_data.is_some(),
        assistant_visto: r.assistant_visto,
        retification_reason: r.retification_reason,
        is_retification,
    }
}

fn normalize_patient_signature_mode(raw: &str) -> AppResult<String> {
    let v = raw.trim().to_uppercase();
    if v.is_empty() {
        return Ok("NONE".to_string());
    }
    if !["NONE", "PAPER", "SCREEN"].contains(&v.as_str()) {
        return Err(AppError::validation(
            "Modo de assinatura do paciente inválido (use NONE, PAPER ou SCREEN)",
        ));
    }
    Ok(v)
}

fn normalize_signer_type(raw: &str) -> AppResult<String> {
    let v = raw.trim().to_uppercase();
    if v.is_empty() {
        return Ok("PATIENT".to_string());
    }
    if !SIGNER_TYPES.contains(&v.as_str()) {
        return Err(AppError::validation(
            "Tipo de signatário inválido (PATIENT, RESPONSIBLE, PATIENT_RESPONSIBLE ou A_ROGO)",
        ));
    }
    Ok(v)
}

fn validate_png_data_url(raw: &str, label: &str) -> AppResult<String> {
    let data = raw.trim();
    if data.is_empty() || !data.starts_with("data:image/png;base64,") || data.len() > ANAMNESIS_SIGNATURE_MAX_CHARS {
        return Err(AppError::validation(format!(
            "{label} deve ser uma imagem PNG em data URL dentro do limite"
        )));
    }
    Ok(data.to_string())
}

#[allow(clippy::too_many_arguments)]
fn build_record(
    actor: &UserRecord,
    patient_id: Uuid,
    dentist_id: Uuid,
    dentist_name: Option<String>,
    appointment_id: Option<Uuid>,
    tooth_scope: Option<String>,
    description: String,
    materials_used: Option<String>,
    parent_evolution_id: Option<Uuid>,
    now: DateTime<Utc>,
    extras: EvolutionExtras,
) -> EvolutionRecord {
    EvolutionRecord {
        id: Uuid::new_v4(),
        patient_id,
        dentist_id,
        dentist_name,
        appointment_id,
        tooth_scope,
        description,
        materials_used,
        materials_json: extras.materials_json,
        parent_evolution_id,
        locked_after_at: now,
        created_by: Some(actor.id),
        created_by_name: actor.display_name.clone(),
        created_at: now,
        updated_at: now,
        tooth_region: extras.tooth_region,
        procedures_performed: extras.procedures_performed,
        intercurrences: extras.intercurrences,
        guidance: extras.guidance,
        exams_requested: extras.exams_requested,
        justified_absence: extras.justified_absence,
        unjustified_absence: extras.unjustified_absence,
        patient_signature_mode: extras.patient_signature_mode,
        patient_signature_data: extras.patient_signature_data,
        patient_signer_type: extras.patient_signer_type,
        assistant_visto: extras.assistant_visto,
        retification_reason: extras.retification_reason,
    }
}

struct EvolutionExtras {
    materials_json: Option<String>,
    tooth_region: Option<String>,
    procedures_performed: Option<String>,
    intercurrences: Option<String>,
    guidance: Option<String>,
    exams_requested: Option<String>,
    justified_absence: bool,
    unjustified_absence: bool,
    patient_signature_mode: String,
    patient_signature_data: Option<String>,
    patient_signer_type: String,
    assistant_visto: Option<String>,
    retification_reason: Option<String>,
}

impl AppCore {
    fn list_evolution_dtos(&self, actor: &UserRecord, patient_id: Uuid) -> AppResult<Vec<EvolutionDto>> {
        let records = self.storage.list_evolutions_by_patient(patient_id)?;
        let can_manage = actor.role.can(Permission::EvolutionsManage);
        let mut roots: Vec<EvolutionRecord> = Vec::new();
        let mut children: HashMap<Uuid, Vec<EvolutionRecord>> = HashMap::new();
        for r in records {
            match r.parent_evolution_id {
                Some(parent) => children.entry(parent).or_default().push(r),
                None => roots.push(r),
            }
        }
        for list in children.values_mut() {
            list.reverse();
        }
        let mut out = Vec::with_capacity(roots.len());
        for root in roots {
            let add_models = children.remove(&root.id).unwrap_or_default();
            let addendums = add_models
                .into_iter()
                .map(|a| evolution_to_dto(a, can_manage, Vec::new()))
                .collect();
            out.push(evolution_to_dto(root, can_manage, addendums));
        }
        Ok(out)
    }

    fn evolution_root_dto(&self, actor: &UserRecord, root_id: Uuid) -> AppResult<EvolutionDto> {
        let root = self
            .storage
            .find_evolution_by_id(root_id)?
            .ok_or_else(|| AppError::not_found("Evolução clínica não encontrada"))?;
        let all = self.list_evolution_dtos(actor, root.patient_id)?;
        all.into_iter()
            .find(|d| d.id == root_id.to_string())
            .ok_or_else(|| AppError::internal("Falha ao recarregar a evolução clínica"))
    }

    pub fn list_evolutions(&self, patient_id: &str) -> AppResult<Vec<EvolutionDto>> {
        let actor = self.require_permission(Permission::EvolutionsView)?;
        let pid = parse_uuid(patient_id, "Paciente")?;
        if self.storage.find_patient_by_id(pid)?.is_none() {
            return Err(AppError::not_found("Paciente não encontrado"));
        }
        let list = self.list_evolution_dtos(&actor, pid)?;
        self.log_patient_access(&actor, pid, AuditAction::View, "Evoluções clínicas visualizadas")?;
        Ok(list)
    }

    pub fn save_evolution(&self, input: EvolutionInput) -> AppResult<EvolutionDto> {
        let actor = self.require_permission(Permission::EvolutionsManage)?;
        let now = self.now();
        let patient_id = parse_uuid(&input.patient_id, "Paciente")?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber novos registros de evolução",
            ));
        }
        let dentist_id = if !input.dentist_id.trim().is_empty() {
            parse_uuid(&input.dentist_id, "Dentista")?
        } else if let Some(d) = actor.dentist_id {
            d
        } else {
            return Err(AppError::validation("Informe o dentista responsável"));
        };
        let dentist = self
            .storage
            .find_dentist_by_id(dentist_id)?
            .ok_or_else(|| AppError::not_found("Dentista não encontrado"))?;
        if !dentist.active {
            return Err(AppError::validation("Dentista inativo"));
        }
        let appointment_id = opt_uuid(&input.appointment_id, "Agendamento")?;
        if let Some(aid) = appointment_id {
            let appt = self
                .storage
                .find_appointment_detail_by_id(aid)?
                .ok_or_else(|| AppError::not_found("Agendamento não encontrado"))?;
            if appt.record.patient_id != patient_id {
                return Err(AppError::validation("Agendamento não pertence ao paciente"));
            }
        }
        let tooth_scope = opt_text(&input.tooth_scope, "Localização/dentes", EVOLUTION_TOOTH_SCOPE_MAX)?;
        let description = required_text(&input.description, "Descrição da evolução", EVOLUTION_DESCRIPTION_MAX)?;
        let materials_used = opt_text(&input.materials_used, "Materiais utilizados", EVOLUTION_MATERIALS_MAX)?;
        let (materials_used, materials_json) =
            normalize_evolution_materials(input.materials, materials_used)?;
        let tooth_region = opt_text(&input.tooth_region, "Região/dentes", EVOLUTION_TOOTH_SCOPE_MAX)?;
        let procedures_performed = opt_text(&input.procedures_performed, "Procedimentos realizados", MAX_PROCEDURES)?;
        let intercurrences = opt_text(&input.intercurrences, "Intercorrências", MAX_INTERCURRENCES)?;
        let guidance = opt_text(&input.guidance, "Orientações", MAX_GUIDANCE)?;
        let exams_requested = opt_text(&input.exams_requested, "Exames solicitados", MAX_EXAMS)?;
        if input.justified_absence && input.unjustified_absence {
            return Err(AppError::validation(
                "A falta não pode ser marcada como justificada e injustificada ao mesmo tempo",
            ));
        }
        let patient_signature_mode = normalize_patient_signature_mode(&input.patient_signature_mode)?;
        let patient_signature_data = if patient_signature_mode == "SCREEN" {
            Some(validate_png_data_url(&input.patient_signature_data, "Assinatura do paciente")?)
        } else {
            None
        };
        let patient_signer_type = normalize_signer_type(&input.patient_signer_type)?;
        let assistant_visto = opt_text(&input.assistant_visto, "Visto do assistente", MAX_ASSISTANT)?;
        if patient_signature_mode != "NONE" {
            let capacity = cfo::civil_capacity(parse_birth_date(&patient.data_nascimento), today_display());
            match cfo::capacity_code(capacity) {
                "UNDER_16" if patient_signer_type != "RESPONSIBLE" => {
                    return Err(AppError::validation(
                        "Paciente menor de 16 anos: a assinatura da evolução deve ser do Responsável Legal",
                    ));
                }
                "BETWEEN_16_18" if patient_signer_type != "PATIENT_RESPONSIBLE" => {
                    return Err(AppError::validation(
                        "Paciente entre 16 e 18 anos incompletos: assinatura do paciente corroborada pelo Responsável Legal",
                    ));
                }
                _ if patient_signer_type != "PATIENT" && patient_signer_type != "A_ROGO" => {
                    return Err(AppError::validation(
                        "Paciente maior de 18 anos (ou capacidade não informada): assinatura do paciente ou a rogo",
                    ));
                }
                _ => {}
            }
            if patient_signer_type == "A_ROGO" && assistant_visto.is_none() {
                return Err(AppError::validation(
                    "Assinatura a rogo exige testemunha (informe o visto do assistente/testemunha)",
                ));
            }
        }

        // Valida os achados planejados antes de gravar qualquer coisa.
        let existing_odontogram = self.storage.list_odontogram_entries(patient_id)?;
        let already_executed: HashSet<String> = existing_odontogram
            .iter()
            .filter(|e| e.is_current && e.phase == "EXECUTED" && e.entry_kind == "BASE")
            .filter_map(|e| {
                serde_json::from_str::<serde_json::Value>(&e.metadata_json)
                    .ok()
                    .and_then(|m| {
                        m.get("executed_from_planned_entry_id")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                    })
            })
            .collect();
        let mut planned_entries: Vec<OdontogramEntryRecord> = Vec::new();
        let mut seen: HashSet<Uuid> = HashSet::new();
        for raw in &input.planned_odontogram_entry_ids {
            if raw.trim().is_empty() {
                continue;
            }
            let entry_id = parse_uuid(raw, "Registro planejado do odontograma")?;
            if !seen.insert(entry_id) {
                continue;
            }
            let entry = self
                .storage
                .find_odontogram_entry_by_id(entry_id)?
                .ok_or_else(|| AppError::not_found("Registro planejado do odontograma não encontrado"))?;
            if entry.patient_id != patient_id {
                return Err(AppError::validation("Registro planejado não pertence a este paciente"));
            }
            if entry.phase != "PLANNED" || !entry.is_current {
                return Err(AppError::validation(
                    "Somente achados PLANEJADOS vigentes podem ser marcados como executados na evolução",
                ));
            }
            if already_executed.contains(&entry.id.to_string()) {
                return Err(AppError::conflict(
                    "Este achado planejado já foi executado em outra evolução; registre um adendo se precisar complementar.",
                ));
            }
            planned_entries.push(entry);
        }

        let record = build_record(
            &actor,
            patient_id,
            dentist_id,
            Some(dentist.nome),
            appointment_id,
            tooth_scope,
            description,
            materials_used,
            None,
            now,
            EvolutionExtras {
                materials_json,
                tooth_region,
                procedures_performed,
                intercurrences,
                guidance,
                exams_requested,
                justified_absence: input.justified_absence,
                unjustified_absence: input.unjustified_absence,
                patient_signature_mode,
                patient_signature_data,
                patient_signer_type,
                assistant_visto,
                retification_reason: None,
            },
        );
        self.storage.insert_evolution(&record)?;

        // Copia achados planejados para a fase EXECUTADO (sem alterar o registro planejado/inicial).
        let mut executed_ids = Vec::new();
        for planned in &planned_entries {
            let executed = OdontogramEntryRecord {
                id: Uuid::new_v4(),
                patient_id: planned.patient_id,
                dentition: planned.dentition.clone(),
                scope: planned.scope.clone(),
                tooth_code: planned.tooth_code.clone(),
                region_code: planned.region_code.clone(),
                surface: planned.surface.clone(),
                condition: planned.condition.clone(),
                notes: planned.notes.clone(),
                source_budget_item_id: None,
                recorded_by: Some(actor.id),
                recorded_by_name: None,
                recorded_at: now,
                is_current: true,
                superseded_by_id: None,
                phase: "EXECUTED".to_string(),
                layer: planned.layer.clone(),
                target_part: planned.target_part.clone(),
                material: planned.material.clone(),
                implant_state: planned.implant_state.clone(),
                origin: "CLINIC".to_string(),
                metadata_json: json!({
                    "executed_from_planned_entry_id": planned.id.to_string(),
                    "evolution_id": record.id.to_string(),
                })
                .to_string(),
                source_evolution_id: Some(record.id),
                entry_kind: "BASE".to_string(),
                amends_entry_id: None,
                reason: None,
            };
            self.storage.insert_odontogram_entry_layered(&executed)?;
            executed_ids.push(executed.id.to_string());
        }

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "evolution",
            Some(record.id.to_string()),
            "Evolução clínica registrada (imutável; correções somente por adendo/retificação)",
        );
        audit.after_json = Some(
            json!({
                "patient_id": patient_id.to_string(),
                "dentist_id": dentist_id.to_string(),
                "appointment_id": appointment_id.map(|u| u.to_string()),
                "executed_odontogram_entries": executed_ids,
                "patient_signature_mode": record.patient_signature_mode,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        Ok(evolution_to_dto(
            record,
            actor.role.can(Permission::EvolutionsManage),
            Vec::new(),
        ))
    }

    /// FAQ 08: registros salvos não podem ser editados nem apagados. Use `retify_evolution`.
    pub fn update_evolution(&self, input: EvolutionUpdateInput) -> AppResult<EvolutionDto> {
        let _ = self.require_permission(Permission::EvolutionsManage)?;
        let _ = parse_uuid(&input.id, "Evolução")?;
        Err(AppError::conflict(
            "Registros de evolução são imutáveis (FAQ 08). Use a retificação/adendo com motivo, data e auditoria.",
        ))
    }

    pub fn add_evolution_addendum(&self, input: EvolutionAddendumInput) -> AppResult<EvolutionDto> {
        self.create_evolution_correction(input, false)
    }

    /// Retificação formal (FAQ 08): motivo obrigatório, registro original preservado.
    pub fn retify_evolution(&self, input: EvolutionAddendumInput) -> AppResult<EvolutionDto> {
        self.create_evolution_correction(input, true)
    }

    fn create_evolution_correction(
        &self,
        input: EvolutionAddendumInput,
        require_reason_copy: bool,
    ) -> AppResult<EvolutionDto> {
        let actor = self.require_permission(Permission::EvolutionsManage)?;
        let now = self.now();
        let parent_id = parse_uuid(&input.evolution_id, "Evolução")?;
        let parent = self
            .storage
            .find_evolution_by_id(parent_id)?
            .ok_or_else(|| AppError::not_found("Evolução clínica não encontrada"))?;
        if parent.parent_evolution_id.is_some() {
            return Err(AppError::conflict(
                "Adendos não podem receber novos adendos; registre no item principal",
            ));
        }
        let parent_patient = self
            .storage
            .find_patient_by_id(parent.patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente não encontrado"))?;
        if !parent_patient.active {
            return Err(AppError::validation(
                "Paciente arquivado não pode receber adendos ou retificações de evolução",
            ));
        }
        let reason = required_text(&input.reason, "Motivo da retificação/adendo", MAX_ODONTOGRAM_REASON)?;
        let description = required_text(&input.description, "Descrição do adendo/retificação", EVOLUTION_DESCRIPTION_MAX)?;
        let materials_used = opt_text(&input.materials_used, "Materiais utilizados", EVOLUTION_MATERIALS_MAX)?;
        let (materials_used, materials_json) =
            normalize_evolution_materials(input.materials, materials_used)?;
        let tooth_region = opt_text(&input.tooth_region, "Região/dentes", EVOLUTION_TOOTH_SCOPE_MAX)?;
        let procedures_performed = opt_text(&input.procedures_performed, "Procedimentos realizados", MAX_PROCEDURES)?;
        let intercurrences = opt_text(&input.intercurrences, "Intercorrências", MAX_INTERCURRENCES)?;
        let guidance = opt_text(&input.guidance, "Orientações", MAX_GUIDANCE)?;
        let exams_requested = opt_text(&input.exams_requested, "Exames solicitados", MAX_EXAMS)?;

        let final_description = if require_reason_copy {
            format!("RETIFICAÇÃO ({reason}): {description}")
        } else {
            format!("ADENDO ({reason}): {description}")
        };
        let addendum = build_record(
            &actor,
            parent.patient_id,
            parent.dentist_id,
            parent.dentist_name.clone(),
            parent.appointment_id,
            parent.tooth_scope.clone(),
            final_description,
            materials_used,
            Some(parent.id),
            now,
            EvolutionExtras {
                materials_json,
                tooth_region,
                procedures_performed,
                intercurrences,
                guidance,
                exams_requested,
                justified_absence: false,
                unjustified_absence: false,
                patient_signature_mode: "NONE".to_string(),
                patient_signature_data: None,
                patient_signer_type: "PATIENT".to_string(),
                assistant_visto: None,
                retification_reason: Some(reason.clone()),
            },
        );
        self.storage.insert_evolution(&addendum)?;

        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "evolution_addendum",
            Some(addendum.id.to_string()),
            format!("Adendo/retificação de evolução registrado (motivo: {reason})"),
        );
        audit.after_json = Some(
            json!({
                "parent_evolution_id": parent.id.to_string(),
                "patient_id": parent.patient_id.to_string(),
                "retification_reason": reason,
                "retifies": require_reason_copy,
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;

        self.evolution_root_dto(&actor, parent.id)
    }
}
