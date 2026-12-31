//! PDF de orçamento / plano de tratamento (Lote 9) com arte temática, totais em centavos
//! e miniaturas odontológicas dos elementos envolvidos.

use crate::document_art::{pdf_artifact, ArtGenCtx};
use crate::documents::clinic_pdf_subtitle;
use crate::pdf::{PathCmd, PdfPathStyle, Rgb};
use crate::AppCore;
use odontoclinic_domain::role::Permission;
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_shared::dto::PdfArtifactDto;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::{format_brl, format_cpf};
use odontoclinic_shared::time::format_date_br;
use uuid::Uuid;

impl AppCore {
    pub fn generate_budget_pdf(&self, budget_id: &str) -> AppResult<PdfArtifactDto> {
        let actor = self.require_permission(Permission::BudgetsView)?;
        let budget = self.get_budget(budget_id)?;
        let now = self.now();
        let patient_id = Uuid::parse_str(&budget.patient_id)
            .map_err(|_| AppError::internal("Paciente do orçamento inválido"))?;
        let patient = self
            .storage
            .find_patient_by_id(patient_id)?
            .ok_or_else(|| AppError::not_found("Paciente do orçamento não encontrado"))?;
        let dentist = Uuid::parse_str(&budget.dentist_id)
            .ok()
            .and_then(|id| self.storage.find_dentist_by_id(id).ok().flatten());
        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let clinic_cfo = self.load_clinic_cfo_dto();
        let art_ctx = ArtGenCtx {
            clinic: &clinic,
            clinic_cfo: clinic_cfo.as_ref(),
            dentist: dentist.as_ref(),
            patient: Some(&patient),
            now,
        };
        let title_hint = if budget.title.trim().is_empty() {
            "Orçamento e plano de tratamento"
        } else {
            budget.title.as_str()
        };
        let art = self.resolve_art_for("ORCAMENTO_PLANO", title_hint, &art_ctx)?;
        let doc_id = format!("ORC-{}", budget.code);
        let mut doc = self.themed_builder(
            &art,
            clinic_pdf_subtitle(&clinic),
            clinic.rodape_pdf.clone().unwrap_or_default(),
            format!("{} — {}", patient.display_name(), art.title),
            String::new(),
            "Orçamento válido conforme data indicada; valores expressos em reais.",
            false,
            Some(doc_id),
        );
        if !art.header_text.trim().is_empty() {
            doc.muted_line(&art.header_text, 8.6);
        }
        doc.title(&art.title);
        doc.muted_line(
            &format!(
                "Orçamento {} · Emitido em {} · Validade: {}",
                budget.code,
                format_date_br(now),
                budget
                    .valid_until
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "não informada".to_string())
            ),
            8.8,
        );
        doc.spacer(4.0);
        let card = vec![
            patient.display_name().to_string(),
            format!(
                "CPF: {} · Nascimento: {}",
                patient.cpf.as_deref().map(format_cpf).unwrap_or_default(),
                patient.data_nascimento.clone().unwrap_or_default()
            ),
            crate::documents::format_patient_address(&patient),
        ];
        doc.patient_card(Some("Paciente"), &card);
        if !art.intro_text.trim().is_empty() {
            doc.paragraph(&art.intro_text, 10.0, false);
            doc.spacer(4.0);
        }
        if let Some(notes) = budget.notes.clone().filter(|s| !s.trim().is_empty()) {
            doc.paragraph(&format!("Observações: {}", notes.trim()), 9.6, false);
            doc.spacer(4.0);
        }

        // Miniaturas odontológicas dos elementos citados nos itens.
        let mut teeth: Vec<String> = Vec::new();
        for plan in &budget.plans {
            for item in &plan.items {
                let mut codes: Vec<String> = Vec::new();
                if let Some(code) = item.tooth_code.clone().filter(|s| !s.trim().is_empty()) {
                    codes.push(code.trim().to_string());
                }
                if let Some(scope) = item.tooth_scope.clone() {
                    for part in scope.split([',', ';', ' ', '/']) {
                        let p = part.trim();
                        if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && !codes.contains(&p.to_string()) {
                            codes.push(p.to_string());
                        }
                    }
                }
                for code in codes {
                    if !teeth.contains(&code) && teeth.len() < 16 {
                        teeth.push(code);
                    }
                }
            }
        }
        if !teeth.is_empty() {
            doc.heading("Elementos dentários envolvidos", 10.0);
            self.draw_tooth_thumbnails(&mut doc, &teeth, art.theme.colors.primary.as_str(), art.theme.colors.tint.as_str(), art.theme.colors.border.as_str());
            doc.spacer(6.0);
        }

