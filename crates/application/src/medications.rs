//! Catálogo local de medicamentos para receituário (busca, CRUD e auditoria).

use crate::clinico_util::{opt_text, parse_uuid, required_text};
use crate::core::AppCore;
use crate::ports::MedicationRecord;
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::dto::{MedicationDto, MedicationFilter, MedicationInput};
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::to_iso_utc;
use uuid::Uuid;

fn medication_to_dto(m: MedicationRecord) -> MedicationDto {
    MedicationDto {
        id: m.id.to_string(),
        name: m.name,
        active_ingredient: m.active_ingredient,
        presentation: m.presentation,
        concentration: m.concentration,
        pharmaceutical_form: m.pharmaceutical_form,
        recipe_extenso: m.recipe_extenso,
        notes: m.notes,
        active: m.active,
        created_at: to_iso_utc(m.created_at),
        updated_at: to_iso_utc(m.updated_at),
    }
}

fn fold(raw: &str) -> String {
    raw.trim().to_lowercase()
}

impl AppCore {
    pub fn list_medications(&self, filter: MedicationFilter) -> AppResult<Vec<MedicationDto>> {
        self.require_any_permission(&[
            Permission::MedicationsView,
            Permission::MedicationsManage,
            Permission::DocumentsIssue,
        ])?;
        let rows = self.storage.list_medications(filter.include_inactive)?;
        let q = fold(&filter.query);
        let out = rows
            .into_iter()
            .filter(|m| {
                if q.is_empty() {
                    return true;
                }
                let haystack = format!(
                    "{} {} {} {} {}",
                    m.name, m.active_ingredient, m.concentration, m.presentation, m.recipe_extenso
                )
                .to_lowercase();
                haystack.contains(&q)
            })
            .map(medication_to_dto)
            .collect();
        Ok(out)
    }

    pub fn save_medication(&self, input: MedicationInput) -> AppResult<MedicationDto> {
        let actor = self.require_permission(Permission::MedicationsManage)?;
        let name = required_text(&input.name, "Nome do medicamento", 160)?;
        let active_ingredient = opt_text(&input.active_ingredient, "Princípio ativo", 160)?;
        let presentation = opt_text(&input.presentation, "Apresentação", 120)?;
        let concentration = opt_text(&input.concentration, "Concentração", 120)?;
        let pharmaceutical_form = opt_text(&input.pharmaceutical_form, "Forma farmacêutica", 120)?;
        let recipe_extenso = opt_text(&input.recipe_extenso, "Texto para receita (extenso)", 2000)?;
        let notes = opt_text(&input.notes, "Observações", 1000)?;

        let id = match input.id.as_deref().filter(|s| !s.trim().is_empty()) {
            Some(raw) => parse_uuid(raw, "Medicamento")?,
            None => Uuid::new_v4(),
        };
        let existing = self.storage.find_medication_by_id(id)?;
        let now = self.now();
        let record = MedicationRecord {
            id,
            name: name.clone(),
            active_ingredient: active_ingredient.unwrap_or_default(),
            presentation: presentation.unwrap_or_default(),
            concentration: concentration.unwrap_or_default(),
            pharmaceutical_form: pharmaceutical_form.unwrap_or_default(),
            recipe_extenso: recipe_extenso.unwrap_or_default(),
            notes,
            active: input.active,
            created_at: existing.as_ref().map(|m| m.created_at).unwrap_or(now),
            updated_at: now,
        };
        if existing.is_none() {
            let duplicate = self
                .storage
                .list_medications(true)?
                .into_iter()
                .any(|m| fold(&m.name) == fold(&name));
            if duplicate {
                return Err(AppError::conflict("Já existe um medicamento com este nome no catálogo"));
            }
            self.storage.insert_medication(&record)?;
        } else {
            self.storage.update_medication(&record)?;
        }
        let action = if existing.is_some() { AuditAction::Update } else { AuditAction::Create };
        let audit = self.make_audit(
            Some(&actor),
            action,
            "medication",
            Some(id.to_string()),
            format!(
                "Medicamento {}: {}",
                if existing.is_some() { "atualizado" } else { "cadastrado" },
                name
            ),
        );
        self.storage.append_audit(&audit)?;
        self.storage
            .find_medication_by_id(id)?
            .map(medication_to_dto)
            .ok_or_else(|| AppError::internal("Falha ao recarregar o medicamento"))
    }
}
