//! Modelo compartilhado de artes/papelarias de PDF (Editorial Clínico + presets,
//! sobrescritas por tipo de documento, marca d'água, logo e avisos de conformidade).

use crate::color::{contrast_ratio, normalize_hex_color};
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

pub const ART_SCHEMA_VERSION: u32 = 1;
pub const ART_LOGO_MAX_BYTES: usize = 5 * 1024 * 1024;
pub const ART_WATERMARK_WARN_OPACITY: f32 = 0.12;
pub const ART_WATERMARK_MAX_OPACITY: f32 = 0.15;

pub const ART_PRESETS: [&str; 5] = [
    "editorial_clinico",
    "classico_institucional",
    "botanico_suave",
    "boutique_terracota",
    "economico_pb",
];

/// Tipos de documento do estúdio de arte (12 tipos).
pub const ART_DOC_TYPES: [&str; 12] = [
    "RECEITA_SIMPLES",
    "RECEITA_CONTROLE_ESPECIAL",
    "NOTIFICACAO_B",
    "RECEITA_MAGISTRAL",
    "ATESTADOS_DECLARACOES",
    "ORCAMENTO_PLANO",
    "CONTRATO",
    "TCLE",
    "ENCAMINHAMENTOS",
    "RECIBOS_ENTREGA",
    "AUTORIZACAO_LGPD",
    "FICHA_CLINICA",
];

pub const ART_FORMATS: [&str; 3] = ["A4", "A5", "A4_2UP"];

/// Variáveis disponíveis nos textos padrão das artes.
pub const ART_TEMPLATE_VARIABLES: [&str; 14] = [
    "paciente.nome",
    "paciente.nome_social",
    "paciente.cpf",
    "paciente.endereco",
    "dentista.nome",
    "dentista.cro_uf",
    "clinica.nome",
    "clinica.epao",
    "clinica.cnpj",
    "clinica.rt_nome",
    "clinica.rt_cro",
    "clinica.telefone",
    "data.extenso",
    "data.hoje",
];

pub fn art_doc_type_label(doc_type: &str) -> &'static str {
    match doc_type {
        "RECEITA_SIMPLES" => "Receita simples",
        "RECEITA_CONTROLE_ESPECIAL" => "Receita de controle especial",
        "NOTIFICACAO_B" => "Notificação de Receita B",
        "RECEITA_MAGISTRAL" => "Receita magistral",
        "ATESTADOS_DECLARACOES" => "Atestados e declarações",
        "ORCAMENTO_PLANO" => "Orçamento / Plano de tratamento",
        "CONTRATO" => "Contrato de prestação de serviços",
        "TCLE" => "Termo de consentimento (TCLE)",
        "ENCAMINHAMENTOS" => "Encaminhamentos e pedidos de exame",
        "RECIBOS_ENTREGA" => "Recibos, entrega e cópia de prontuário",
        "AUTORIZACAO_LGPD" => "Autorização de imagem / LGPD",
        "FICHA_CLINICA" => "Ficha clínica, anamnese e odontograma",
        _ => "Documento",
    }
}

pub fn art_doc_type_description(doc_type: &str) -> &'static str {
    match doc_type {
        "RECEITA_SIMPLES" => "Receituário comum em A5, A4 ou A4 com duas vias lado a lado.",
        "RECEITA_CONTROLE_ESPECIAL" => "Receituário de controle especial com 2 vias (retenção da farmácia e paciente).",
        "NOTIFICACAO_B" => "Notificação de Receita B em 2 vias; a paleta azul e o aviso do talonário SNCR são obrigatórios.",
        "RECEITA_MAGISTRAL" => "Fórmula magistral com vias para farmácia e paciente.",
        "ATESTADOS_DECLARACOES" => "Atestados, declarações e orientações pós-operatórias.",
        "ORCAMENTO_PLANO" => "Orçamento e plano de tratamento com itens, totais e miniaturas odontológicas.",
        "CONTRATO" => "Contrato em 2 vias com rubricas do contratante e da contratada em todas as páginas.",
        "TCLE" => "Termo de consentimento livre e esclarecido com 9 itens numerados.",
        "ENCAMINHAMENTOS" => "Encaminhamentos, solicitações e pedidos de exames complementares.",
        "RECIBOS_ENTREGA" => "Recibos de pagamento, entrega de documentos e cópia de prontuário.",
        "AUTORIZACAO_LGPD" => "Autorização de uso de imagem e tratamento de dados (LGPD).",
        "FICHA_CLINICA" => "Ficha clínica, anamnese, odontograma vetorial e cópia integral.",
        _ => "",
    }
}