        for plan in &budget.plans {
            if budget.plans.len() > 1 || !plan.name.trim().is_empty() {
                doc.heading(
                    &format!(
                        "Plano: {}{}",
                        if plan.name.trim().is_empty() { "Plano de tratamento" } else { plan.name.trim() },
                        if plan.is_selected { " (selecionado)" } else { "" }
                    ),
                    10.5,
                );
            }
            for (idx, item) in plan.items.iter().enumerate() {
                let mut line = format!("{}. {} — {}", idx + 1, item.procedure_name, format_brl(item.net_cents));
                if let Some(code) = item.tooth_code.clone().filter(|s| !s.trim().is_empty()) {
                    line.push_str(&format!(" (dente {})", code.trim()));
                }
                if let Some(scope) = item.tooth_scope.clone().filter(|s| !s.trim().is_empty()) {
                    line.push_str(&format!(" [{}]", scope.trim()));
                }
                doc.paragraph(&line, 9.8, false);
                if let Some(notes) = item.notes.clone().filter(|s| !s.trim().is_empty()) {
                    doc.muted_line(&format!("   {}", notes.trim()), 8.6);
                }
            }
            doc.spacer(3.0);
            doc.paragraph(&format!("Subtotal do plano: {}", format_brl(plan.subtotal_cents)), 9.8, false);
            if plan.discount_cents > 0 {
                doc.paragraph(&format!("Desconto do plano: -{}", format_brl(plan.discount_cents)), 9.4, false);
            }
            if plan.installment_count > 0 {
                doc.paragraph(
                    &format!(
                        "Parcelamento: {}x de {} (última parcela {})",
                        plan.installment_count,
                        format_brl(plan.installment_value_cents),
                        format_brl(plan.last_installment_cents)
                    ),
                    9.4,
                    false,
                );
            }
            doc.paragraph(&format!("Total do plano: {}", format_brl(plan.final_total_cents)), 10.2, true);
            doc.spacer(6.0);
        }
        if budget.global_discount_value > 0 {
            doc.paragraph(
                &format!(
                    "Desconto global: {}",
                    format_brl(budget.global_discount_value)
                ),
                9.6,
                false,
            );
        }
        if budget.approved_total_cents > 0 {
            doc.paragraph(
                &format!("Total aprovado pelo paciente: {}", format_brl(budget.approved_total_cents)),
                10.4,
                true,
            );
        }
        if !art.closing_text.trim().is_empty() {
            doc.paragraph(&art.closing_text, 9.6, false);
        }
        doc.spacer(10.0);
        doc.paragraph(
            "Declaro que recebi e compreendi as condições, os valores e os itens deste orçamento.",
            9.6,
            false,
        );
        doc.spacer(8.0);
        doc.paragraph("Paciente/responsável: ______________________________     Data: ____/____/______", 9.6, false);
        doc.spacer(10.0);
        let signer = crate::pdf::PdfSigner {
            name: dentist.as_ref().map(|d| d.nome.clone()).unwrap_or_default(),
            cro: dentist
                .as_ref()
                .map(crate::documents::cro_label)
                .unwrap_or_default(),
            mode: "PAPER".to_string(),
            signed_at: String::new(),
            signature: None,
        };
        if !signer.name.trim().is_empty() {
            doc.signature(&signer);
        }
        let pdf_bytes = doc.finish();
        let file_name = format!(
            "orcamento-{}-{}.pdf",
            budget.code.to_lowercase().replace(['/', '\\', ' '], "-"),
            patient.id
        );
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "budget",
            Some(budget.id.clone()),
            format!("PDF do orçamento {} gerado", budget.code),
        );
        self.storage.append_audit(&audit)?;
        Ok(pdf_artifact(file_name, &pdf_bytes))
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tooth_thumbnails(
        &self,
        doc: &mut crate::pdf::PdfBuilder,
        teeth: &[String],
        primary_hex: &str,
        tint_hex: &str,
        border_hex: &str,
    ) {
        let primary: Rgb = crate::pdf::hex_to_rgb(primary_hex, [15, 82, 87]);
        let tint: Rgb = crate::pdf::hex_to_rgb(tint_hex, [243, 248, 248]);
        let border: Rgb = crate::pdf::hex_to_rgb(border_hex, [213, 226, 226]);
        let left = doc.content_left();
        let width = doc.content_width();
        let cols = 8usize;
        let cell_w = (width / cols as f32).min(58.0);
        let cell_h = 52.0_f32;
        let per_row = (width / cell_w).floor().max(1.0) as usize;
        let rows = teeth.len().div_ceil(per_row);
        doc.ensure_space(rows as f32 * cell_h + 6.0);
        let top = doc.current_y();
        for (i, tooth) in teeth.iter().enumerate() {
            let row = i / per_row;
            let col = i % per_row;
            let x = left + col as f32 * cell_w;
            let y = top + row as f32 * cell_h;
            // Cartão do dente
            doc.draw_rect(x + 2.0, y, cell_w - 4.0, cell_h - 6.0, Some(tint), Some(border), 0.6);
            // Coroa estilizada (vetorial)
            let cx = x + cell_w / 2.0;
            let cy = y + 15.0;
            let s = 9.0_f32;
            let crown = vec![
                PathCmd::Move(cx - s, cy - s * 0.6),
                PathCmd::Curve(cx - s * 0.4, cy - s * 1.15, cx - s * 0.1, cy - s * 0.3, cx, cy - s * 0.35),
                PathCmd::Curve(cx + s * 0.1, cy - s * 0.3, cx + s * 0.4, cy - s * 1.15, cx + s, cy - s * 0.6),
                PathCmd::Curve(cx + s * 1.05, cy + s * 0.25, cx + s * 0.35, cy + s * 0.9, cx, cy + s * 0.95),
                PathCmd::Curve(cx - s * 0.35, cy + s * 0.9, cx - s * 1.05, cy + s * 0.25, cx - s, cy - s * 0.6),
                PathCmd::Close,
            ];
            let style = PdfPathStyle { fill_opacity: 0.18, stroke_opacity: 1.0, ..Default::default() };
            doc.draw_path_styled(&crown, Some(primary), Some(primary), 0.9, &style);
            // Número do dente (ISO/notação clínica informada)
            let label = tooth.chars().take(4).collect::<String>();
            let tw = crate::pdf::measure_text(&label, 8.0, true);
            doc.draw_text(cx - tw / 2.0, y + cell_h - 20.0, 8.0, true, [30, 41, 59], &label);
        }
        doc.spacer(rows as f32 * cell_h + 2.0);
    }
}
