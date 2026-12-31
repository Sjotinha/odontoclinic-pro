//! DTOs da Fase 8: prontuário conforme o Manual do Prontuário do Paciente (CFO, 1ª ed., 2026).
//! Reexportado por `odontoclinic_shared::dto::*`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// Capacidade civil, assinatura e retenção (FAQ 26 / 40 e Lei 13.787/2018)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SignaturePolicyDto {
    /// `UNDER_16`, `BETWEEN_16_18`, `ADULT` ou `UNKNOWN`.
    pub capacity: String,
    pub patient_may_sign: bool,
    pub responsible_required: bool,
    pub responsible_corroborates: bool,
    pub a_rogo_allowed: bool,
    pub warning: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientRetentionDto {
    pub patient_id: String,
    pub patient_name: String,
    pub birth_date: Option<String>,
    pub age_years: Option<i64>,
    pub is_minor: bool,
    pub signature_policy: SignaturePolicyDto,
    pub last_record_at: Option<String>,
    /// Data mínima de guarda (ISO UTC) calculada pela Lei 13.787/2018 e Parecer CFO 125/92.
    pub minimum_retention_until: Option<String>,
    /// Recomendação do Manual CFO: guarda vitalícia.
    pub recommendation: String,
    pub legal_basis: String,
    pub notes: String,
}