pub fn art_doc_type_formats(doc_type: &str) -> &'static [&'static str] {
    match doc_type {
        "RECEITA_SIMPLES" => &["A5", "A4", "A4_2UP"],
        "RECEITA_MAGISTRAL" => &["A5", "A4"],
        "ATESTADOS_DECLARACOES" => &["A5", "A4"],
        "RECIBOS_ENTREGA" => &["A4", "A5"],
        _ => &["A4"],
    }
}

pub fn art_doc_type_default_format(doc_type: &str) -> &'static str {
    match doc_type {
        "RECEITA_SIMPLES" | "RECEITA_MAGISTRAL" | "ATESTADOS_DECLARACOES" => "A5",
        _ => "A4",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtColors {
    pub primary: String,
    pub primary_light: String,
    pub secondary: String,
    pub tint: String,
    pub tint_strong: String,
    pub border: String,
    pub ink: String,
    pub muted: String,
    pub paper: String,
}

impl ArtColors {
    pub fn normalize(&mut self) -> AppResult<()> {
        for (label, value) in [
            ("Primária", &mut self.primary),
            ("Primária clara", &mut self.primary_light),
            ("Secundária", &mut self.secondary),
            ("Fundo suave", &mut self.tint),
            ("Fundo destacado", &mut self.tint_strong),
            ("Borda", &mut self.border),
            ("Texto", &mut self.ink),
            ("Texto secundário", &mut self.muted),
            ("Papel", &mut self.paper),
        ] {
            let normalized = normalize_hex_color(value)
                .map_err(|_| AppError::validation(format!("{label}: use uma cor hexadecimal #RRGGBB")))?;
            *value = normalized;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ArtHeaderConfig {
    /// Barra superior de 6px em gradiente.
    pub top_bar: bool,
    /// Curvas vetoriais decorativas (superior direita e inferior esquerda).
    pub curves: bool,
    /// Divisor ornamental com losango central.
    pub divider: bool,
    /// Moldura discreta ao redor da área de conteúdo.
    pub frame: bool,
    pub show_logo: bool,
    /// `NONE` (sem fundo), `CIRCLE`, `ROUNDED` ou `THIN_BORDER`.
    pub logo_frame: String,
    /// `LEFT`, `CENTER` ou `RIGHT`.
    pub logo_align: String,
    /// Altura do logo em pixels (32 a 96), sempre em `contain`.
    pub logo_height_px: f32,
    /// Fallback quando não há logo: `EMBLEM` (emblema odontológico) ou `MONOGRAM`.
    pub fallback: String,
    pub contact_in_header: bool,
}

impl Default for ArtHeaderConfig {
    fn default() -> Self {
        Self {
            top_bar: true,
            curves: true,
            divider: true,
            frame: false,
            show_logo: true,
            logo_frame: "NONE".to_string(),
            logo_align: "LEFT".to_string(),
            logo_height_px: 56.0,
            fallback: "EMBLEM".to_string(),
            contact_in_header: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ArtWatermarkConfig {
    pub show: bool,
    /// Opacidade de 0,01 a 0,15 (1% a 15%).
    pub opacity: f32,
    /// `EMBLEM` (emblema/monograma vetorial) ou `LOGO` (logo alternativo/principal).
    pub style: String,
}

impl Default for ArtWatermarkConfig {
    fn default() -> Self {
        Self {
            show: true,
            opacity: 0.045,
            style: "EMBLEM".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ArtFooterConfig {
    pub show_page_numbers: bool,
    pub show_document_id: bool,
    pub show_contact: bool,
    /// Texto livre do rodapé (aceita as variáveis `{{...}}` do estúdio).
    pub custom_text: String,
}

impl Default for ArtFooterConfig {
    fn default() -> Self {
        Self {
            show_page_numbers: true,
            show_document_id: true,
            show_contact: true,
            custom_text: String::new(),
        }
    }
}

/// Tema global ou sobrescrito de arte de PDF.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ArtTheme {
    pub schema: u32,
    pub preset_id: String,
    pub name: String,
    pub colors: ArtColors,
    /// `SERIF` (Georgia / Times no PDF) ou `SANS` (Segoe UI / Helvetica no PDF).
    pub font_family: String,
    /// Tamanho base do corpo em pontos (8,5 a 13).
    pub base_font_size: f32,
    /// `COMPACT`, `STANDARD` ou `WIDE`.
    pub margin_preset: String,
    /// Comportamento a partir da página 2: `FULL`, `COMPACT` ou `FOOTER_ONLY`.
    pub continuation: String,
    pub header: ArtHeaderConfig,
    pub watermark: ArtWatermarkConfig,
    /// Cartão do paciente (fundo suave + borda esquerda primária).
    pub patient_card: bool,
    pub footer: ArtFooterConfig,
    /// Selo textual opcional exibido no cabeçalho do documento.
    pub seal_text: String,
    /// Rubricas genéricas em todas as páginas (o contrato sempre imprime as suas).
    pub rubrica_text: String,
}

impl Default for ArtTheme {
    fn default() -> Self {
        Self::preset("editorial_clinico").unwrap_or_else(|_| Self {
            schema: ART_SCHEMA_VERSION,
            preset_id: "editorial_clinico".to_string(),
            name: "Editorial Clínico".to_string(),
            colors: ArtColors {
                primary: "#0F5257".into(),
                primary_light: "#1B7A80".into(),
                secondary: "#C8B496".into(),
                tint: "#F3F8F8".into(),
                tint_strong: "#E4EFEF".into(),
                border: "#D5E2E2".into(),
                ink: "#1E293B".into(),
                muted: "#5A6B73".into(),
                paper: "#FFFFFF".into(),
            },
            font_family: "SERIF".into(),
            base_font_size: 10.5,
            margin_preset: "STANDARD".into(),
            continuation: "COMPACT".into(),
            header: ArtHeaderConfig::default(),
            watermark: ArtWatermarkConfig::default(),
            patient_card: true,
            footer: ArtFooterConfig::default(),
            seal_text: String::new(),
            rubrica_text: String::new(),
        })
    }
}

fn lighten_hex(hex: &str, amount: f32) -> String {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return hex.to_string();
    }
    let parse = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0) as f32;
    let mix = |c: f32| -> u8 {
        let v = c + (255.0 - c) * amount.clamp(0.0, 1.0);
        v.round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02X}{:02X}{:02X}", mix(parse(0)), mix(parse(2)), mix(parse(4)))
}

fn darken_hex(hex: &str, amount: f32) -> String {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return hex.to_string();
    }
    let parse = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0) as f32;
    let mix = |c: f32| -> u8 {
        let v = c * (1.0 - amount.clamp(0.0, 1.0));
        v.round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02X}{:02X}{:02X}", mix(parse(0)), mix(parse(2)), mix(parse(4)))
}

impl ArtTheme {
    pub fn preset(id: &str) -> AppResult<Self> {
        let (name, primary, secondary, tint, border, serif) = match id {
            "editorial_clinico" => (
                "Editorial Clínico",
                "#0F5257",
                "#C8B496",
                "#F3F8F8",
                "#D5E2E2",
                true,
            ),
            "classico_institucional" => (
                "Clássico Institucional",
                "#1F3A5F",
                "#9EABB8",
                "#F4F6F9",
                "#D6DDE6",
                true,
            ),
            "botanico_suave" => (
                "Botânico Suave",
                "#3D5A47",
                "#C2B8A3",
                "#F4F7F4",
                "#D6E0D7",
                true,
            ),
            "boutique_terracota" => (
                "Boutique Terracota",
                "#6E473B",
                "#C9A98D",
                "#FAF5F2",
                "#E5D8D0",
                true,
            ),
            "economico_pb" => (
                "Econômico P&B",
                "#1F2937",
                "#9CA3AF",
                "#F9FAFB",
                "#D1D5DB",
                false,
            ),
            _ => return Err(AppError::validation("Preset de arte desconhecido")),
        };
        let editorial = id == "editorial_clinico";
        let primary_light = if editorial {
            "#1B7A80".to_string()
        } else {
            lighten_hex(primary, 0.22)
        };
        let tint_strong = if editorial {
            "#E4EFEF".to_string()
        } else {
            darken_hex(tint, 0.06)
        };
        let mut theme = ArtTheme {
            schema: ART_SCHEMA_VERSION,
            preset_id: id.to_string(),
            name: name.to_string(),
            colors: ArtColors {
                primary: primary.to_string(),
                primary_light,
                secondary: secondary.to_string(),
                tint: tint.to_string(),
                tint_strong,
                border: border.to_string(),
                ink: "#1E293B".to_string(),
                muted: "#5A6B73".to_string(),
                paper: "#FFFFFF".to_string(),
            },
            font_family: if serif { "SERIF" } else { "SANS" }.to_string(),
            base_font_size: 10.5,
            margin_preset: "STANDARD".to_string(),
            continuation: "COMPACT".to_string(),
            header: ArtHeaderConfig::default(),
            watermark: ArtWatermarkConfig::default(),
            patient_card: true,
            footer: ArtFooterConfig::default(),
            seal_text: String::new(),
            rubrica_text: String::new(),
        };
        if id == "economico_pb" {
            theme.watermark.show = false;
            theme.header.curves = false;
            theme.header.top_bar = false;
        }
        Ok(theme)
    }

    pub fn all_presets() -> Vec<ArtTheme> {
        ART_PRESETS
            .iter()
            .filter_map(|id| ArtTheme::preset(id).ok())
            .collect()
    }

    pub fn normalize_and_validate(&mut self) -> AppResult<()> {
        self.schema = ART_SCHEMA_VERSION;
        if self.preset_id.trim().is_empty() || !ART_PRESETS.contains(&self.preset_id.as_str()) {
            self.preset_id = "editorial_clinico".to_string();
        }
        if self.name.trim().is_empty() {
            self.name = ArtTheme::preset(&self.preset_id)?.name;
        }
        self.name = self.name.trim().chars().take(80).collect();
        self.colors.normalize()?;
        self.font_family = self.font_family.trim().to_uppercase();
        if !matches!(self.font_family.as_str(), "SERIF" | "SANS") {
            return Err(AppError::validation("Tipografia inválida (use SERIF ou SANS)"));
        }
        self.base_font_size = if self.base_font_size.is_finite() {
            self.base_font_size.clamp(8.5, 13.0)
        } else {
            10.5
        };
        self.margin_preset = normalize_choice(&self.margin_preset, &["COMPACT", "STANDARD", "WIDE"], "Margem inválida")?;
        self.continuation = normalize_choice(
            &self.continuation,
            &["FULL", "COMPACT", "FOOTER_ONLY"],
            "Comportamento de páginas inválido",
        )?;
        self.header.logo_frame = normalize_choice(
            &self.header.logo_frame,
            &["NONE", "CIRCLE", "ROUNDED", "THIN_BORDER"],
            "Moldura de logo inválida",
        )?;
        self.header.logo_align = normalize_choice(
            &self.header.logo_align,
            &["LEFT", "CENTER", "RIGHT"],
            "Alinhamento de logo inválido",
        )?;
        self.header.fallback = normalize_choice(&self.header.fallback, &["EMBLEM", "MONOGRAM"], "Fallback inválido")?;
        self.header.logo_height_px = if self.header.logo_height_px.is_finite() {
            self.header.logo_height_px.clamp(32.0, 96.0)
        } else {
            56.0
        };
        self.watermark.style = normalize_choice(&self.watermark.style, &["EMBLEM", "LOGO"], "Estilo de marca d'água inválido")?;
        self.watermark.opacity = if self.watermark.opacity.is_finite() {
            self.watermark.opacity.clamp(0.01, ART_WATERMARK_MAX_OPACITY)
        } else {
            0.045
        };
        self.seal_text = self.seal_text.trim().chars().take(60).collect();
        self.rubrica_text = self.rubrica_text.trim().chars().take(120).collect();
        self.footer.custom_text = self.footer.custom_text.trim().chars().take(300).collect();
        validate_art_template_text(&self.footer.custom_text)?;
        Ok(())
    }

    /// Avisos de conformidade/legibilidade (não bloqueiam o salvamento).
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        let paper = &self.colors.paper;
        for (label, color, min) in [
            ("Texto (ink) sobre o papel", &self.colors.ink, 4.5),
            ("Texto primário sobre o papel", &self.colors.primary, 3.0),
            ("Texto secundário (muted) sobre o papel", &self.colors.muted, 4.5),
            ("Texto primário sobre o fundo suave", &self.colors.primary, 3.0),
        ] {
            let bg = if label.contains("fundo suave") {
                &self.colors.tint
            } else {
                paper
            };
            if let Some(ratio) = contrast_ratio(color, bg) {
                if ratio + 1e-9 < min {
                    out.push(format!(
                        "{label}: contraste {:.2}:1 abaixo do mínimo WCAG de {:.1}:1",
                        ratio, min
                    ));
                }
            }
        }
        if self.watermark.show && self.watermark.opacity > ART_WATERMARK_WARN_OPACITY + 1e-6 {
            out.push(format!(
                "Opacidade da marca d'água em {:.0}% (acima de 12%) pode comprometer a leitura do documento",
                self.watermark.opacity * 100.0
            ));
        }
        out
    }

    pub fn is_serif(&self) -> bool {
        self.font_family == "SERIF"
    }
}

fn normalize_choice(raw: &str, allowed: &[&str], message: &str) -> AppResult<String> {
    let up = raw.trim().to_uppercase();
    let up = if up == "BORDER" { "THIN_BORDER".to_string() } else { up };
    if allowed.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(AppError::validation(message))
    }
}

/// Sobrescrita por tipo de documento. Campos `None` herdam o tema global.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct DocumentArtOverride {
    pub page_format: Option<String>,
    pub custom_title: Option<String>,
    pub seal_text: Option<String>,
    pub show_watermark: Option<bool>,
    pub watermark_opacity: Option<f32>,
    pub show_curves: Option<bool>,
    pub contact_in_header: Option<bool>,
    pub contact_in_footer: Option<bool>,
    pub header_text: Option<String>,
    pub intro_text: Option<String>,
    pub closing_text: Option<String>,
    pub footer_text: Option<String>,
}

impl DocumentArtOverride {
    pub fn is_empty(&self) -> bool {
        *self == DocumentArtOverride::default()
    }

    pub fn normalize_and_validate(&mut self, doc_type: &str) -> AppResult<()> {
        if !ART_DOC_TYPES.contains(&doc_type) {
            return Err(AppError::validation("Tipo de documento de arte inválido"));
        }
        if let Some(fmt) = &mut self.page_format {
            let up = fmt.trim().to_uppercase();
            if up.is_empty() {
                self.page_format = None;
            } else if ART_FORMATS.contains(&up.as_str()) && art_doc_type_formats(doc_type).contains(&up.as_str()) {
                *fmt = up;
            } else {
                return Err(AppError::validation(format!(
                    "Formato '{}' não é permitido para {}",
                    fmt,
                    art_doc_type_label(doc_type)
                )));
            }
        }
        if let Some(op) = self.watermark_opacity {
            if !op.is_finite() || op < 0.01 || op > ART_WATERMARK_MAX_OPACITY {
                return Err(AppError::validation("Opacidade da marca d'água deve ficar entre 1% e 15%"));
            }
        }
        for field in [
            &mut self.custom_title,
            &mut self.seal_text,
            &mut self.header_text,
            &mut self.intro_text,
            &mut self.closing_text,
            &mut self.footer_text,
        ] {
            if let Some(text) = field {
                let trimmed: String = text.trim().chars().take(600).collect();
                validate_art_template_text(&trimmed)?;
                *field = if trimmed.is_empty() { None } else { Some(trimmed) };
            }
        }
        if let Some(t) = &mut self.custom_title {
            *t = t.chars().take(120).collect();
        }
        if let Some(t) = &mut self.seal_text {
            *t = t.chars().take(60).collect();
        }
        Ok(())
    }
}

/// Valida se todos os `{{...}}` de um texto de arte são variáveis conhecidas.
pub fn validate_art_template_text(text: &str) -> AppResult<()> {
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| AppError::validation("Marcador não fechado no texto da arte (use {{variavel}})"))?;
        let name = after[..end].trim().to_lowercase();
        let known = name == "paciente" || ART_TEMPLATE_VARIABLES.contains(&name.as_str());
        if !known {
            return Err(AppError::validation(format!(
                "Variável desconhecida no texto da arte: '{{{{{}}}}}'",
                after[..end].trim()
            )));
        }
        rest = &after[end + 2..];
    }
    if rest.contains("}}") {
        return Err(AppError::validation("Marcador '}}' sem abertura no texto da arte"));
    }
    Ok(())
}

