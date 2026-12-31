//! Serviço de artes/papelarias de PDF (Lote 9): tema global, sobrescritas por tipo de
//! documento, upload seguro de logo, resolução com travas legais, snapshot imutável e
//! geração de PDF de teste do estúdio.

use crate::documents::{cro_label, date_extenso, format_clinic_address, format_patient_address};
use crate::pdf::{self, hex_to_rgb, PdfArtConfig, PdfBuilder, PdfFooter, PdfHeader, PdfImage, PdfSigner, Rgb};
use crate::ports::{
    BrandingAssetRecord, ClinicCfoRecord, ClinicRecord, DentistRecord, DocumentArtOverrideRecord,
    DocumentArtProfileRecord, PatientRecord,
};
use crate::AppCore;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::{DateTime, Utc};
use odontoclinic_shared::document_art::*;
use odontoclinic_shared::dto::{ClinicCfoDto, PdfArtifactDto};
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::format_cpf;
use odontoclinic_domain::audit::AuditAction;
use odontoclinic_domain::role::Permission;
use odontoclinic_shared::time::{format_date_br, to_iso_utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Forma persistida em `document_art_profiles.theme_json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct StoredArt {
    pub theme: ArtTheme,
    #[serde(default)]
    pub logo_asset_id: Option<String>,
    #[serde(default)]
    pub logo_alt_asset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportedOverride {
    doc_type: String,
    doc_override: DocumentArtOverride,
}

/// Contexto do gerador para resolver variáveis e dados de identificação da arte.
pub(crate) struct ArtGenCtx<'a> {
    pub clinic: &'a ClinicRecord,
    pub clinic_cfo: Option<&'a ClinicCfoDto>,
    pub dentist: Option<&'a DentistRecord>,
    pub patient: Option<&'a PatientRecord>,
    pub now: DateTime<Utc>,
}

#[derive(Clone)]
pub(crate) struct ResolvedArt {
    pub format: String,
    pub title: String,
    pub title_override: Option<String>,
    pub seal: String,
    pub theme: ArtTheme,
    pub accent: Option<Rgb>,
    pub clinic_name: String,
    pub issuer_lines: Vec<String>,
    pub contact_lines: Vec<String>,
    pub header_text: String,
    pub intro_text: String,
    pub closing_text: String,
    pub footer_text: String,
    pub legal_notice: String,
    pub contract_rubrics: bool,
    pub logo_image: Option<PdfImage>,
    pub watermark_image: Option<PdfImage>,
    pub logo_asset_sha256: Option<String>,
    pub snapshot_json: String,
}

impl ResolvedArt {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_pdf(
        &self,
        subtitle: String,
        note: String,
        rubrica: String,
        review_notice: String,
        extra_legal_notice: &str,
        contract_rubrics: bool,
        document_id: Option<String>,
    ) -> PdfBuilder {
        let mut legal_parts: Vec<String> = Vec::new();
        if !self.legal_notice.trim().is_empty() {
            legal_parts.push(self.legal_notice.trim().to_string());
        }
        if !extra_legal_notice.trim().is_empty() {
            legal_parts.push(extra_legal_notice.trim().to_string());
        }
        let accent = self
            .accent
            .or_else(|| Some(hex_to_rgb(&self.theme.colors.primary, [15, 82, 87])));
        let cfg = PdfArtConfig {
            art: self.theme.clone(),
            format: self.format.clone(),
            clinic_name: self.clinic_name.clone(),
            subtitle: subtitle.clone(),
            title: self.title.clone(),
            title_override: self.title_override.clone(),
            seal: self.seal.clone(),
            issuer_lines: self.issuer_lines.clone(),
            contact_lines: self.contact_lines.clone(),
            footer_text: self.footer_text.clone(),
            document_id,
            legal_notice: legal_parts.join(" · "),
            review_notice: review_notice.clone(),
            rubrica: rubrica.clone(),
            contract_rubrics: contract_rubrics || self.contract_rubrics,
            logo: self.logo_image.clone(),
            watermark_logo: self.watermark_image.clone(),
            accent,
        };
        let header = PdfHeader {
            clinic_name: self.clinic_name.clone(),
            subtitle: subtitle.clone(),
            accent: accent.unwrap_or([15, 82, 87]),
            title: self.title.clone(),
        };
        let footer = PdfFooter {
            note,
            review_notice,
            rubrica,
        };
        PdfBuilder::with_art(header, footer, cfg)
    }
}

pub(crate) fn art_doc_type_for_cfo_annex(annex_type: &str, prescription_type: &str) -> &'static str {
    match annex_type {
        "CONTRACT" => "CONTRATO",
        "TCLE" => "TCLE",
        "COMPLEMENTARY_EXAMS" | "IMAGING" | "REFERRAL" => "ENCAMINHAMENTOS",
        "CERTIFICATE" => "ATESTADOS_DECLARACOES",
        "PRESCRIPTION" => {
            if prescription_type.trim().eq_ignore_ascii_case("CONTROLE_ESPECIAL") {
                "NOTIFICACAO_B"
            } else {
                "RECEITA_SIMPLES"
            }
        }
        "DELIVERY_RECEIPT" => "RECIBOS_ENTREGA",
        "IMAGE_AUTHORIZATION" => "AUTORIZACAO_LGPD",
        _ => "ATESTADOS_DECLARACOES",
    }
}

pub(crate) fn art_doc_type_for_template(category: &str) -> &'static str {
    match category {
        "PRESCRIPTION" => "RECEITA_SIMPLES",
        "PRESCRIPTION_CONTROLLED" => "RECEITA_CONTROLE_ESPECIAL",
        "PRESCRIPTION_MAGISTRAL" => "RECEITA_MAGISTRAL",
        "CONSENT_GENERAL" | "CONSENT_SPECIFIC" => "TCLE",
        "CERTIFICATE" | "DECLARATION" | "POST_OP" => "ATESTADOS_DECLARACOES",
        "EXAM_ORDER" => "ENCAMINHAMENTOS",
        _ => "ATESTADOS_DECLARACOES",
    }
}

fn cfo_to_dto(r: ClinicCfoRecord) -> ClinicCfoDto {
    ClinicCfoDto {
        entity_type: if r.entity_type == "PF" { "PF".to_string() } else { "PJ".to_string() },
        professional_name: r.professional_name.unwrap_or_default(),
        professional_cro_numero: r.professional_cro_numero.unwrap_or_default(),
        professional_cro_uf: r.professional_cro_uf.unwrap_or_default(),
        epao_cro_registration: r.epao_cro_registration.unwrap_or_default(),
        cnes: r.cnes.unwrap_or_default(),
        rt_name: r.rt_name.unwrap_or_default(),
        rt_cro_numero: r.rt_cro_numero.unwrap_or_default(),
        rt_cro_uf: r.rt_cro_uf.unwrap_or_default(),
        extra: serde_json::from_str(&r.cfo_json).unwrap_or(serde_json::json!({})),
    }
}

impl AppCore {
    pub(crate) fn load_clinic_cfo_dto(&self) -> Option<ClinicCfoDto> {
        self.storage.load_clinic_cfo().ok().map(cfo_to_dto)
    }

    fn load_stored_art(&self) -> AppResult<(Option<DocumentArtProfileRecord>, StoredArt)> {
        match self.storage.load_active_art_profile()? {
            Some(record) => {
                let stored = serde_json::from_str::<StoredArt>(&record.theme_json).unwrap_or_default();
                Ok((Some(record), stored))
            }
            None => Ok((None, StoredArt::default())),
        }
    }

    fn all_overrides(&self) -> AppResult<Vec<(String, DocumentArtOverride)>> {
        let rows = self.storage.list_art_overrides()?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(mut ov) = serde_json::from_str::<DocumentArtOverride>(&row.override_json) {
                if ov.normalize_and_validate(&row.doc_type).is_ok() && !ov.is_empty() {
                    out.push((row.doc_type, ov));
                }
            }
        }
        Ok(out)
    }

    fn build_art_vars(ctx: &ArtGenCtx<'_>) -> BTreeMap<String, String> {
        let mut vars = BTreeMap::new();
        let empty = String::new();
        let patient = ctx.patient;
        vars.insert("paciente.nome".into(), patient.map(|p| p.display_name().to_string()).unwrap_or_default());
        vars.insert(
            "paciente.nome_social".into(),
            patient.and_then(|p| p.nome_social.clone()).unwrap_or_default(),
        );
        vars.insert(
            "paciente.cpf".into(),
            patient.and_then(|p| p.cpf.as_deref()).map(format_cpf).unwrap_or_default(),
        );
        vars.insert(
            "paciente.endereco".into(),
            patient.map(format_patient_address).unwrap_or_default(),
        );
        vars.insert(
            "dentista.nome".into(),
            ctx.dentist.map(|d| d.nome.clone()).unwrap_or_default(),
        );
        vars.insert(
            "dentista.cro_uf".into(),
            ctx.dentist.map(cro_label).unwrap_or_default(),
        );
        vars.insert("clinica.nome".into(), ctx.clinic.nome_fantasia.clone());
        let cfo = ctx.clinic_cfo;
        vars.insert(
            "clinica.epao".into(),
            cfo.map(|c| c.epao_cro_registration.clone()).unwrap_or_default(),
        );
        vars.insert(
            "clinica.cnpj".into(),
            ctx.clinic
                .cnpj_cpf
                .as_deref()
                .map(format_cnpj_cpf)
                .unwrap_or_default(),
        );
        vars.insert(
            "clinica.rt_nome".into(),
            cfo.map(|c| c.rt_name.clone()).unwrap_or_default(),
        );
        vars.insert(
            "clinica.rt_cro".into(),
            cfo.map(|c| {
                let n = c.rt_cro_numero.trim();
                let u = c.rt_cro_uf.trim();
                match (n.is_empty(), u.is_empty()) {
                    (false, false) => format!("CRO-{u} {n}"),
                    (false, true) => format!("CRO {n}"),
                    _ => String::new(),
                }
            })
            .unwrap_or_default(),
        );
        vars.insert(
            "clinica.telefone".into(),
            ctx.clinic
                .telefone
                .clone()
                .or_else(|| ctx.clinic.whatsapp.clone())
                .unwrap_or(empty.clone()),
        );
        vars.insert("data.extenso".into(), date_extenso(ctx.now));
        vars.insert("data.hoje".into(), format_date_br(ctx.now));
        vars
    }

    /// Resolve a arte efetiva (tema global + sobrescrita + travas legais + logo) para um tipo de documento.
    pub(crate) fn resolve_art_for(
        &self,
        doc_type: &str,
        title_hint: &str,
        ctx: &ArtGenCtx<'_>,
    ) -> AppResult<ResolvedArt> {
        if !ART_DOC_TYPES.contains(&doc_type) {
            return Err(AppError::validation("Tipo de documento de arte inválido"));
        }
        let (_profile, stored) = self.load_stored_art()?;
        let mut theme = stored.theme.clone();
        theme.normalize_and_validate()?;
        let overrides = self.all_overrides()?;
        let ov = overrides
            .iter()
            .find(|(dt, _)| dt == doc_type)
            .map(|(_, o)| o.clone())
            .unwrap_or_default();
        let vars = Self::build_art_vars(ctx);
        let resolve_opt = |text: &Option<String>| -> AppResult<String> {
            match text {
                Some(t) if !t.trim().is_empty() => resolve_art_template_text(t, &vars),
                _ => Ok(String::new()),
            }
        };
        // Aplica sobrescrita ao tema.
        if let Some(false) = ov.show_watermark {
            theme.watermark.show = false;
        }
        if let Some(true) = ov.show_watermark {
            theme.watermark.show = true;
        }
        if let Some(op) = ov.watermark_opacity {
            theme.watermark.opacity = op;
        }
        if let Some(c) = ov.show_curves {
            theme.header.curves = c;
        }
        if let Some(c) = ov.contact_in_header {
            theme.header.contact_in_header = c;
        }
        if let Some(c) = ov.contact_in_footer {
            theme.footer.show_contact = c;
        }
        if let Some(t) = &ov.seal_text {
            theme.seal_text = t.clone();
        }
        theme.normalize_and_validate()?;

        let default_format = art_doc_type_default_format(doc_type);
        let mut format = ov
            .page_format
            .clone()
            .unwrap_or_else(|| default_format.to_string());
        if !art_doc_type_formats(doc_type).contains(&format.as_str()) {
            format = default_format.to_string();
        }
        let (title, title_override) = {
            let custom = resolve_opt(&ov.custom_title)?;
            if custom.trim().is_empty() {
                // Títulos fixos de tipos legais não são alterados por engano pelo título do modelo.
                (title_hint.chars().take(120).collect::<String>(), None)
            } else {
                (custom.clone(), Some(custom))
            }
        };
        let mut seal = {
            let custom = resolve_opt(&ov.seal_text)?;
            if custom.trim().is_empty() {
                theme.seal_text.clone()
            } else {
                custom
            }
        };
        let header_text = resolve_opt(&ov.header_text)?;
        let intro_text = resolve_opt(&ov.intro_text)?;
        let closing_text = resolve_opt(&ov.closing_text)?;
        let override_footer = resolve_opt(&ov.footer_text)?;
        let mut footer_text = if override_footer.trim().is_empty() {
            resolve_art_template_text(&theme.footer.custom_text, &vars)?
        } else {
            override_footer
        };

        // ---- Travas legais não desabilitáveis ----
        let mut legal_locks: Vec<String> = Vec::new();
        let mut legal_notice = String::new();
        let mut accent: Option<Rgb> = None;
        let mut contract_rubrics = false;
        match doc_type {
            "NOTIFICACAO_B" => {
                // Notificação de Receita B é sempre azul e usa aviso do talonário SNCR.
                theme.colors.primary = "#1E3A8A".to_string();
                theme.colors.primary_light = "#2563EB".to_string();
                theme.colors.secondary = "#93C5FD".to_string();
                theme.colors.tint = "#EFF6FF".to_string();
                theme.colors.tint_strong = "#DBEAFE".to_string();
                theme.colors.border = "#BFDBFE".to_string();
                accent = Some([30, 58, 138]);
                format = "A4".to_string();
                seal = "NOTIFICAÇÃO DE RECEITA B".to_string();
                legal_notice = "Notificação de Receita B — talonário numerado SNCR (ANVISA); válida por 30 dias a contar da emissão. 1ª via - Retenção pela Farmácia · 2ª via Paciente.".to_string();
                legal_locks.push("Notificação B: paleta azul fixa e aviso do talonário SNCR".into());
                legal_locks.push("Notificação B: 1ª via - Retenção pela Farmácia / 2ª via Paciente".into());
            }
            "RECEITA_CONTROLE_ESPECIAL" => {
                legal_locks.push("Controle especial: 1ª via - Retenção pela Farmácia / 2ª via Paciente".into());
            }
            "RECEITA_MAGISTRAL" => {
                legal_locks.push("Receita magistral: vias Farmácia e Paciente".into());
            }
            "RECEITA_SIMPLES" => {
                legal_locks.push("Receita: identificação completa do paciente e endereço".into());
            }
            "CONTRATO" => {
                contract_rubrics = true;
                format = "A4".to_string();
                legal_locks.push("Contrato: rubricas do Contratante e da Contratada em todas as páginas".into());
            }
            "TCLE" => {
                format = "A4".to_string();
                legal_locks.push("TCLE: 9 itens informativos numerados".into());
            }
            "ATESTADOS_DECLARACOES" => {
                legal_locks.push("Atestados e declarações: finalidade expressa no corpo".into());
            }
            _ => {}
        }
        legal_locks.push("Identificação da clínica/RT/CRO e rodapé de conformidade".into());

        // ---- Logo e marca d'água ----
        let load_asset = |id: &Option<String>| -> AppResult<Option<(BrandingAssetRecord, PdfImage)>> {
            let Some(raw) = id else { return Ok(None) };
            let Ok(uuid) = Uuid::parse_str(raw.trim()) else { return Ok(None) };
            let Some(record) = self.storage.find_branding_asset_by_id(uuid)? else { return Ok(None) };
            let bytes = self.storage.read_branding_asset(&record.relative_path)?;
            let image = crate::logo::decode_stored_logo(&record.mime_type, &bytes)?;
            Ok(Some((record, image)))
        };
        let logo_loaded = if theme.header.show_logo { load_asset(&stored.logo_asset_id)? } else { None };
        let logo_image = logo_loaded.as_ref().map(|(_, img)| img.clone());
        let logo_snapshot = logo_loaded.as_ref().map(|(r, _)| ArtLogoSnapshot {
            asset_id: r.id.to_string(),
            sha256: r.sha256.clone(),
            relative_path: r.relative_path.clone(),
            mime_type: r.mime_type.clone(),
        });
        let logo_asset_sha256 = logo_snapshot.as_ref().map(|l| l.sha256.clone());
        let mut watermark_image: Option<PdfImage> = None;
        let mut watermark_snapshot: Option<ArtLogoSnapshot> = None;
        if theme.watermark.show && theme.watermark.style == "LOGO" {
            if let Some((rec, img)) = load_asset(&stored.logo_alt_asset_id)? {
                watermark_snapshot = Some(ArtLogoSnapshot {
                    asset_id: rec.id.to_string(),
                    sha256: rec.sha256.clone(),
                    relative_path: rec.relative_path.clone(),
                    mime_type: rec.mime_type.clone(),
                });
                watermark_image = Some(crate::logo::grayscale_image(&img));
            } else if let Some((rec, img)) = logo_loaded.as_ref() {
                watermark_snapshot = Some(ArtLogoSnapshot {
                    asset_id: rec.id.to_string(),
                    sha256: rec.sha256.clone(),
                    relative_path: rec.relative_path.clone(),
                    mime_type: rec.mime_type.clone(),
                });
                watermark_image = Some(crate::logo::grayscale_image(img));
            }
        }

        // ---- Identificação e contato ----
        let issuer_lines = build_issuer_lines(ctx);
        let mut contact_lines: Vec<String> = Vec::new();
        let address = format_clinic_address(ctx.clinic);
        if !address.trim().is_empty() {
            contact_lines.push(address.trim().to_string());
        }
        if let Some(t) = ctx.clinic.telefone.clone().or_else(|| ctx.clinic.whatsapp.clone()).filter(|s| !s.trim().is_empty()) {
            contact_lines.push(format!("Tel./WhatsApp: {}", t.trim()));
        }
        if let Some(e) = ctx.clinic.email.clone().filter(|s| !s.trim().is_empty()) {
            contact_lines.push(e.trim().to_string());
        }
        if let Some(s) = ctx.clinic.site.clone().filter(|s| !s.trim().is_empty()) {
            contact_lines.push(s.trim().to_string());
        }
        if let Some(i) = ctx.clinic.instagram.clone().filter(|s| !s.trim().is_empty()) {
            contact_lines.push(format!("Instagram: {}", i.trim()));
        }

        // Texto de rodapé livre e avisos de contato no cabeçalho.
        let _ = &mut footer_text;

        let snapshot = ArtThemeSnapshot {
            schema: ART_SCHEMA_VERSION,
            doc_type: doc_type.to_string(),
            format: format.clone(),
            title: title.clone(),
            seal: seal.clone(),
            theme: theme.clone(),
            logo: logo_snapshot,
            watermark_logo: watermark_snapshot,
            legal_locks: legal_locks.clone(),
            generated_at_utc: to_iso_utc(ctx.now),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        };
        let snapshot_json = serde_json::to_string(&snapshot)
            .map_err(|_| AppError::internal("Falha ao serializar o snapshot de arte"))?;

        Ok(ResolvedArt {
            format,
            title,
            title_override,
            seal,
            accent,
            clinic_name: ctx.clinic.nome_fantasia.clone(),
            issuer_lines,
            contact_lines,
            header_text,
            intro_text,
            closing_text,
            footer_text,
            legal_notice,
            contract_rubrics,
            logo_image,
            watermark_image,
            logo_asset_sha256,
            theme,
            snapshot_json,
        })
    }

    /// Cria o `PdfBuilder` já com a arte resolvida e os dados do gerador.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn themed_builder(
        &self,
        art: &ResolvedArt,
        subtitle: String,
        note: String,
        rubrica: String,
        review_notice: String,
        extra_legal_notice: &str,
        contract_rubrics: bool,
        document_id: Option<String>,
    ) -> PdfBuilder {
        art.build_pdf(
            subtitle,
            note,
            rubrica,
            review_notice,
            extra_legal_notice,
            contract_rubrics,
            document_id,
        )
    }

    // -----------------------------------------------------------------------
    // Estado / edição do estúdio de arte
    // -----------------------------------------------------------------------

    fn build_art_state(&self, can_manage: bool) -> AppResult<DocumentArtStateDto> {
        let (_profile, stored) = self.load_stored_art()?;
        let mut theme = stored.theme.clone();
        theme.normalize_and_validate()?;
        let overrides = self
            .all_overrides()?
            .into_iter()
            .map(|(doc_type, doc_override)| DocumentArtOverrideDto {
                doc_type: doc_type.clone(),
                label: art_doc_type_label(&doc_type).to_string(),
                doc_override,
            })
            .collect();
        let assets = self
            .storage
            .list_branding_assets()?
            .into_iter()
            .map(asset_to_dto)
            .collect();
        let doc_types = ART_DOC_TYPES
            .iter()
            .map(|dt| ArtDocTypeDto {
                doc_type: dt.to_string(),
                label: art_doc_type_label(dt).to_string(),
                description: art_doc_type_description(dt).to_string(),
                formats: art_doc_type_formats(dt).iter().map(|s| s.to_string()).collect(),
                default_format: art_doc_type_default_format(dt).to_string(),
            })
            .collect();
        let presets = ArtTheme::all_presets()
            .into_iter()
            .map(|theme| ArtPresetDto {
                id: theme.preset_id.clone(),
                name: theme.name.clone(),
                description: preset_description(&theme.preset_id).to_string(),
                theme,
            })
            .collect();
        let warnings = theme.warnings();
        Ok(DocumentArtStateDto {
            theme,
            presets,
            doc_types,
            overrides,
            assets,
            logo_asset_id: stored.logo_asset_id,
            logo_alt_asset_id: stored.logo_alt_asset_id,
            warnings,
            can_manage,
        })
    }

    pub fn document_art_state(&self) -> AppResult<DocumentArtStateDto> {
        let actor = self.require_any_permission(&[
            Permission::DocumentsView,
            Permission::DocumentsIssue,
            Permission::DocumentArtManage,
            Permission::DocumentTemplatesManage,
        ])?;
        let can_manage = actor.role.can(Permission::DocumentArtManage);
        self.build_art_state(can_manage)
    }

    pub fn save_document_art(&self, input: DocumentArtSaveInput) -> AppResult<DocumentArtStateDto> {
        let actor = self.require_permission(Permission::DocumentArtManage)?;
        let now = self.now();
        let mut theme = input.theme.clone();
        theme.normalize_and_validate()?;
        for (label, id) in [("Logo principal", &input.logo_asset_id), ("Logo alternativo", &input.logo_alt_asset_id)] {
            if let Some(raw) = id {
                let uuid = Uuid::parse_str(raw.trim())
                    .map_err(|_| AppError::validation(format!("{label}: identificador inválido")))?;
                if self.storage.find_branding_asset_by_id(uuid)?.is_none() {
                    return Err(AppError::validation(format!("{label}: asset não encontrado")));
                }
            }
        }
        let (existing, _) = self.load_stored_art()?;
        let profile_id = existing.as_ref().map(|p| p.id).unwrap_or_else(Uuid::new_v4);
        let created_at = existing.as_ref().map(|p| p.created_at).unwrap_or(now);
        let stored = StoredArt {
            theme: theme.clone(),
            logo_asset_id: input.logo_asset_id.clone().filter(|s| !s.trim().is_empty()),
            logo_alt_asset_id: input.logo_alt_asset_id.clone().filter(|s| !s.trim().is_empty()),
        };
        let theme_json = serde_json::to_string(&stored)
            .map_err(|_| AppError::internal("Falha ao serializar o tema de arte"))?;
        let record = DocumentArtProfileRecord {
            id: profile_id,
            name: theme.name.clone(),
            theme_json,
            active: true,
            updated_by: Some(actor.id),
            created_at,
            updated_at: now,
        };
        self.storage.save_art_profile(&record)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "document_art_profile",
            Some(record.id.to_string()),
            "Arte/papelaria de PDF atualizada".to_string(),
        );
        audit.after_json = Some(
            serde_json::json!({
                "preset_id": theme.preset_id,
                "name": theme.name,
                "logo_asset_id": input.logo_asset_id,
                "logo_alt_asset_id": input.logo_alt_asset_id,
                "warnings": theme.warnings(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        self.build_art_state(true)
    }

    pub fn save_document_art_override(&self, input: DocumentArtOverrideInput) -> AppResult<DocumentArtStateDto> {
        let actor = self.require_permission(Permission::DocumentArtManage)?;
        if !ART_DOC_TYPES.contains(&input.doc_type.as_str()) {
            return Err(AppError::validation("Tipo de documento de arte inválido"));
        }
        let mut ov = input.doc_override.clone();
        if ov.is_empty() {
            self.storage.delete_art_override(&input.doc_type)?;
        } else {
            ov.normalize_and_validate(&input.doc_type)?;
            let json = serde_json::to_string(&ov)
                .map_err(|_| AppError::internal("Falha ao serializar a sobrescrita de arte"))?;
            self.storage.save_art_override(&DocumentArtOverrideRecord {
                doc_type: input.doc_type.clone(),
                override_json: json,
                updated_by: Some(actor.id),
                updated_at: self.now(),
            })?;
        }
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "document_type_art_override",
            Some(input.doc_type.clone()),
            format!("Sobrescrita de arte atualizada ({})", art_doc_type_label(&input.doc_type)),
        );
        audit.after_json = Some(serde_json::json!({ "doc_type": input.doc_type, "empty": ov.is_empty() }).to_string());
        self.storage.append_audit(&audit)?;
        self.build_art_state(true)
    }

    pub fn reset_document_art_override(&self, doc_type: &str) -> AppResult<DocumentArtStateDto> {
        let actor = self.require_permission(Permission::DocumentArtManage)?;
        if !ART_DOC_TYPES.contains(&doc_type) {
            return Err(AppError::validation("Tipo de documento de arte inválido"));
        }
        self.storage.delete_art_override(doc_type)?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "document_type_art_override",
            Some(doc_type.to_string()),
            format!("Sobrescrita de arte restaurada ao padrão ({})", art_doc_type_label(doc_type)),
        );
        self.storage.append_audit(&audit)?;
        self.build_art_state(true)
    }

    pub fn upload_branding_logo(&self, input: BrandingLogoUploadInput) -> AppResult<BrandingAssetDto> {
        let actor = self.require_permission(Permission::DocumentArtManage)?;
        let bytes = B64
            .decode(input.data_base64.trim())
            .map_err(|_| AppError::validation("Conteúdo do logo em base64 inválido"))?;
        let prepared = crate::logo::prepare_logo(&input.file_name, &input.mime_type, &bytes)?;
        let now = self.now();
        let id = Uuid::new_v4();
        let file_name = format!("{id}.{}", prepared.extension);
        let sha256 = crate::security::crypto::sha256_hex(&prepared.stored_bytes);
        let record = BrandingAssetRecord {
            id,
            file_name: file_name.clone(),
            relative_path: file_name,
            mime_type: prepared.mime_type.clone(),
            width: prepared.width,
            height: prepared.height,
            sha256: sha256.clone(),
            size_bytes: prepared.stored_bytes.len() as i64,
            created_at: now,
        };
        self.storage.insert_branding_asset(&record, &prepared.stored_bytes)?;
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Create,
            "branding_asset",
            Some(id.to_string()),
            "Logo de marca enviado".to_string(),
        );
        audit.after_json = Some(
            serde_json::json!({
                "mime_type": prepared.mime_type,
                "width": prepared.width,
                "height": prepared.height,
                "sha256": sha256,
                "size_bytes": prepared.stored_bytes.len(),
            })
            .to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(asset_to_dto(record))
    }

    /// Devolve o asset como data URL para a prévia no editor (uso restrito a quem visualiza documentos).
    pub fn branding_asset_data_url(&self, asset_id: &str) -> AppResult<String> {
        let _actor = self.require_any_permission(&[
            Permission::DocumentsView,
            Permission::DocumentsIssue,
            Permission::DocumentArtManage,
            Permission::DocumentTemplatesManage,
        ])?;
        let uuid = Uuid::parse_str(asset_id.trim())
            .map_err(|_| AppError::validation("Identificador de asset inválido"))?;
        let record = self
            .storage
            .find_branding_asset_by_id(uuid)?
            .ok_or_else(|| AppError::not_found("Asset de marca não encontrado"))?;
        let bytes = self.storage.read_branding_asset(&record.relative_path)?;
        Ok(format!(
            "data:{};base64,{}",
            record.mime_type,
            B64.encode(bytes)
        ))
    }

    pub fn export_document_art(&self) -> AppResult<DocumentArtExportDto> {
        let actor = self.require_permission(Permission::DocumentArtManage)?;
        let (_profile, stored) = self.load_stored_art()?;
        let overrides: Vec<ExportedOverride> = self
            .all_overrides()?
            .into_iter()
            .map(|(doc_type, doc_override)| ExportedOverride { doc_type, doc_override })
            .collect();
        let now = self.now();
        let exported_at = to_iso_utc(now);
        let file_name = format!(
            "odontoclinic-arte-{}.json",
            to_display_stamp(now)
        );
        let theme_json = serde_json::to_string_pretty(&stored)
            .map_err(|_| AppError::internal("Falha ao exportar o tema de arte"))?;
        let overrides_json = serde_json::to_string_pretty(&overrides)
            .map_err(|_| AppError::internal("Falha ao exportar as sobrescritas de arte"))?;
        let audit = self.make_audit(
            Some(&actor),
            AuditAction::ExportPdf,
            "document_art_profile",
            None,
            "Tema de arte exportado (.json)".to_string(),
        );
        self.storage.append_audit(&audit)?;
        Ok(DocumentArtExportDto {
            file_name,
            theme_json,
            overrides_json,
            schema: ART_SCHEMA_VERSION,
            exported_at,
        })
    }

    pub fn import_document_art(&self, input: DocumentArtImportInput) -> AppResult<DocumentArtStateDto> {
        let actor = self.require_permission(Permission::DocumentArtManage)?;
        let mut stored: StoredArt = serde_json::from_str(&input.theme_json)
            .map_err(|_| AppError::validation("Arquivo de tema inválido: JSON não reconhecido"))?;
        let mut theme = stored.theme.clone();
        theme.normalize_and_validate()
            .map_err(|e| AppError::validation(format!("Tema importado inválido: {}", e.message)))?;
        // Assets de logo são locais desta instalação; ids inexistentes são descartados.
        for id in [&mut stored.logo_asset_id, &mut stored.logo_alt_asset_id] {
            if let Some(raw) = id.clone() {
                let exists = Uuid::parse_str(raw.trim())
                    .ok()
                    .map(|u| self.storage.find_branding_asset_by_id(u).ok().flatten().is_some())
                    .unwrap_or(false);
                if !exists {
                    *id = None;
                }
            }
        }
        let overrides: Vec<ExportedOverride> = match input.overrides_json.as_deref() {
            Some(raw) if !raw.trim().is_empty() => serde_json::from_str(raw)
                .map_err(|_| AppError::validation("Arquivo de sobrescritas inválido"))?,
            _ => Vec::new(),
        };
        let now = self.now();
        let (existing, _) = self.load_stored_art()?;
        let record = DocumentArtProfileRecord {
            id: existing.as_ref().map(|p| p.id).unwrap_or_else(Uuid::new_v4),
            name: theme.name.clone(),
            theme_json: serde_json::to_string(&stored)
                .map_err(|_| AppError::internal("Falha ao serializar o tema importado"))?,
            active: true,
            updated_by: Some(actor.id),
            created_at: existing.as_ref().map(|p| p.created_at).unwrap_or(now),
            updated_at: now,
        };
        self.storage.save_art_profile(&record)?;
        // Remove sobrescritas atuais e grava as importadas.
        for (doc_type, _) in self.all_overrides()? {
            self.storage.delete_art_override(&doc_type)?;
        }
        let mut imported_count = 0usize;
        for item in overrides {
            if !ART_DOC_TYPES.contains(&item.doc_type.as_str()) {
                continue;
            }
            let mut ov = item.doc_override;
            if ov.is_empty() {
                continue;
            }
            ov.normalize_and_validate(&item.doc_type)
                .map_err(|e| AppError::validation(format!("Sobrescrita inválida para {}: {}", item.doc_type, e.message)))?;
            let json = serde_json::to_string(&ov)
                .map_err(|_| AppError::internal("Falha ao serializar sobrescrita importada"))?;
            self.storage.save_art_override(&DocumentArtOverrideRecord {
                doc_type: item.doc_type,
                override_json: json,
                updated_by: Some(actor.id),
                updated_at: now,
            })?;
            imported_count += 1;
        }
        let mut audit = self.make_audit(
            Some(&actor),
            AuditAction::Update,
            "document_art_profile",
            Some(record.id.to_string()),
            "Tema de arte importado (.json)".to_string(),
        );
        audit.after_json = Some(serde_json::json!({ "overrides_imported": imported_count, "preset_id": stored.theme.preset_id }).to_string());
        self.storage.append_audit(&audit)?;
        self.build_art_state(true)
    }

    // -----------------------------------------------------------------------
    // PDF de teste do estúdio
    // -----------------------------------------------------------------------

    pub fn generate_document_art_test_pdf(&self, input: DocumentArtTestPdfInput) -> AppResult<PdfArtifactDto> {
        let _actor = self.require_permission(Permission::DocumentsIssue)?;
        let doc_type = input.doc_type.trim().to_uppercase();
        if !ART_DOC_TYPES.contains(&doc_type.as_str()) {
            return Err(AppError::validation("Tipo de documento de arte inválido"));
        }
        let now = self.now();
        let clinic = self
            .storage
            .load_clinic()?
            .ok_or_else(|| AppError::not_found("Configuração da clínica não encontrada"))?;
        let cfo = self.load_clinic_cfo_dto();
        let dentist = DentistRecord {
            id: Uuid::nil(),
            nome: "Dra. Ana Beatriz Souza".into(),
            cro_numero: Some("12345".into()),
            cro_uf: Some("SP".into()),
            especialidade: Some("Odontologia restauradora".into()),
            telefone: None,
            email: None,
            agenda_color: "#0F5257".into(),
            default_commission_bps: 0,
            commission_basis: "PAID".into(),
            deduct_lab_fee: false,
            deduct_card_fee: false,
            active: true,
            created_at: now,
            updated_at: now,
        };
        let patient = PatientRecord {
            id: Uuid::nil(),
            nome_completo: "Maria Clara de Almeida".into(),
            nome_social: None,
            cpf: Some("52998224725".into()),
            rg: Some("12.345.678-9".into()),
            data_nascimento: Some("1988-04-12".into()),
            sexo: Some("F".into()),
            estado_civil: None,
            profissao: Some("Professora".into()),
            telefone: Some("(11) 98888-7777".into()),
            whatsapp: None,
            email: Some("maria.clara@example.com".into()),
            cep: Some("01310-100".into()),
            logradouro: Some("Av. Paulista".into()),
            numero: Some("1000".into()),
            complemento: Some("Sala 42".into()),
            bairro: Some("Bela Vista".into()),
            cidade: Some("São Paulo".into()),
            uf: Some("SP".into()),
            responsavel_nome: None,
            responsavel_cpf: None,
            responsavel_telefone: None,
            price_table_id: None,
            price_table_name: None,
            origem: Some("Indicação".into()),
            notas_administrativas: None,
            active: true,
            archived_at: None,
            created_at: now,
            updated_at: now,
        };
        let ctx = ArtGenCtx {
            clinic: &clinic,
            clinic_cfo: cfo.as_ref(),
            dentist: Some(&dentist),
            patient: Some(&patient),
            now,
        };
        let title_hint = match doc_type.as_str() {
            "RECEITA_SIMPLES" => "Receituário odontológico",
            "RECEITA_CONTROLE_ESPECIAL" => "Receituário de controle especial",
            "NOTIFICACAO_B" => "Notificação de Receita B",
            "RECEITA_MAGISTRAL" => "Receituário magistral",
            "ATESTADOS_DECLARACOES" => "Atestado odontológico",
            "ORCAMENTO_PLANO" => "Orçamento e plano de tratamento",
            "CONTRATO" => "Contrato de prestação de serviços odontológicos",
            "TCLE" => "Termo de consentimento livre e esclarecido",
            "ENCAMINHAMENTOS" => "Encaminhamento",
            "RECIBOS_ENTREGA" => "Recibo",
            "AUTORIZACAO_LGPD" => "Autorização para uso de imagem e dados",
            _ => "Ficha clínica",
        };
        let mut art = self.resolve_art_for(&doc_type, title_hint, &ctx)?;
        if let Some(fmt) = input.page_format.as_deref().map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()) {
            if art_doc_type_formats(&doc_type).contains(&fmt.as_str()) && doc_type != "NOTIFICACAO_B" {
                art.format = fmt;
            }
        }
        let subtitle = crate::documents::clinic_pdf_subtitle(&clinic);
        let rubrica = if doc_type == "CONTRATO" { String::new() } else { format!("{} — {}", patient.display_name(), art.title) };
        let note = "EXEMPLO GERADO PELO ESTÚDIO DE ARTES — dados fictícios, sem validade clínica ou legal.".to_string();
        let mut doc = self.themed_builder(
            &art,
            subtitle,
            note,
            rubrica,
            String::new(),
            "",
            false,
            Some("EXEMPLO-ARTE-0001".to_string()),
        );
        self.write_sample_document(&mut doc, &art, &patient, &dentist, &clinic, cfo.as_ref(), &doc_type);
        let pdf_bytes = doc.finish();
        let file_name = format!("teste-arte-{}.pdf", doc_type.to_lowercase());
        Ok(pdf_artifact(file_name, &pdf_bytes))
    }

    #[allow(clippy::too_many_arguments)]
    fn write_sample_document(
        &self,
        doc: &mut PdfBuilder,
        art: &ResolvedArt,
        patient: &PatientRecord,
        dentist: &DentistRecord,
        clinic: &ClinicRecord,
        cfo: Option<&ClinicCfoDto>,
        doc_type: &str,
    ) {
        if !art.header_text.trim().is_empty() {
            doc.muted_line(&art.header_text, 8.6);
        }
        doc.title(&art.title);
        if !art.intro_text.trim().is_empty() {
            doc.paragraph(&art.intro_text, 10.0, false);
            doc.spacer(4.0);
        }
        let doc_line = format!(
            "CPF: {} · RG: {} · Nascimento: {}",
            patient.cpf.as_deref().map(format_cpf).unwrap_or_default(),
            patient.rg.clone().unwrap_or_default(),
            patient.data_nascimento.clone().unwrap_or_default()
        );
        let card_lines = vec![
            patient.display_name().to_string(),
            doc_line,
            format_patient_address(patient),
        ];
        doc.patient_card(Some("Paciente"), &card_lines);
        let signer = PdfSigner {
            name: dentist.nome.clone(),
            cro: cro_label(dentist),
            mode: "PAPER".to_string(),
            signed_at: String::new(),
            signature: None,
        };
        match doc_type {
            "RECEITA_SIMPLES" => {
                doc.heading("Uso oral", 10.5);
                doc.paragraph("1) Amoxicilina 500 mg — tomar 1 cápsula a cada 8 horas por 7 dias.\n2) Ibuprofeno 400 mg — tomar 1 comprimido a cada 8 horas, se dor, por 3 dias.", 10.5, false);
                doc.spacer(6.0);
                doc.paragraph("Orientações: ingerir após as refeições; concluir o tratamento mesmo com melhora dos sintomas.", 9.6, false);
                place_date(doc);
                doc.signature(&signer);
            }
            "RECEITA_CONTROLE_ESPECIAL" | "NOTIFICACAO_B" => {
                doc.callout(
                    if doc_type == "NOTIFICACAO_B" { "NOTIFICAÇÃO DE RECEITA B" } else { "RECEITUÁRIO DE CONTROLE ESPECIAL" },
                    "Medicamento sujeito a controle especial. Apresentar documento de identidade. Válido em todo território nacional.",
                    pdf::CalloutTone::Info,
                );
                doc.paragraph("1) Clonazepam 2 mg — 1 caixa (30 comprimidos).", 10.5, false);
                doc.paragraph("Posologia: tomar 1 comprimido à noite, por 30 dias.", 10.0, false);
                doc.spacer(4.0);
                doc.paragraph("1ª via - Retenção pela Farmácia", 9.5, true);
                doc.paragraph("2ª via Paciente", 9.5, true);
                doc.spacer(6.0);
                if doc_type == "NOTIFICACAO_B" {
                    doc.muted_line("Notificação de Receita B — talonário numerado SNCR (ANVISA). Válida por 30 dias a contar da emissão.", 8.2);
                }
                place_date(doc);
                doc.signature(&signer);
            }
            "RECEITA_MAGISTRAL" => {
                doc.heading("Fórmula magistral — Farmácia", 10.5);
                doc.paragraph("Veículo q.s.p. 100 mL — manipular conforme prescrição.", 10.2, false);
                doc.paragraph("Uso interno — 1ª via Farmácia. 2ª via Paciente.", 9.4, true);
                doc.spacer(6.0);
                place_date(doc);
                doc.signature(&signer);
            }
            "ATESTADOS_DECLARACOES" => {
                doc.paragraph(
                    &format!(
                        "Atesto, para os devidos fins de comprovação junto ao empregador, que o(a) paciente {} esteve sob meus cuidados odontológicos nesta data, necessitando de afastamento de suas atividades por 01 (um) dia.",
                        patient.display_name()
                    ),
                    10.5,
                    false,
                );
                doc.spacer(6.0);
                doc.paragraph("Finalidade: comprovação de comparecimento/afastamento laboral.", 9.4, false);
                place_date(doc);
                doc.signature(&signer);
            }
            "ORCAMENTO_PLANO" => {
                doc.heading("Plano de tratamento", 10.5);
                doc.paragraph("Plano principal — 4 itens", 9.6, true);
                let rows = [
                    ("Restauração em resina composta — dente 16", 32000i64),
                    ("Limpeza e profilaxia", 15000),
                    ("Radiografia periapical — dente 16", 8000),
                    ("Clareamento em consultório (sessão)", 45000),
                ];
                let mut total = 0i64;
                for (idx, (name, cents)) in rows.iter().enumerate() {
                    total += cents;
                    let r = format!("{}. {} — {}", idx + 1, name, odontoclinic_shared::format::format_brl(*cents));
                    doc.paragraph(&r, 9.8, false);
                }
                doc.spacer(3.0);
                doc.paragraph(&format!("Total do plano: {}", odontoclinic_shared::format::format_brl(total)), 10.5, true);
                doc.muted_line("Validade da proposta: 30 dias. Miniaturas odontológicas: elementos 16, 17 e 26.", 8.4);
                place_date(doc);
                doc.signature(&signer);
            }
            "CONTRATO" => {
                doc.heading("Cláusula 1ª — Do objeto", 10.2);
                doc.paragraph("O presente contrato tem por objeto a prestação de serviços odontológicos ao(à) CONTRATANTE, conforme plano de tratamento anexo.", 9.8, false);
                doc.heading("Cláusula 2ª — Do pagamento", 10.2);
                doc.paragraph("Os honorários serão pagos conforme condições ajustadas entre as partes, mediante recibo.", 9.8, false);
                doc.spacer(6.0);
                place_date(doc);
                doc.paragraph("CONTRATANTE: ______________________________", 9.8, false);
                doc.paragraph(&format!("CONTRATADA: {} — CNPJ/CPF {} · Responsável Técnico: {} {}", clinic.nome_fantasia, clinic.cnpj_cpf.clone().unwrap_or_default(), cfo.map(|c| c.rt_name.as_str()).unwrap_or(""), cfo.map(|c| c.rt_cro_numero.as_str()).unwrap_or("")), 9.0, false);
                doc.spacer(4.0);
                doc.signature(&signer);
            }
            "TCLE" => {
                let items = [
                    "1. Fui informado(a) sobre o diagnóstico e as alternativas de tratamento.",
                    "2. Compreendi os benefícios esperados e os riscos inerentes ao procedimento.",
                    "3. Tive oportunidade de esclarecer dúvidas com o profissional responsável.",
                    "4. Estou ciente de que os resultados podem variar conforme a resposta individual.",
                    "5. Autorizo a realização dos procedimentos anestésicos, cirúrgicos e restauradores indicados.",
                    "6. Comprometo-me a seguir as orientações pós-operatórias e comparecer aos retornos.",
                    "7. Fui informado(a) sobre a necessidade de exames complementares e sobre seus custos.",
                    "8. Estou ciente de que dados clínicos serão tratados com sigilo, nos termos da LGPD.",
                    "9. Declaro que li e compreendi este termo e que o assino de forma livre e esclarecida.",
                ];
                for item in items {
                    doc.paragraph(item, 9.8, false);
                    doc.spacer(2.0);
                }
                doc.spacer(4.0);
                place_date(doc);
                doc.signature(&signer);
            }
            "ENCAMINHAMENTOS" => {
                doc.paragraph("Encaminho o(a) paciente acima ao(à) colega especialista para avaliação e conduta.", 10.5, false);
                doc.spacer(4.0);
                doc.heading("Hipótese diagnóstica", 10.2);
                doc.paragraph("K08.8 — Outras alterações especificadas dos dentes e estruturas de suporte.", 9.8, false);
                doc.spacer(4.0);
                doc.paragraph("Solicito: avaliação clínica e radiográfica, com retorno após conduta.", 9.8, false);
                place_date(doc);
                doc.signature(&signer);
            }
            "RECIBOS_ENTREGA" => {
                doc.paragraph(&format!("Recebi de {} a importância de R$ 500,00 (quinhentos reais), referente a serviços odontológicos prestados nesta data.", patient.display_name()), 10.5, false);
                doc.spacer(6.0);
                doc.paragraph("Forma de pagamento: Pix. Para clareza, firmo o presente recibo.", 9.8, false);
                place_date(doc);
                doc.signature(&signer);
            }
            "AUTORIZACAO_LGPD" => {
                doc.paragraph(&format!("Eu, {}, autorizo o uso da minha imagem, voz e dados pessoais para finalidades de documentação clínica, prontuário e comunicação, nos termos da Lei 13.709/2018 (LGPD).", patient.display_name()), 10.2, false);
                doc.spacer(4.0);
                doc.paragraph("Esta autorização pode ser revogada a qualquer momento mediante solicitação escrita.", 9.6, false);
                place_date(doc);
                doc.signature(&signer);
            }
            _ => {
                doc.heading("Anamnese", 10.5);
                doc.paragraph("Queixa principal: sensibilidade no dente 16 ao frio há 5 dias. Sem alergias conhecidas. Nega doenças sistêmicas.", 10.0, false);
                doc.heading("Odontograma", 10.2);
                doc.paragraph("Elementos 16 e 26 com restaurações satisfatórias; ausência de lesões de cárie ativas.", 9.8, false);
                doc.spacer(4.0);
                place_date(doc);
                doc.signature(&signer);
            }
        }
        if !art.closing_text.trim().is_empty() {
            doc.spacer(4.0);
            doc.paragraph(&art.closing_text, 9.4, false);
        }
        if !art.theme.rubrica_text.trim().is_empty() {
            doc.set_rubrica(&art.theme.rubrica_text);
        }
    }
}

fn place_date(doc: &mut PdfBuilder) {
    doc.spacer(8.0);
    doc.paragraph("São Paulo, ___ de ______________ de 20___.", 9.6, false);
}

fn preset_description(id: &str) -> &'static str {
    match id {
        "editorial_clinico" => "Arte padrão do OdontoClinic Pro: barra em gradiente, curvas suaves, tipografia serifada e cartão do paciente.",
        "classico_institucional" => "Azul institucional com serifas e linhas sóbrias para clínicas de perfil tradicional.",
        "botanico_suave" => "Verde botânico suave com tons naturais e tipografia serifada.",
        "boutique_terracota" => "Terracota e areia com visual acolhedor e sofisticado.",
        "economico_pb" => "Preto e branco econômico, sem curvas nem marca d'água, para impressão de alto volume.",
        _ => "",
    }
}

fn build_issuer_lines(ctx: &ArtGenCtx<'_>) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let clinic = ctx.clinic;
    if let Some(cnpj) = clinic.cnpj_cpf.clone().filter(|s| !s.trim().is_empty()) {
        let label = match clinic.razao_social.trim().is_empty() {
            true => "CNPJ/CPF",
            false => "CNPJ/CPF",
        };
        lines.push(format!("{}: {}", label, format_cnpj_cpf(&cnpj)));
    }
    if let Some(cfo) = ctx.clinic_cfo {
        if !cfo.rt_name.trim().is_empty() {
            let n = cfo.rt_cro_numero.trim();
            let u = cfo.rt_cro_uf.trim();
            let cro = match (n.is_empty(), u.is_empty()) {
                (false, false) => format!("CRO-{u} {n}"),
                (false, true) => format!("CRO {n}"),
                _ => String::new(),
            };
            let suffix = if cro.is_empty() { String::new() } else { format!(" ({cro})") };
            lines.push(format!("Responsável Técnico: {}{}", cfo.rt_name.trim(), suffix));
        }
        if !cfo.epao_cro_registration.trim().is_empty() {
            lines.push(format!("EPAO: {}", cfo.epao_cro_registration.trim()));
        }
        if !cfo.cnes.trim().is_empty() {
            lines.push(format!("CNES: {}", cfo.cnes.trim()));
        }
    }
    if let Some(dentist) = ctx.dentist {
        let cro = cro_label(dentist);
        if !cro.trim().is_empty() {
            lines.push(format!("Cirurgião-dentista: {} · {}", dentist.nome.trim(), cro.trim()));
        }
    }
    lines
}

fn format_cnpj_cpf(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 14 {
        format!("{}.{}.{}/{}-{}", &digits[0..2], &digits[2..5], &digits[5..8], &digits[8..12], &digits[12..14])
    } else if digits.len() == 11 {
        format_cpf(&digits)
    } else {
        raw.trim().to_string()
    }
}

fn asset_to_dto(r: BrandingAssetRecord) -> BrandingAssetDto {
    BrandingAssetDto {
        id: r.id.to_string(),
        file_name: r.file_name,
        relative_path: r.relative_path,
        mime_type: r.mime_type,
        width: r.width,
        height: r.height,
        sha256: r.sha256,
        size_bytes: r.size_bytes,
        created_at: to_iso_utc(r.created_at),
    }
}

fn to_display_stamp(now: DateTime<Utc>) -> String {
    let local = odontoclinic_shared::time::to_display_tz(now);
    local.format("%Y%m%d-%H%M%S").to_string()
}

pub(crate) fn pdf_artifact(file_name: String, pdf_bytes: &[u8]) -> PdfArtifactDto {
    PdfArtifactDto {
        file_name,
        pdf_base64: B64.encode(pdf_bytes),
        page_count: pdf::count_pdf_pages(pdf_bytes),
        pdf_sha256: crate::security::crypto::sha256_hex(pdf_bytes),
    }
}