// ---------------------------------------------------------------------------
// Odontograma em camadas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramLayerInput {
    pub patient_id: String,
    pub tooth_code: String,
    pub condition: String,
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub layer: String,
    #[serde(default)]
    pub target_part: String,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub implant_state: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub source_budget_item_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramAddendumInput {
    pub patient_id: String,
    #[serde(default)]
    pub tooth_code: String,
    pub condition: String,
    #[serde(default)]
    pub layer: String,
    #[serde(default)]
    pub target_part: String,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub implant_state: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub notes: String,
    pub reason: String,
    #[serde(default)]
    pub amends_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramFreezeInput {
    pub patient_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramDescriptiveInput {
    pub patient_id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramPdfInput {
    pub patient_id: String,
    #[serde(default)]
    pub phase: String,
}

/// Adiciona um achado atual do odontograma como item de um orçamento em rascunho.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramBudgetInput {
    /// Achado atual do odontograma que originou o item.
    pub entry_id: String,
    pub procedure_id: String,
    pub dentist_id: String,
    /// Orçamento em rascunho existente; vazio = cria um novo orçamento para o paciente.
    #[serde(default)]
    pub budget_id: Option<String>,
    /// Plano existente do orçamento; vazio = usa o plano selecionado ou cria "Plano principal".
    #[serde(default)]
    pub plan_id: Option<String>,
    #[serde(default)]
    pub unit_price_cents: Option<i64>,
    #[serde(default)]
    pub notes: String,
}

// ---------------------------------------------------------------------------
// Configuração CFO da clínica e dados complementares do paciente
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct ClinicCfoDto {
    /// `PF` ou `PJ`.
    pub entity_type: String,
    pub professional_name: String,
    pub professional_cro_numero: String,
    pub professional_cro_uf: String,
    pub epao_cro_registration: String,
    pub cnes: String,
    pub rt_name: String,
    pub rt_cro_numero: String,
    pub rt_cro_uf: String,
    /// Dados extras: responsável legal, especialidades, horário, cidade do foro etc.
    pub extra: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct PatientCfoExtraDto {
    pub nome_social: String,
    pub contato_emergencia_nome: String,
    pub contato_emergencia_parentesco: String,
    pub contato_emergencia_telefone: String,
    pub responsavel_parentesco: String,
    pub origem_indicacao: String,
    pub observacoes_clinicas: String,
    pub extra: Value,
}

// ---------------------------------------------------------------------------
// Anamnese CFO (17 blocos), inventário odontológico e declaração
// ---------------------------------------------------------------------------

/// Blocos da anamnese (chaves aceitas em `blocks`). O backend valida as chaves e os textos.
pub const ANAMNESIS_CFO_BLOCKS: [&str; 17] = [
    "identificacao",
    "queixa_principal",
    "historia_doenca_atual",
    "historia_odontologica",
    "historia_medica",
    "historia_cirurgica",
    "historia_familiar",
    "habitos",
    "condicoes_sistemicas",
    "medicamentos",
    "alergias",
    "doencas_infectocontagiosas",
    "gestacao",
    "avaliacao_risco",
    "exames_previos",
    "observacoes",
    "declaracao",
];

pub const ANAMNESIS_CFO_MODES: [&str; 2] = ["COMPLETE", "SUMMARY"];
pub const SIGNER_TYPES: [&str; 4] = ["PATIENT", "RESPONSIBLE", "PATIENT_RESPONSIBLE", "A_ROGO"];
pub const ANAMNESIS_BLOCK_VALUE_MAX: usize = 2000;
pub const ANAMNESIS_BLOCK_ITEMS_MAX: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnamnesisCfoInput {
    pub patient_id: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub blocks: Value,
    #[serde(default)]
    pub inventory: Value,
    #[serde(default)]
    pub declaration: Value,
    #[serde(default)]
    pub blood_pressure: String,
    #[serde(default)]
    pub chief_complaint: String,
    #[serde(default)]
    pub observations: String,
    #[serde(default)]
    pub signed_mode: String,
    #[serde(default)]
    pub signature_data: String,
    #[serde(default)]
    pub signer_type: String,
    #[serde(default)]
    pub signer_name: String,
    #[serde(default)]
    pub signer_document: String,
    #[serde(default)]
    pub prefilled_by_patient: bool,
}

// ---------------------------------------------------------------------------
// Exame físico / exame clínico e diagnóstico
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalExamInput {
    #[serde(default)]
    pub id: Option<String>,
    pub patient_id: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    pub exam_date: String,
    #[serde(default)]
    pub biotype: String,
    #[serde(default)]
    pub heart_rate_bpm: Option<i64>,
    #[serde(default)]
    pub blood_pressure: String,
    #[serde(default)]
    pub ambulation: String,
    #[serde(default)]
    pub emotional_state: String,
    #[serde(default)]
    pub facial_symmetry: String,
    #[serde(default)]
    pub lymph_nodes: String,
    #[serde(default)]
    pub extraoral: String,
    #[serde(default)]
    pub intraoral: String,
    #[serde(default)]
    pub occlusion_angle: String,
    #[serde(default)]
    pub anterior_guidance: String,
    #[serde(default)]
    pub laterality: String,
    #[serde(default)]
    pub occlusal_interferences: String,
    #[serde(default)]
    pub dtm: String,
    #[serde(default)]
    pub diagnosis: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub extra: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PhysicalExamDto {
    pub id: String,
    pub patient_id: String,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
    pub exam_date: String,
    pub biotype: String,
    pub heart_rate_bpm: Option<i64>,
    pub blood_pressure: String,
    pub ambulation: String,
    pub emotional_state: String,
    pub facial_symmetry: String,
    pub lymph_nodes: String,
    pub extraoral: String,
    pub intraoral: String,
    pub occlusion_angle: String,
    pub anterior_guidance: String,
    pub laterality: String,
    pub occlusal_interferences: String,
    pub dtm: String,
    pub diagnosis: String,
    pub notes: String,
    pub extra: Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClinicalDiagnosisInput {
    pub patient_id: String,
    #[serde(default)]
    pub physical_exam_id: Option<String>,
    #[serde(default)]
    pub dentist_id: Option<String>,
    pub description: String,
    #[serde(default)]
    pub cid: String,
    #[serde(default)]
    pub suspected_lesion: bool,
    #[serde(default)]
    pub referral_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClinicalDiagnosisDto {
    pub id: String,
    pub patient_id: String,
    pub physical_exam_id: Option<String>,
    pub dentist_id: Option<String>,
    pub description: String,
    pub cid: String,
    pub suspected_lesion: bool,
    pub referral_required: bool,
    pub created_by_name: Option<String>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// Anexos CFO 2–10 (registros estruturados + emissão em PDF)
// ---------------------------------------------------------------------------

pub const CFO_ANNEX_TYPES: [&str; 9] = [
    "CONTRACT",
    "TCLE",
    "COMPLEMENTARY_EXAMS",
    "IMAGING",
    "CERTIFICATE",
    "PRESCRIPTION",
    "REFERRAL",
    "DELIVERY_RECEIPT",
    "IMAGE_AUTHORIZATION",
];

pub const CFO_ANNEX_STATUSES: [&str; 5] = ["DRAFT", "ISSUED", "ACTIVE", "REVOKED", "CANCELLED"];

pub fn cfo_annex_type_label(annex_type: &str) -> &'static str {
    match annex_type {
        "CONTRACT" => "Contrato de prestação de serviços odontológicos (Anexo 2)",
        "TCLE" => "Termo de consentimento livre e esclarecido (Anexo 3)",
        "COMPLEMENTARY_EXAMS" => "Registro de exames complementares (Anexo 4)",
        "IMAGING" => "Registro de imagens, enceramentos e outros (Anexo 5)",
        "CERTIFICATE" => "Atestados e declarações (Anexo 6)",
        "PRESCRIPTION" => "Receitas (Anexo 7)",
        "REFERRAL" => "Encaminhamento e pareceres (Anexo 8)",
        "DELIVERY_RECEIPT" => "Recibos de entrega de documentos (Anexo 9)",
        "IMAGE_AUTHORIZATION" => "Autorização para uso de dados, imagens e voz (Anexo 10)",
        _ => "Anexo CFO",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CfoAnnexInput {
    #[serde(default)]
    pub id: Option<String>,
    pub patient_id: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    pub annex_type: String,
    #[serde(default)]
    pub title: String,
    /// Campos estruturados do anexo (validados pelo backend conforme o tipo).
    #[serde(default)]
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CfoAnnexIssueInput {
    pub id: String,
    /// `NONE`, `PAPER` ou `SCREEN`.
    #[serde(default)]
    pub signed_mode: String,
    #[serde(default)]
    pub signature_data: String,
    /// Assinatura do paciente/responsável (PNG data URL) quando assinado na tela.
    #[serde(default)]
    pub patient_signature_data: String,
    #[serde(default)]
    pub signer_type: String,
    #[serde(default)]
    pub signer_name: String,
    #[serde(default)]
    pub signer_document: String,
    #[serde(default)]
    pub witness_name: String,
    #[serde(default)]
    pub witness_document: String,
    #[serde(default)]
    pub fingerprint_collected: bool,
    /// Emissão em duas vias idênticas (padrão do Manual CFO).
    #[serde(default = "default_true_cfo")]
    pub two_copies: bool,
    /// Ciência explícita do alerta de alergia em prescrições (Anexo 7).
    #[serde(default)]
    pub allergy_acknowledged: bool,
}

fn default_true_cfo() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CfoAnnexDto {
    pub id: String,
    pub patient_id: String,
    pub patient_name: String,
    pub dentist_id: Option<String>,
    pub annex_type: String,
    pub annex_label: String,
    pub title: String,
    pub status: String,
    pub payload: Value,
    pub issued_document_id: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CfoAnnexRevokeInput {
    pub id: String,
    pub reason: String,
}

// ---------------------------------------------------------------------------
// Auditoria de acesso ao prontuário (LGPD) e cópia integral
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientAccessDto {
    pub id: String,
    pub timestamp: String,
    pub user_name: Option<String>,
    pub user_role: Option<String>,
    pub action: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientRecordExportInput {
    pub patient_id: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientRecordExportDto {
    pub document_id: Option<String>,
    pub file_name: String,
    pub path: Option<String>,
    pub size_bytes: i64,
    pub sha256: String,
    pub sections: Vec<String>,
    pub generated_at: String,
}

// ---------------------------------------------------------------------------
// Dados de modelos/descrições de anexos (editor separado do PDF final)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CfoAnnexTemplateDto {
    pub annex_type: String,
    pub label: String,
    pub description: String,
    /// Observações editoriais exibidas apenas na interface/editor — NUNCA impressas no PDF.
    pub editor_notes: Vec<String>,
    /// Campos esperados no `payload`.
    pub fields: Vec<CfoAnnexFieldDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CfoAnnexFieldDto {
    pub key: String,
    pub label: String,
    /// `text`, `textarea`, `date`, `bool`, `number`, `select`, `list`, `teeth`.
    pub kind: String,
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}

pub type JsonMap = BTreeMap<String, Value>;