/// Resolve os marcadores `{{...}}`; qualquer variável não resolvida gera erro (nunca imprime `{{...}}`).
pub fn resolve_art_template_text(text: &str, vars: &std::collections::BTreeMap<String, String>) -> AppResult<String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    validate_art_template_text(text)?;
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| AppError::validation("Marcador não fechado no texto da arte"))?;
        let key = after[..end].trim().to_lowercase();
        let value = vars.get(&key).cloned().unwrap_or_default();
        if value.trim().is_empty() && key != "paciente.nome_social" && key != "clinica.epao" && key != "clinica.rt_nome" && key != "clinica.rt_cro" {
            return Err(AppError::validation(format!(
                "Marcador não preenchido no texto da arte: '{{{{{}}}}}' — cadastre o dado ou remova o marcador",
                after[..end].trim()
            )));
        }
        out.push_str(&value);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    if out.contains("{{") || out.contains("}}") {
        return Err(AppError::validation("Texto da arte contém marcadores {{...}} não resolvidos"));
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtLogoSnapshot {
    pub asset_id: String,
    pub sha256: String,
    pub relative_path: String,
    pub mime_type: String,
}

/// Snapshot imutável da arte/logo gravado no documento emitido.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArtThemeSnapshot {
    pub schema: u32,
    pub doc_type: String,
    pub format: String,
    pub title: String,
    pub seal: String,
    pub theme: ArtTheme,
    pub logo: Option<ArtLogoSnapshot>,
    pub watermark_logo: Option<ArtLogoSnapshot>,
    pub legal_locks: Vec<String>,
    pub generated_at_utc: String,
    pub app_version: String,
}

// ---------------------------------------------------------------------------
// DTOs de IPC
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrandingAssetDto {
    pub id: String,
    pub file_name: String,
    pub relative_path: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
    pub size_bytes: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArtPresetDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub theme: ArtTheme,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArtDocTypeDto {
    pub doc_type: String,
    pub label: String,
    pub description: String,
    pub formats: Vec<String>,
    pub default_format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentArtOverrideDto {
    pub doc_type: String,
    pub label: String,
    pub doc_override: DocumentArtOverride,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentArtStateDto {
    pub theme: ArtTheme,
    pub presets: Vec<ArtPresetDto>,
    pub doc_types: Vec<ArtDocTypeDto>,
    pub overrides: Vec<DocumentArtOverrideDto>,
    pub assets: Vec<BrandingAssetDto>,
    pub logo_asset_id: Option<String>,
    pub logo_alt_asset_id: Option<String>,
    pub warnings: Vec<String>,
    pub can_manage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentArtSaveInput {
    pub theme: ArtTheme,
    #[serde(default)]
    pub logo_asset_id: Option<String>,
    #[serde(default)]
    pub logo_alt_asset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentArtOverrideInput {
    pub doc_type: String,
    pub doc_override: DocumentArtOverride,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrandingLogoUploadInput {
    pub file_name: String,
    pub mime_type: String,
    /// Conteúdo do arquivo em base64 (sem prefixo data URL).
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentArtExportDto {
    pub file_name: String,
    pub theme_json: String,
    pub overrides_json: String,
    pub schema: u32,
    pub exported_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentArtImportInput {
    pub theme_json: String,
    #[serde(default)]
    pub overrides_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentArtTestPdfInput {
    pub doc_type: String,
    #[serde(default)]
    pub page_format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetPdfInput {
    pub budget_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentArtRenderedTexts {
    pub header_text: String,
    pub intro_text: String,
    pub closing_text: String,
    pub footer_text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_exact_tokens() {
        let e = ArtTheme::preset("editorial_clinico").unwrap();
        assert_eq!(e.colors.primary, "#0F5257");
        assert_eq!(e.colors.primary_light, "#1B7A80");
        assert_eq!(e.colors.secondary, "#C8B496");
        assert_eq!(e.colors.tint, "#F3F8F8");
        assert_eq!(e.colors.tint_strong, "#E4EFEF");
        assert_eq!(e.colors.border, "#D5E2E2");
        assert_eq!(e.colors.ink, "#1E293B");
        assert_eq!(e.colors.muted, "#5A6B73");
        assert_eq!(e.colors.paper, "#FFFFFF");
        assert_eq!(e.watermark.opacity, 0.045);
        let pb = ArtTheme::preset("economico_pb").unwrap();
        assert_eq!(pb.colors.primary, "#1F2937");
        assert_eq!(pb.font_family, "SANS");
        assert_eq!(ArtTheme::all_presets().len(), 5);
    }

    #[test]
    fn warns_low_contrast_and_high_watermark() {
        let mut t = ArtTheme::preset("editorial_clinico").unwrap();
        t.colors.muted = "#EEEEEE".into();
        t.watermark.opacity = 0.14;
        let w = t.warnings();
        assert!(w.iter().any(|x| x.contains("WCAG")));
        assert!(w.iter().any(|x| x.contains("12%")));
    }

    #[test]
    fn placeholder_validation_and_resolution_block_unresolved() {
        assert!(validate_art_template_text("Olá {{paciente.nome}} - {{data.extenso}}").is_ok());
        assert!(validate_art_template_text("Olá {{paciente.desconhecido}}").is_err());
        let mut vars = std::collections::BTreeMap::new();
        vars.insert("paciente.nome".to_string(), "Maria".to_string());
        vars.insert("data.extenso".to_string(), "31 de dezembro de 2026".to_string());
        let out = resolve_art_template_text("Paciente: {{paciente.nome}} em {{data.extenso}}", &vars).unwrap();
        assert_eq!(out, "Paciente: Maria em 31 de dezembro de 2026");
        let err = resolve_art_template_text("CPF: {{paciente.cpf}}", &vars).unwrap_err();
        assert!(err.message.contains("não preenchido"));
    }

    #[test]
    fn override_validates_format_and_opacity() {
        let mut o = DocumentArtOverride {
            page_format: Some("A4_2UP".into()),
            ..Default::default()
        };
        assert!(o.normalize_and_validate("RECEITA_SIMPLES").is_ok());
        assert!(o.normalize_and_validate("CONTRATO").is_err());
        let mut bad = DocumentArtOverride {
            watermark_opacity: Some(0.3),
            ..Default::default()
        };
        assert!(bad.normalize_and_validate("RECEITA_SIMPLES").is_err());
    }
}
