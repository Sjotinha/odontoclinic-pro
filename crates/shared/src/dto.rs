//! DTOs serializáveis trocados entre backend Rust e frontend via IPC.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ALLOWED_AUTO_LOCK_MINUTES: [u32; 6] = [1, 3, 5, 10, 15, 30];
pub const MIN_AUTO_LOCK_MINUTES: u32 = 1;
pub const MAX_AUTO_LOCK_MINUTES: u32 = 120;

// ---------------------------------------------------------------------------
// Bootstrap / sessão
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultUserDto {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LocalSettingsDto {
    pub auto_lock_minutes: u32,
    pub backup_on_exit: bool,
    pub backup_rotation: u32,
    pub last_backup_at: Option<String>,
    pub appearance: AppearanceSettings,
}

impl Default for LocalSettingsDto {
    fn default() -> Self {
        LocalAppSettings::default().to_dto()
    }
}

impl Default for LocalAppSettings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: 5,
            backup_on_exit: false,
            backup_rotation: 10,
            last_backup_at: None,
            appearance: AppearanceSettings::default(),
        }
    }
}

/// Conteúdo persistido em `data/settings.json` (preferências locais não sensíveis).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LocalAppSettings {
    pub auto_lock_minutes: u32,
    pub backup_on_exit: bool,
    pub backup_rotation: u32,
    pub last_backup_at: Option<String>,
    /// Aparência e personalização da interface (Fase 2). Ausente em arquivos antigos → padrão.
    pub appearance: AppearanceSettings,
}

impl LocalAppSettings {
    pub fn to_dto(&self) -> LocalSettingsDto {
        LocalSettingsDto {
            auto_lock_minutes: self.auto_lock_minutes,
            backup_on_exit: self.backup_on_exit,
            backup_rotation: self.backup_rotation,
            last_backup_at: self.last_backup_at.clone(),
            appearance: self.appearance.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicClinicDto {
    pub clinic_name: Option<String>,
    pub logo_asset: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapStatusDto {
    pub initialized: bool,
    pub db_exists: bool,
    pub vault_exists: bool,
    pub users: Vec<VaultUserDto>,
    pub clinic_name: Option<String>,
    pub settings: LocalSettingsDto,
    pub app_version: String,
    pub portable_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupInput {
    pub clinic_name: String,
    pub admin_name: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub load_demo_data: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupResult {
    pub recovery_code: String,
    pub clinic_name: String,
    pub username: String,
    #[serde(default)]
    pub demo_seed_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginInput {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionUserDto {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub dentist_id: Option<String>,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDto {
    pub authenticated: bool,
    pub user: Option<SessionUserDto>,
    pub timeout_minutes: u32,
    pub idle_seconds: i64,
    pub clinic_name: Option<String>,
    pub auto_lock_minutes_allowed: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoverAccessInput {
    pub recovery_code: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoverAccessResult {
    pub new_recovery_code: String,
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateLocalSettingsInput {
    #[serde(default)]
    pub auto_lock_minutes: Option<u32>,
    #[serde(default)]
    pub backup_on_exit: Option<bool>,
    #[serde(default)]
    pub backup_rotation: Option<u32>,
}

// ---------------------------------------------------------------------------
// Backup / remoção segura
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfoDto {
    pub file_name: String,
    pub created_at: String,
    pub size_bytes: u64,
    pub reason: String,
    pub clinic_name: Option<String>,
    pub db_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupListDto {
    pub backups: Vec<BackupInfoDto>,
    pub backup_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreBackupInput {
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreReportDto {
    pub restored_from: String,
    pub pre_restore_backup: Option<String>,
    pub integrity_ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeRemovalInput {
    #[serde(default = "default_true")]
    pub run_backup: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafeRemovalReportDto {
    pub backup_created: Option<String>,
    pub integrity_ok: bool,
    pub db_closed: bool,
    pub instance_lock_released: bool,
    pub volume_ejected: bool,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Auditoria
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogDto {
    pub id: String,
    pub timestamp_utc: String,
    pub timestamp_br: String,
    pub user_id: Option<String>,
    pub user_role: Option<String>,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub summary: String,
    pub before_json: Option<String>,
    pub after_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditListDto {
    pub events: Vec<AuditLogDto>,
    pub limit: u32,
}

// ---------------------------------------------------------------------------
// Informações técnicas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfoDto {
    pub app_version: String,
    pub portable_root: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub backup_dir: String,
    pub db_path: String,
    pub cipher_version: Option<String>,
    pub instance_lock_path: String,
    pub webview2_fixed_runtime: bool,
}

/// Diagnóstico técnico (perfil Técnico/QA): caminhos, banco criptografado, integridade e backups.
/// Não contém dados clinicos nem PII.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemDiagnosticsDto {
    pub app_version: String,
    pub checked_at: String,
    pub portable_root: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub backup_dir: String,
    pub db_path: String,
    pub cipher_version: Option<String>,
    pub db_open: bool,
    pub db_size_bytes: u64,
    pub integrity_ok: bool,
    pub integrity_message: String,
    pub backups_count: usize,
    pub last_backup_at: Option<String>,
    pub last_backup_file: Option<String>,
    pub webview2_fixed_runtime: bool,
}

// ---------------------------------------------------------------------------
// Aparência e personalização (Fase 2) — persistidas em data/settings.json
// ---------------------------------------------------------------------------

pub const APPEARANCE_THEMES: [&str; 3] = ["light", "dark", "system"];
pub const APPEARANCE_PALETTES: [&str; 7] = [
    "azul-clinico",
    "verde-saude",
    "roxo-bemestar",
    "coral-odonto",
    "grafite",
    "areia",
    "personalizada",
];
pub const APPEARANCE_FONTS: [&str; 3] = ["inter", "plus-jakarta", "dm-sans"];
pub const APPEARANCE_DENSITIES: [&str; 2] = ["comfortable", "compact"];
pub const APPEARANCE_RADII: [&str; 3] = ["sm", "md", "lg"];
pub const APPEARANCE_MOTIONS: [&str; 3] = ["full", "subtle", "off"];

/// Widgets do painel (a ordem do array define a ordem de exibição).
pub const DASHBOARD_WIDGET_IDS: [&str; 7] = [
    "welcome",
    "indicators",
    "finance_overview",
    "quick_actions",
    "recent_activity",
    "patients_overview",
    "device_data",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DashboardWidgetPref {
    pub id: String,
    pub visible: bool,
}

impl Default for DashboardWidgetPref {
    fn default() -> Self {
        Self { id: String::new(), visible: true }
    }
}

fn default_dashboard_widgets() -> Vec<DashboardWidgetPref> {
    DASHBOARD_WIDGET_IDS
        .iter()
        .map(|id| DashboardWidgetPref { id: (*id).to_string(), visible: true })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub palette: String,
    pub custom_primary: String,
    pub custom_accent: String,
    pub font: String,
    pub density: String,
    pub radius: String,
    pub motion: String,
    pub sidebar_collapsed: bool,
    pub dashboard_widgets: Vec<DashboardWidgetPref>,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            palette: "azul-clinico".to_string(),
            custom_primary: "#2563EB".to_string(),
            custom_accent: "#0D9488".to_string(),
            font: "inter".to_string(),
            density: "comfortable".to_string(),
            radius: "md".to_string(),
            motion: "full".to_string(),
            sidebar_collapsed: false,
            dashboard_widgets: default_dashboard_widgets(),
        }
    }
}

// ---------------------------------------------------------------------------
// Clínica (Fase 2)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct ClinicAddressDto {
    pub cep: String,
    pub logradouro: String,
    pub numero: String,
    pub complemento: String,
    pub bairro: String,
    pub cidade: String,
    pub uf: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ClinicAgendaDto {
    /// Horário de início do expediente (HH:MM, horário de Brasília).
    pub day_start: String,
    /// Horário de término do expediente (HH:MM, horário de Brasília).
    pub day_end: String,
    /// Duração da grade em minutos (10 a 120, múltiplo de 5).
    pub slot_minutes: u32,
    /// Dias de funcionamento: 0 = domingo … 6 = sábado.
    pub work_days: Vec<u8>,
    /// Início do intervalo (almoço/pausa) em HH:MM; vazio = sem intervalo.
    #[serde(default)]
    pub break_start: String,
    /// Fim do intervalo (almoço/pausa) em HH:MM; vazio = sem intervalo.
    #[serde(default)]
    pub break_end: String,
}

impl Default for ClinicAgendaDto {
    fn default() -> Self {
        Self {
            day_start: "08:00".into(),
            day_end: "18:00".into(),
            slot_minutes: 30,
            work_days: vec![1, 2, 3, 4, 5],
            break_start: String::new(),
            break_end: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ClinicSettingsDto {
    pub razao_social: String,
    pub nome_fantasia: String,
    pub cnpj_cpf: String,
    pub cro_cl: String,
    pub telefone: String,
    pub whatsapp: String,
    pub email: String,
    pub site: String,
    pub instagram: String,
    pub rodape_pdf: String,
    pub cor_pdf_hex: String,
    pub endereco: ClinicAddressDto,
    pub agenda: ClinicAgendaDto,
}

impl Default for ClinicSettingsDto {
    fn default() -> Self {
        Self {
            razao_social: String::new(),
            nome_fantasia: String::new(),
            cnpj_cpf: String::new(),
            cro_cl: String::new(),
            telefone: String::new(),
            whatsapp: String::new(),
            email: String::new(),
            site: String::new(),
            instagram: String::new(),
            rodape_pdf: String::new(),
            cor_pdf_hex: "#2563EB".into(),
            endereco: ClinicAddressDto::default(),
            agenda: ClinicAgendaDto::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Dentistas e cadeiras (Fase 2)
// ---------------------------------------------------------------------------

fn default_agenda_color() -> String {
    "#2563EB".to_string()
}
fn default_chair_color() -> String {
    "#0D9488".to_string()
}
fn default_commission_basis() -> String {
    "CASH".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DentistDto {
    pub id: String,
    pub nome: String,
    pub cro_numero: String,
    pub cro_uf: String,
    pub especialidade: String,
    pub telefone: String,
    pub email: String,
    pub agenda_color: String,
    pub default_commission_bps: i64,
    pub commission_basis: String,
    pub deduct_lab_fee: bool,
    pub deduct_card_fee: bool,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DentistInput {
    #[serde(default)]
    pub id: Option<String>,
    pub nome: String,
    #[serde(default)]
    pub cro_numero: String,
    #[serde(default)]
    pub cro_uf: String,
    #[serde(default)]
    pub especialidade: String,
    #[serde(default)]
    pub telefone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default = "default_agenda_color")]
    pub agenda_color: String,
    /// Comissão padrão em pontos-base (0 a 10000; 3000 = 30%).
    #[serde(default)]
    pub default_commission_bps: i64,
    /// `CASH` (regime de caixa) ou `COMPETENCE` (por competência).
    #[serde(default = "default_commission_basis")]
    pub commission_basis: String,
    #[serde(default)]
    pub deduct_lab_fee: bool,
    #[serde(default)]
    pub deduct_card_fee: bool,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChairDto {
    pub id: String,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChairInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default = "default_chair_color")]
    pub color: String,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default = "default_true")]
    pub active: bool,
}

// ---------------------------------------------------------------------------
// Usuários (administração — Fase 2)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdminUserDto {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
    pub active: bool,
    pub is_self: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateUserInput {
    pub display_name: String,
    pub username: String,
    pub role: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateUserInput {
    pub id: String,
    pub display_name: String,
    pub role: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    pub active: bool,
    /// Obrigatória ao ativar um usuário inativo ou ao redefinir a senha.
    #[serde(default)]
    pub new_password: Option<String>,
}

// ---------------------------------------------------------------------------
// Pacientes e alertas (Fase 2)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientAlertDto {
    pub id: String,
    pub patient_id: String,
    pub tipo: String,
    pub descricao: String,
    pub severidade: String,
    pub ativo: bool,
    pub source: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientInput {
    #[serde(default)]
    pub id: Option<String>,
    pub nome_completo: String,
    #[serde(default)]
    pub nome_social: String,
    #[serde(default)]
    pub cpf: String,
    #[serde(default)]
    pub rg: String,
    #[serde(default)]
    pub data_nascimento: String,
    #[serde(default)]
    pub sexo: String,
    #[serde(default)]
    pub estado_civil: String,
    #[serde(default)]
    pub profissao: String,
    #[serde(default)]
    pub telefone: String,
    #[serde(default)]
    pub whatsapp: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub cep: String,
    #[serde(default)]
    pub logradouro: String,
    #[serde(default)]
    pub numero: String,
    #[serde(default)]
    pub complemento: String,
    #[serde(default)]
    pub bairro: String,
    #[serde(default)]
    pub cidade: String,
    #[serde(default)]
    pub uf: String,
    #[serde(default)]
    pub responsavel_nome: String,
    #[serde(default)]
    pub responsavel_cpf: String,
    #[serde(default)]
    pub responsavel_telefone: String,
    #[serde(default)]
    pub price_table_id: Option<String>,
    #[serde(default)]
    pub origem: String,
    #[serde(default)]
    pub notas_administrativas: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientDto {
    pub id: String,
    pub nome_completo: String,
    pub nome_social: Option<String>,
    pub cpf: Option<String>,
    pub rg: Option<String>,
    pub data_nascimento: Option<String>,
    pub sexo: Option<String>,
    pub estado_civil: Option<String>,
    pub profissao: Option<String>,
    pub telefone: Option<String>,
    pub whatsapp: Option<String>,
    pub email: Option<String>,
    pub cep: Option<String>,
    pub logradouro: Option<String>,
    pub numero: Option<String>,
    pub complemento: Option<String>,
    pub bairro: Option<String>,
    pub cidade: Option<String>,
    pub uf: Option<String>,
    pub responsavel_nome: Option<String>,
    pub responsavel_cpf: Option<String>,
    pub responsavel_telefone: Option<String>,
    pub price_table_id: Option<String>,
    pub price_table_name: Option<String>,
    pub origem: Option<String>,
    pub notas_administrativas: Option<String>,
    pub active: bool,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub alerts: Vec<PatientAlertDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientSummaryDto {
    pub id: String,
    pub nome_completo: String,
    pub nome_social: Option<String>,
    pub cpf: Option<String>,
    pub data_nascimento: Option<String>,
    pub telefone: Option<String>,
    pub whatsapp: Option<String>,
    pub email: Option<String>,
    pub price_table_id: Option<String>,
    pub price_table_name: Option<String>,
    pub active: bool,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub alert_count: i64,
    pub critical_alert_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientListDto {
    pub items: Vec<PatientSummaryDto>,
    pub total: i64,
    pub active_total: i64,
    pub archived_total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientFilter {
    #[serde(default)]
    pub query: String,
    /// `active` (padrão), `archived` ou `all`.
    #[serde(default)]
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientAlertInput {
    #[serde(default)]
    pub id: Option<String>,
    pub patient_id: String,
    pub tipo: String,
    pub descricao: String,
    pub severidade: String,
    #[serde(default = "default_true")]
    pub ativo: bool,
}

// ---------------------------------------------------------------------------
// Tabelas de preço e procedimentos (Fase 2)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceTableDto {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub table_type: String,
    pub active: bool,
    pub is_default: bool,
    pub item_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceTableInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(rename = "type")]
    pub table_type: String,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceTableItemDto {
    pub id: String,
    pub price_table_id: String,
    pub procedure_id: String,
    pub procedure_name: String,
    pub procedure_category: String,
    pub procedure_code: Option<String>,
    pub default_duration_min: i64,
    pub price_cents: i64,
    pub lab_cost_cents: Option<i64>,
    pub commission_override_bps: Option<i64>,
    pub active: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceTableDetailDto {
    pub table: PriceTableDto,
    pub items: Vec<PriceTableItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PriceTableItemInput {
    pub table_id: String,
    pub procedure_id: String,
    pub price_cents: i64,
    #[serde(default)]
    pub lab_cost_cents: Option<i64>,
    #[serde(default)]
    pub commission_override_bps: Option<i64>,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcedureDto {
    pub id: String,
    pub category: String,
    pub code: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub default_duration_min: i64,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcedureInput {
    #[serde(default)]
    pub id: Option<String>,
    pub category: String,
    #[serde(default)]
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub default_duration_min: i64,
    #[serde(default = "default_true")]
    pub active: bool,
}

// ---------------------------------------------------------------------------
// Painel (Fase 2)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DashboardSummaryDto {
    pub patients_active: i64,
    pub patients_archived: i64,
    pub dentists_active: i64,
    pub users_active: i64,
    pub chairs_active: i64,
    pub procedures_active: i64,
    pub price_tables_active: i64,
    pub appointments_today: i64,
    pub alerts_critical: i64,
    // Fase 6: indicadores financeiros e de estoque (fonte de verdade no backend).
    pub receivables_open_count: i64,
    pub receivables_open_cents: i64,
    pub receivables_overdue_count: i64,
    pub receivables_overdue_cents: i64,
    pub received_today_cents: i64,
    pub expenses_pending_count: i64,
    pub expenses_pending_cents: i64,
    pub cash_open: bool,
    pub commissions_ready_cents: i64,
    pub inventory_low_count: i64,
    pub inventory_expired_count: i64,
    pub inventory_value_cents: i64,
}

// ---------------------------------------------------------------------------
// Agenda interativa (Fase 3)
// ---------------------------------------------------------------------------

pub const APPOINTMENT_MIN_DURATION_MIN: i64 = 5;
pub const APPOINTMENT_MAX_DURATION_MIN: i64 = 600;
pub const APPOINTMENT_DURATION_STEP_MIN: i64 = 5;
/// Maior intervalo aceito em uma consulta de agenda (usado na consulta de sobreposição).
pub const AGENDA_MAX_QUERY_RANGE_DAYS: i64 = 62;

pub const APPOINTMENT_STATUSES: [&str; 7] = [
    "AGENDADO",
    "CONFIRMADO",
    "AGUARDANDO",
    "EM_ATENDIMENTO",
    "CONCLUIDO",
    "FALTOU",
    "CANCELADO",
];

pub fn appointment_status_label(status: &str) -> &'static str {
    match status {
        "AGENDADO" => "Agendado",
        "CONFIRMADO" => "Confirmado",
        "AGUARDANDO" => "Aguardando",
        "EM_ATENDIMENTO" => "Em atendimento",
        "CONCLUIDO" => "Concluído",
        "FALTOU" => "Faltou",
        "CANCELADO" => "Cancelado",
        _ => "Desconhecido",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgendaFilter {
    /// Data inicial no fuso America/Sao_Paulo (AAAA-MM-DD).
    pub from_date: String,
    /// Data final inclusiva no fuso America/Sao_Paulo (AAAA-MM-DD).
    pub to_date: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub chair_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgendaProcedureDto {
    pub id: String,
    pub category: String,
    pub code: Option<String>,
    pub name: String,
    pub default_duration_min: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgendaMetaDto {
    pub clinic_agenda: ClinicAgendaDto,
    pub today: String,
    pub now_utc: String,
    pub server_time: String,
    pub dentists: Vec<DentistDto>,
    pub chairs: Vec<ChairDto>,
    pub procedures: Vec<AgendaProcedureDto>,
    pub can_manage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppointmentDto {
    pub id: String,
    pub patient_id: String,
    pub patient_name: String,
    pub patient_whatsapp: Option<String>,
    pub patient_phone: Option<String>,
    pub patient_alert_count: i64,
    pub patient_critical_alerts: i64,
    pub dentist_id: String,
    pub dentist_name: String,
    pub dentist_color: String,
    pub chair_id: Option<String>,
    pub chair_name: Option<String>,
    pub chair_color: Option<String>,
    pub procedure_id: Option<String>,
    pub procedure_label: Option<String>,
    pub start_at: String,
    pub end_at: String,
    pub duration_min: i64,
    pub status: String,
    pub fit_in: bool,
    pub notes: Option<String>,
    pub cancel_reason: Option<String>,
    /// Calculado no backend: sobreposição com outro agendamento, bloqueio ou fora do expediente.
    pub has_conflict: bool,
    /// Faltas consecutivas do paciente antes desta consulta (0 = sem faltas recentes).
    #[serde(default)]
    pub missed_streak: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppointmentInput {
    #[serde(default)]
    pub id: Option<String>,
    pub patient_id: String,
    pub dentist_id: String,
    #[serde(default)]
    pub chair_id: Option<String>,
    #[serde(default)]
    pub procedure_id: Option<String>,
    #[serde(default)]
    pub procedure_label: String,
    /// Data local (America/Sao_Paulo) AAAA-MM-DD.
    pub date: String,
    /// Hora local (America/Sao_Paulo) HH:MM.
    pub start_time: String,
    pub duration_min: i64,
    /// Usado somente na criação (AGENDADO quando vazio). Alterações usam `appointment_set_status`.
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub fit_in: bool,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppointmentConflictDto {
    /// `PATIENT`, `DENTIST`, `CHAIR` ou `OUTSIDE_HOURS`.
    pub kind: String,
    pub id: String,
    pub label: String,
    pub start_time: String,
    pub end_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaveAppointmentResult {
    pub appointment: AppointmentDto,
    pub conflicts: Vec<AppointmentConflictDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppointmentStatusInput {
    pub id: String,
    pub status: String,
    #[serde(default)]
    pub reason: String,
}

/// Registro do uso de mensagem de WhatsApp na consulta, com resposta explícita
/// à pergunta "Marcar consulta como confirmada?" (o status nunca muda sozinho).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppointmentWhatsappInput {
    pub appointment_id: String,
    /// Modelo usado (opcional; mensagem personalizada = ausente).
    #[serde(default)]
    pub template_id: Option<String>,
    /// CONFIRMACAO | LEMBRETE | REAGENDAMENTO
    #[serde(default)]
    pub kind: String,
    /// OPEN (abriu o WhatsApp) | COPY (copiou o link) | LINK (gerou link)
    #[serde(default)]
    pub channel: String,
    /// true = marcar a consulta como CONFIRMADO; false = apenas registrar.
    #[serde(default)]
    pub mark_confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppointmentHistoryDto {
    pub id: String,
    pub appointment_id: String,
    pub action: String,
    pub from_status: Option<String>,
    pub to_status: Option<String>,
    pub summary: String,
    pub changed_by_name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleBlockDto {
    pub id: String,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
    pub chair_id: Option<String>,
    pub chair_name: Option<String>,
    pub title: String,
    pub start_at: String,
    pub end_at: String,
    pub start_date: String,
    pub start_time: String,
    pub end_date: String,
    pub end_time: String,
    pub recurrence: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleBlockInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub chair_id: Option<String>,
    pub title: String,
    pub start_date: String,
    pub start_time: String,
    #[serde(default)]
    pub end_date: String,
    pub end_time: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub recurrence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgendaListDto {
    pub appointments: Vec<AppointmentDto>,
    pub blocks: Vec<ScheduleBlockDto>,
    pub meta: AgendaMetaDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WhatsappLinkDto {
    pub url: String,
    pub phone: String,
}

/// Registro de uso de mensagem de WhatsApp na ficha do paciente (auditado).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatientWhatsappInput {
    pub patient_id: String,
    /// OPEN (abriu o WhatsApp) | COPY (copiou o link) | LINK (gerou link)
    #[serde(default)]
    pub channel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatientWhatsappResultDto {
    pub patient_id: String,
    pub patient_name: String,
    pub phone: String,
    pub message: String,
    pub url: String,
}

// ---------------------------------------------------------------------------
// Prontuário (Fase 4): anamnese, odontograma, orçamentos e evolução clínica
// ---------------------------------------------------------------------------

pub const ANAMNESIS_SIGNED_MODES: [&str; 3] = ["NONE", "PAPER", "SCREEN"];
pub const ANAMNESIS_CHIEF_COMPLAINT_MAX: usize = 500;
pub const ANAMNESIS_TEXT_ANSWER_MAX: usize = 2000;
pub const ANAMNESIS_OBSERVATIONS_MAX: usize = 2000;
pub const ANAMNESIS_PRESSURE_MAX: usize = 20;
/// Limite do data URL PNG da assinatura desenhada na tela (caracteres).
pub const ANAMNESIS_SIGNATURE_MAX_CHARS: usize = 800_000;
pub const ANAMNESIS_SIGNATURE_MAX_BYTES: usize = 500_000;

/// Perguntas booleanas da anamnese estruturada (chaves de `answers`).
pub const ANAMNESIS_BOOL_QUESTIONS: [&str; 15] = [
    "alergias",
    "medicamentos_em_uso",
    "doencas_sistemicas",
    "cirurgias_previas",
    "cardiopatia",
    "hipertensao",
    "diabetes",
    "gestante",
    "tabagismo",
    "etilismo",
    "anticoagulante",
    "asma",
    "epilepsia",
    "hepatite",
    "hiv",
];

/// Perguntas textuais da anamnese estruturada (chaves de `answers`).
pub const ANAMNESIS_TEXT_QUESTIONS: [&str; 5] = [
    "alergias_descricao",
    "medicamentos_descricao",
    "doencas_descricao",
    "cirurgias_descricao",
    "outras_informacoes",
];

/// Pares (pergunta booleana, descrição obrigatória quando verdadeira).
pub const ANAMNESIS_DESCRIPTION_PAIRS: [(&str, &str); 4] = [
    ("alergias", "alergias_descricao"),
    ("medicamentos_em_uso", "medicamentos_descricao"),
    ("doencas_sistemicas", "doencas_descricao"),
    ("cirurgias_previas", "cirurgias_descricao"),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnamnesisDto {
    pub id: String,
    pub patient_id: String,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
    pub answers: serde_json::Value,
    pub blood_pressure: Option<String>,
    /// Frequência cardíaca (bpm) na anamnese legada (opcional).
    #[serde(default)]
    pub heart_rate_bpm: Option<i64>,
    pub chief_complaint: String,
    pub observations: Option<String>,
    pub signed_mode: String,
    pub signed_at: Option<String>,
    pub signature_data: Option<String>,
    pub content_sha256: String,
    pub created_at: String,
    /// `COMPLETE` ou `SUMMARY`.
    pub mode: String,
    /// 17 blocos da anamnese CFO.
    pub blocks: serde_json::Value,
    /// Inventário odontológico estruturado.
    pub inventory: serde_json::Value,
    /// Declaração de veracidade e dados do signatário.
    pub declaration: serde_json::Value,
    /// Metadados de assinatura (capacidade civil, signatário, testemunha).
    pub signature_meta: serde_json::Value,
    pub prefilled_by_patient: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnamnesisInput {
    pub patient_id: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    /// Objeto JSON com as chaves de `ANAMNESIS_BOOL_QUESTIONS` e `ANAMNESIS_TEXT_QUESTIONS`.
    #[serde(default)]
    pub answers: serde_json::Value,
    #[serde(default)]
    pub blood_pressure: String,
    /// Frequência cardíaca (bpm), opcional; quando informada deve estar entre 20 e 260.
    #[serde(default)]
    pub heart_rate_bpm: Option<i64>,
    pub chief_complaint: String,
    #[serde(default)]
    pub observations: String,
    /// `NONE` (rascunho), `PAPER` (termo assinado em papel) ou `SCREEN` (assinatura na tela).
    #[serde(default)]
    pub signed_mode: String,
    /// Data URL PNG (`data:image/png;base64,...`) quando `signed_mode = SCREEN`.
    #[serde(default)]
    pub signature_data: String,
}

// ---- Odontograma ----

pub const ODONTOGRAM_CONDITIONS: [&str; 50] = [
    "SADIO",
    "CARIE",
    "CARIE_CERVICAL",
    "CARIE_RECIDIVANTE",
    "RESTAURACAO",
    "RESTAURACAO_DEFICIENTE",
    "RESTAURACAO_PLANEJADA",
    "RESTAURACAO_PROVISORIA",
    "SELANTE",
    "DESGASTE",
    "FRATURA",
    "FACETA",
    "ENDODONTIA",
    "ENDODONTIA_INDICADA",
    "RETRATAMENTO_ENDODONTICO",
    "NECROSE_PULPAR",
    "PULPOTOMIA",
    "PINO",
    "LESAO_PERIAPICAL",
    "FISTULA",
    "FRATURA_RADICULAR",
    "APICECTOMIA",
    "IMPLANTE",
    "COROA",
    "COROA_PROVISORIA",
    "PONTE_PILAR",
    "PONTICO",
    "CONECTOR",
    "PPR",
    "PT",
    "ORTODONTIA",
    "CONTENCAO",
    "GIROVERSIA",
    "INCLINACAO_MESIAL",
    "INCLINACAO_DISTAL",
    "EXTRUSAO",
    "INTRUSAO",
    "DIASTEMA",
    "APINHAMENTO",
    "MOBILIDADE",
    "RECESSAO_GENGIVAL",
    "LESAO_FURCA",
    "SANGRAMENTO_PERIODONTAL",
    "INCLUSO",
    "SEMI_INCLUSO",
    "RAIZ_RESIDUAL",
    "EXODONTIA_INDICADA",
    "EXODONTIA",
    "AUSENTE",
    "OUTRO",
];

pub fn odontogram_condition_label(condition: &str) -> &'static str {
    match condition {
        "SADIO" => "Hígido",
        "CARIE" => "Cárie",
        "CARIE_CERVICAL" => "Cárie cervical",
        "CARIE_RECIDIVANTE" => "Cárie recidivante",
        "RESTAURACAO" => "Restauração",
        "RESTAURACAO_DEFICIENTE" => "Restauração deficiente",
        "RESTAURACAO_PLANEJADA" => "Restauração planejada",
        "RESTAURACAO_PROVISORIA" => "Restauração provisória",
        "SELANTE" => "Selante",
        "DESGASTE" => "Desgaste",
        "FRATURA" => "Fratura",
        "FACETA" => "Faceta",
        "ENDODONTIA" => "Tratamento endodôntico",
        "ENDODONTIA_INDICADA" => "Endodontia indicada",
        "RETRATAMENTO_ENDODONTICO" => "Retratamento endodôntico",
        "NECROSE_PULPAR" => "Necrose pulpar",
        "PULPOTOMIA" => "Pulpotomia",
        "PINO" => "Pino intrarradicular",
        "LESAO_PERIAPICAL" => "Lesão periapical",
        "FISTULA" => "Fístula",
        "FRATURA_RADICULAR" => "Fratura radicular",
        "APICECTOMIA" => "Apicectomia",
        "IMPLANTE" => "Implante",
        "COROA" => "Coroa",
        "COROA_PROVISORIA" => "Coroa provisória",
        "PONTE_PILAR" => "Pilar de ponte",
        "PONTICO" => "Pôntico",
        "CONECTOR" => "Conector",
        "PPR" => "Prótese parcial removível",
        "PT" => "Prótese total",
        "ORTODONTIA" => "Ortodontia",
        "CONTENCAO" => "Contenção",
        "GIROVERSIA" => "Giroversia",
        "INCLINACAO_MESIAL" => "Inclinação mesial",
        "INCLINACAO_DISTAL" => "Inclinação distal",
        "EXTRUSAO" => "Extrusão",
        "INTRUSAO" => "Intrusão",
        "DIASTEMA" => "Diastema",
        "APINHAMENTO" => "Apinhamento",
        "MOBILIDADE" => "Mobilidade",
        "RECESSAO_GENGIVAL" => "Recessão gengival",
        "LESAO_FURCA" => "Lesão de furca",
        "SANGRAMENTO_PERIODONTAL" => "Sangramento periodontal",
        "INCLUSO" => "Incluso",
        "SEMI_INCLUSO" => "Semi-incluso",
        "RAIZ_RESIDUAL" => "Raiz residual",
        "EXODONTIA_INDICADA" => "Exodontia indicada",
        "EXODONTIA" => "Exodontia realizada",
        "AUSENTE" => "Ausente",
        "OUTRO" => "Outra alteração",
        _ => "Desconhecida",
    }
}

pub const ODONTOGRAM_PHASES: [&str; 3] = ["INITIAL", "PLANNED", "EXECUTED"];
pub const ODONTOGRAM_LAYERS: [&str; 6] = [
    "PRESENCE",
    "ROOT_ENDO",
    "IMPLANT",
    "CORONAL_FACE",
    "PROSTHESIS",
    "ORTHO_PERIO",
];
pub const ODONTOGRAM_TARGET_PARTS: [&str; 17] = [
    "WHOLE", "V", "L", "P", "M", "D", "O", "I", "CERVICAL", "ROOT_MV", "ROOT_DV", "ROOT_P", "ROOT_M",
    "ROOT_D", "ROOT_V", "ROOT_L", "ROOT_ALL",
];
pub const ODONTOGRAM_IMPLANT_STATES: [&str; 6] = [
    "PLANNED",
    "SUBMERGED",
    "HEALING_ABUTMENT",
    "PROVISIONAL_CROWN",
    "FINAL_CROWN",
    "PROTOCOL",
];
pub const ODONTOGRAM_ORIGINS: [&str; 2] = ["THIRD_PARTY", "CLINIC"];

pub fn odontogram_phase_label(value: &str) -> &'static str {
    match value {
        "INITIAL" => "Inicial",
        "PLANNED" => "Planejado",
        "EXECUTED" => "Executado",
        _ => "Desconhecido",
    }
}
pub fn odontogram_layer_label(value: &str) -> &'static str {
    match value {
        "PRESENCE" => "Presença",
        "ROOT_ENDO" => "Raiz / endodontia",
        "IMPLANT" => "Implante",
        "CORONAL_FACE" => "Coroa / faces",
        "PROSTHESIS" => "Prótese",
        "ORTHO_PERIO" => "Ortodontia / periodontia",
        _ => "Desconhecido",
    }
}
pub fn odontogram_target_label(value: &str) -> &'static str {
    match value {
        "WHOLE" => "Dente inteiro",
        "V" => "Vestibular",
        "L" => "Lingual",
        "P" => "Palatina",
        "M" => "Mesial",
        "D" => "Distal",
        "O" => "Oclusal",
        "I" => "Incisal",
        "CERVICAL" => "Cervical",
        "ROOT_MV" => "Raiz mesiovestibular",
        "ROOT_DV" => "Raiz distovestibular",
        "ROOT_P" => "Raiz palatina",
        "ROOT_M" => "Raiz mesial",
        "ROOT_D" => "Raiz distal",
        "ROOT_V" => "Raiz vestibular",
        "ROOT_L" => "Raiz lingual",
        "ROOT_ALL" => "Todas as raízes",
        _ => "Desconhecido",
    }
}
pub fn odontogram_implant_state_label(value: &str) -> &'static str {
    match value {
        "PLANNED" => "Implante planejado",
        "SUBMERGED" => "Implante submerso",
        "HEALING_ABUTMENT" => "Cicatrizador / componente de cicatrização",
        "PROVISIONAL_CROWN" => "Coroa provisória sobre implante",
        "FINAL_CROWN" => "Coroa final sobre implante",
        "PROTOCOL" => "Protocolo",
        _ => "Desconhecido",
    }
}
pub fn odontogram_origin_label(value: &str) -> &'static str {
    match value {
        "THIRD_PARTY" => "Informado por terceiro / outro serviço",
        "CLINIC" => "Registrado na clínica",
        _ => "Desconhecido",
    }
}
pub fn odontogram_entry_kind_label(value: &str) -> &'static str {
    match value {
        "ADDENDUM" => "Adendo / retificação",
        _ => "Registro base",
    }
}

/// Faces odontológicas aceitas (códigos canônicos usados no banco).
pub const ODONTOGRAM_SURFACES: [&str; 7] = ["V", "P", "L", "M", "D", "O", "I"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OdontogramBudgetLinkDto {
    pub item_id: String,
    pub budget_id: String,
    pub budget_code: String,
    pub budget_title: String,
    pub plan_name: String,
    pub procedure_name: String,
    pub tooth_code: Option<String>,
    pub surface: Option<String>,
    pub approval_status: String,
    pub execution_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OdontogramEntryDto {
    pub id: String,
    pub patient_id: String,
    /// `PERMANENT` ou `DECIDUOUS` (derivado do código FDI).
    pub dentition: String,
    pub scope: String,
    pub tooth_code: Option<String>,
    /// `None` = dente inteiro; caso contrário `V`, `P`, `L`, `M`, `D`, `O` ou `I`.
    pub surface: Option<String>,
    pub condition: String,
    pub notes: Option<String>,
    pub source_budget_item_id: Option<String>,
    pub recorded_by_name: Option<String>,
    pub recorded_at: String,
    pub is_current: bool,
    pub superseded_by_id: Option<String>,
    pub linked_items: Vec<OdontogramBudgetLinkDto>,
    /// `INITIAL`, `PLANNED` ou `EXECUTED`.
    pub phase: String,
    /// `PRESENCE`, `ROOT_ENDO`, `IMPLANT`, `CORONAL_FACE`, `PROSTHESIS` ou `ORTHO_PERIO`.
    pub layer: String,
    /// Alvo anatômico: `WHOLE`, face (`V`..`I`, `CERVICAL`) ou raiz (`ROOT_*`).
    pub target_part: String,
    pub material: Option<String>,
    pub implant_state: Option<String>,
    /// `THIRD_PARTY` ou `CLINIC`.
    pub origin: String,
    /// `BASE` ou `ADDENDUM`.
    pub entry_kind: String,
    pub amends_entry_id: Option<String>,
    pub reason: Option<String>,
    pub source_evolution_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OdontogramFreezeDto {
    pub patient_id: String,
    pub frozen_at: String,
    pub frozen_by_name: Option<String>,
    pub content_sha256: String,
    /// `true` quando o odontograma inicial está congelado (correções somente por adendo).
    pub frozen: bool,
    pub entries_count: i64,
    pub addendums_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OdontogramDto {
    pub patient_id: String,
    /// Registros atuais e histórico (`is_current` distingue), ordenados por dente/face e data.
    pub entries: Vec<OdontogramEntryDto>,
    /// Congelamento do odontograma inicial, quando existir.
    pub freeze: Option<OdontogramFreezeDto>,
    /// Descrição textual (editada pelo profissional ou gerada automaticamente).
    pub descriptive: String,
    /// `true` quando o descritivo salvo foi editado manualmente.
    pub descriptive_is_custom: bool,
    pub descriptive_updated_at: Option<String>,
    pub descriptive_updated_by_name: Option<String>,
    /// Política de assinatura e retenção do paciente (capacidade civil, FAQ 26/40).
    pub signature_policy: Option<SignaturePolicyDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramInput {
    pub patient_id: String,
    pub tooth_code: String,
    #[serde(default)]
    pub surface: String,
    pub condition: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub source_budget_item_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OdontogramApplyInput {
    pub item_id: String,
    pub condition: String,
    #[serde(default)]
    pub notes: String,
}

// ---- Orçamentos ----

pub const BUDGET_STATUSES: [&str; 6] = [
    "RASCUNHO",
    "ENVIADO",
    "APROVADO_TOTAL",
    "APROVADO_PARCIAL",
    "RECUSADO",
    "EXPIRADO",
];
pub const BUDGET_DECISIONS: [&str; 3] = ["APPROVED", "DEFERRED", "REJECTED"];
pub const BUDGET_MAX_INSTALLMENTS: i64 = 60;
pub const BUDGET_MAX_PRICE_CENTS: i64 = 100_000_000;
pub const BUDGET_MAX_DISCOUNT_CENTS: i64 = 100_000_000;

pub fn budget_status_label(status: &str) -> &'static str {
    match status {
        "RASCUNHO" => "Rascunho",
        "ENVIADO" => "Enviado",
        "APROVADO_TOTAL" => "Aprovado (total)",
        "APROVADO_PARCIAL" => "Aprovado (parcial)",
        "RECUSADO" => "Recusado",
        "EXPIRADO" => "Expirado",
        _ => "Desconhecido",
    }
}

pub fn budget_decision_label(decision: &str) -> &'static str {
    match decision {
        "APPROVED" => "Aprovado",
        "DEFERRED" => "Adiado",
        "REJECTED" => "Recusado",
        _ => "Pendente",
    }
}

fn default_one_i64() -> i64 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct BudgetFilter {
    pub patient_id: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetSummaryDto {
    pub id: String,
    pub code: String,
    pub patient_id: String,
    pub patient_name: String,
    pub dentist_id: String,
    pub dentist_name: String,
    pub title: String,
    pub status: String,
    pub valid_until: Option<String>,
    pub selected_plan_id: Option<String>,
    pub items_count: i64,
    /// Total do plano selecionado (com desconto global) ou o total aprovado.
    pub total_cents: i64,
    pub approved_total_cents: i64,
    pub approved_items_count: i64,
    pub created_at: String,
    pub updated_at: String,
    pub approved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetItemDto {
    pub id: String,
    pub plan_id: String,
    pub procedure_id: Option<String>,
    pub procedure_name: String,
    pub procedure_code: Option<String>,
    pub category: Option<String>,
    pub tooth_scope: Option<String>,
    pub tooth_code: Option<String>,
    pub surfaces: Vec<String>,
    pub unit_price_cents: i64,
    pub discount_cents: i64,
    pub net_cents: i64,
    pub lab_cost_cents: i64,
    pub dentist_id: String,
    pub dentist_name: Option<String>,
    pub execution_status: String,
    pub approval_status: String,
    pub odontogram_entry_id: Option<String>,
    pub odontogram_condition: Option<String>,
    pub notes: Option<String>,
    pub sort_order: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetPlanDto {
    pub id: String,
    pub budget_id: String,
    pub name: String,
    pub is_selected: bool,
    pub subtotal_cents: i64,
    pub discount_type: Option<String>,
    pub discount_value: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
    /// Parcela do desconto global do orçamento aplicada a este plano.
    pub budget_discount_cents: i64,
    /// `total_cents - budget_discount_cents`.
    pub final_total_cents: i64,
    pub installment_count: i64,
    /// Valor das parcelas (a primeira absorve o resto da divisão).
    pub installment_value_cents: i64,
    /// Valor da última parcela quando há resto (igual à parcela quando exato).
    pub last_installment_cents: i64,
    pub items_count: i64,
    pub approved_items_count: i64,
    /// Total aprovado proporcional aos itens aprovados (0 enquanto nenhum item for aprovado).
    pub approved_total_cents: i64,
    pub sort_order: i64,
    pub created_at: String,
    pub items: Vec<BudgetItemDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetEventDto {
    pub id: String,
    pub action: String,
    pub summary: String,
    pub user_name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetDto {
    pub id: String,
    pub code: String,
    pub patient_id: String,
    pub patient_name: String,
    pub dentist_id: String,
    pub dentist_name: String,
    pub price_table_id: String,
    pub price_table_name: String,
    pub title: String,
    pub status: String,
    pub global_discount_type: Option<String>,
    pub global_discount_value: i64,
    pub notes: Option<String>,
    pub valid_until: Option<String>,
    pub approved_plan_id: Option<String>,
    pub approved_total_cents: i64,
    pub approved_items_count: i64,
    pub decision_notes: Option<String>,
    pub approved_by_name: Option<String>,
    pub approved_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub plans: Vec<BudgetPlanDto>,
    pub history: Vec<BudgetEventDto>,
    pub can_edit: bool,
    pub can_approve: bool,
    pub can_manage: bool,
    pub can_odontogram: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetInput {
    #[serde(default)]
    pub id: Option<String>,
    pub patient_id: String,
    pub dentist_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    /// Data local `AAAA-MM-DD` (vazio = sem validade).
    #[serde(default)]
    pub valid_until: String,
    /// `FIXED` (centavos) ou `PERCENT` (pontos-base); ausente = sem desconto global.
    #[serde(default)]
    pub global_discount_type: Option<String>,
    #[serde(default)]
    pub global_discount_value: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetPlanInput {
    #[serde(default)]
    pub id: Option<String>,
    pub budget_id: String,
    pub name: String,
    #[serde(default)]
    pub discount_type: Option<String>,
    #[serde(default)]
    pub discount_value: i64,
    #[serde(default = "default_one_i64")]
    pub installment_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetItemInput {
    #[serde(default)]
    pub id: Option<String>,
    pub plan_id: String,
    pub procedure_id: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub unit_price_cents: Option<i64>,
    #[serde(default)]
    pub discount_cents: i64,
    #[serde(default)]
    pub tooth_code: String,
    #[serde(default)]
    pub surfaces: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetStatusInput {
    pub id: String,
    /// `ENVIADO`, `RASCUNHO`, `RECUSADO` ou `EXPIRADO`.
    pub status: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetApproveDecisionInput {
    pub item_id: String,
    /// `APPROVED`, `DEFERRED` ou `REJECTED`.
    pub decision: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetApproveInput {
    pub id: String,
    pub plan_id: String,
    pub decisions: Vec<BudgetApproveDecisionInput>,
    #[serde(default)]
    pub notes: String,
}

pub const BUDGET_EXECUTION_STATUSES: [&str; 4] = ["PENDING", "IN_PROGRESS", "COMPLETED", "CANCELLED"];

pub fn budget_execution_status_label(status: &str) -> &'static str {
    match status {
        "PENDING" => "Pendente",
        "IN_PROGRESS" => "Em andamento",
        "COMPLETED" => "Concluído",
        "CANCELLED" => "Cancelado",
        _ => "Desconhecido",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetItemExecutionInput {
    pub item_id: String,
    /// `PENDING`, `IN_PROGRESS`, `COMPLETED` ou `CANCELLED`.
    pub status: String,
}

// ---- Evolução clínica ----

pub const EVOLUTION_EDIT_WINDOW_HOURS: i64 = 24;
pub const EVOLUTION_DESCRIPTION_MAX: usize = 4000;
pub const EVOLUTION_MATERIALS_MAX: usize = 1000;
pub const EVOLUTION_TOOTH_SCOPE_MAX: usize = 120;
/// Máximo de itens na lista estruturada de materiais utilizados da evolução.
pub const EVOLUTION_MATERIALS_STRUCTURED_MAX: usize = 40;
pub const EVOLUTION_MATERIAL_NAME_MAX: usize = 120;
pub const EVOLUTION_MATERIAL_UNIT_MAX: usize = 20;
pub const EVOLUTION_MATERIAL_NOTES_MAX: usize = 200;

/// Item estruturado de material utilizado na evolução clínica.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvolutionMaterialDto {
    pub name: String,
    pub quantity: i64,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionInput {
    pub patient_id: String,
    #[serde(default)]
    pub dentist_id: String,
    #[serde(default)]
    pub appointment_id: Option<String>,
    #[serde(default)]
    pub tooth_scope: String,
    pub description: String,
    #[serde(default)]
    pub materials_used: String,
    /// Lista estruturada de materiais utilizados (nome, quantidade, unidade e observações).
    #[serde(default)]
    pub materials: Vec<EvolutionMaterialDto>,
    #[serde(default)]
    pub tooth_region: String,
    #[serde(default)]
    pub procedures_performed: String,
    #[serde(default)]
    pub intercurrences: String,
    #[serde(default)]
    pub guidance: String,
    #[serde(default)]
    pub exams_requested: String,
    #[serde(default)]
    pub justified_absence: bool,
    #[serde(default)]
    pub unjustified_absence: bool,
    #[serde(default)]
    pub patient_signature_mode: String,
    #[serde(default)]
    pub patient_signature_data: String,
    #[serde(default)]
    pub patient_signer_type: String,
    #[serde(default)]
    pub assistant_visto: String,
    /// Registros PLANEJADOS do odontograma que passam a EXECUTADO com esta evolução.
    #[serde(default)]
    pub planned_odontogram_entry_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionUpdateInput {
    pub id: String,
    #[serde(default)]
    pub tooth_scope: String,
    pub description: String,
    #[serde(default)]
    pub materials_used: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionAddendumInput {
    pub evolution_id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub materials_used: String,
    /// Lista estruturada de materiais utilizados (nome, quantidade, unidade e observações).
    #[serde(default)]
    pub materials: Vec<EvolutionMaterialDto>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub tooth_region: String,
    #[serde(default)]
    pub procedures_performed: String,
    #[serde(default)]
    pub intercurrences: String,
    #[serde(default)]
    pub guidance: String,
    #[serde(default)]
    pub exams_requested: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EvolutionDto {
    pub id: String,
    pub patient_id: String,
    pub dentist_id: String,
    pub dentist_name: Option<String>,
    pub appointment_id: Option<String>,
    pub tooth_scope: Option<String>,
    pub description: String,
    pub materials_used: Option<String>,
    /// Lista estruturada de materiais utilizados (vazia em registros legados).
    #[serde(default)]
    pub materials: Vec<EvolutionMaterialDto>,
    pub parent_evolution_id: Option<String>,
    pub locked_after_at: String,
    /// Registro salvo é imutável (FAQ 08): correções somente por retificação/adendo.
    pub is_locked: bool,
    pub can_edit: bool,
    pub can_add_addendum: bool,
    pub created_by_name: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub addendums: Vec<EvolutionDto>,
    pub tooth_region: Option<String>,
    pub procedures_performed: Option<String>,
    pub intercurrences: Option<String>,
    pub guidance: Option<String>,
    pub exams_requested: Option<String>,
    pub justified_absence: bool,
    pub unjustified_absence: bool,
    pub patient_signature_mode: String,
    pub patient_signer_type: String,
    pub has_patient_signature: bool,
    pub assistant_visto: Option<String>,
    pub retification_reason: Option<String>,
    pub is_retification: bool,
}

// ---------------------------------------------------------------------------
// Fase 5: motor PDF, documentos, assinaturas e WhatsApp
// ---------------------------------------------------------------------------

/// Categorias de modelo de documento (CHECK da tabela `document_templates`).
pub const DOCUMENT_CATEGORIES: [&str; 9] = [
    "POST_OP",
    "CONSENT_GENERAL",
    "CONSENT_SPECIFIC",
    "PRESCRIPTION",
    "PRESCRIPTION_CONTROLLED",
    "PRESCRIPTION_MAGISTRAL",
    "CERTIFICATE",
    "DECLARATION",
    "EXAM_ORDER",
];

/// Categorias de prescrição que exigem ciência do alerta de alergia quando o paciente possui alergias ativas.
pub const DOCUMENT_PRESCRIPTION_CATEGORIES: [&str; 3] = [
    "PRESCRIPTION",
    "PRESCRIPTION_CONTROLLED",
    "PRESCRIPTION_MAGISTRAL",
];

pub fn document_category_label(category: &str) -> &'static str {
    match category {
        "POST_OP" => "Pós-operatório",
        "CONSENT_GENERAL" => "Termo de consentimento geral",
        "CONSENT_SPECIFIC" => "Termo de consentimento específico",
        "PRESCRIPTION" => "Receituário simples",
        "PRESCRIPTION_CONTROLLED" => "Receituário de controle especial",
        "PRESCRIPTION_MAGISTRAL" => "Receituário magistral",
        "CERTIFICATE" => "Atestado",
        "DECLARATION" => "Declaração",
        "EXAM_ORDER" => "Pedido de exames",
        "ANAMNESIS" => "Anamnese",
        "CONTRACT" => "Contrato de prestação de serviços odontológicos",
        "TCLE" => "Termo de consentimento livre e esclarecido",
        "COMPLEMENTARY_EXAMS" => "Registro de exames complementares",
        "IMAGING" => "Registro de imagens, enceramentos e outros",
        "REFERRAL" => "Encaminhamento e parecer",
        "DELIVERY_RECEIPT" => "Recibo de entrega de documentos",
        "IMAGE_AUTHORIZATION" => "Autorização para uso de dados, imagens e voz",
        "ODONTOGRAM_PDF" => "Odontograma",
        "PATIENT_RECORD_COPY" => "Cópia integral do prontuário",
        "CERTIFICATE_ATTENDANCE" => "Declaração de comparecimento",
        "CERTIFICATE_WORK" => "Atestado odontológico",
        _ => "Documento",
    }
}

pub const DOCUMENT_TEMPLATE_TITLE_MAX: usize = 120;
pub const DOCUMENT_TEMPLATE_SPECIALTY_MAX: usize = 80;
pub const DOCUMENT_TEMPLATE_BODY_MAX: usize = 8000;
pub const DOCUMENT_VARIABLE_MAX: usize = 4000;
pub const DOCUMENT_TITLE_MAX: usize = 120;

/// Placeholders preenchidos automaticamente pelo backend a partir do paciente, clínica, dentista e data.
pub const DOCUMENT_AUTO_PLACEHOLDERS: [&str; 23] = [
    "paciente",
    "cpf",
    "rg",
    "nascimento",
    "idade",
    "endereco",
    "telefone",
    "whatsapp",
    "email",
    "clinica",
    "razao_social",
    "cnpj_clinica",
    "endereco_clinica",
    "telefone_clinica",
    "email_clinica",
    "site_clinica",
    "cidade_clinica",
    "dentista",
    "cro",
    "especialidade",
    "data",
    "data_extenso",
    "hora",
];

/// Placeholders livres preenchidos no formulário de emissão (`variables`).
pub const DOCUMENT_FREE_PLACEHOLDERS: [&str; 9] = [
    "procedimento",
    "dentes",
    "orientacoes",
    "conteudo",
    "medicamentos",
    "cid",
    "diagnostico",
    "afastamento",
    "observacoes",
];

pub const DOCUMENT_ALL_PLACEHOLDERS: [&str; 32] = [
    "paciente",
    "cpf",
    "rg",
    "nascimento",
    "idade",
    "endereco",
    "telefone",
    "whatsapp",
    "email",
    "clinica",
    "razao_social",
    "cnpj_clinica",
    "endereco_clinica",
    "telefone_clinica",
    "email_clinica",
    "site_clinica",
    "cidade_clinica",
    "dentista",
    "cro",
    "especialidade",
    "data",
    "data_extenso",
    "hora",
    "procedimento",
    "dentes",
    "orientacoes",
    "conteudo",
    "medicamentos",
    "cid",
    "diagnostico",
    "afastamento",
    "observacoes",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocumentTemplateDto {
    pub id: String,
    pub category: String,
    pub title: String,
    pub specialty: Option<String>,
    pub body_template: String,
    pub requires_signature: bool,
    pub is_default: bool,
    pub active: bool,
    /// Placeholders encontrados no corpo (para a interface montar o formulário).
    pub placeholders: Vec<String>,
    pub free_placeholders: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentTemplateInput {
    #[serde(default)]
    pub id: Option<String>,
    pub category: String,
    pub title: String,
    #[serde(default)]
    pub specialty: String,
    pub body_template: String,
    #[serde(default = "default_true")]
    pub requires_signature: bool,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AllergyAlertDto {
    pub id: String,
    pub tipo: String,
    pub descricao: String,
    pub severidade: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct DocumentFilter {
    #[serde(default)]
    pub patient_id: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    /// Data inicial (inclusive) no fuso local da clínica, formato `YYYY-MM-DD`.
    #[serde(default)]
    pub date_from: Option<String>,
    /// Data final (inclusive) no fuso local da clínica, formato `YYYY-MM-DD`.
    #[serde(default)]
    pub date_to: Option<String>,
    /// Situação da assinatura: `PAPER`, `SCREEN` ou `NONE`.
    #[serde(default)]
    pub signed_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IssuedDocumentSummaryDto {
    pub id: String,
    pub patient_id: String,
    pub patient_name: String,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
    pub appointment_id: Option<String>,
    pub template_id: Option<String>,
    pub category: String,
    pub title: String,
    pub signed_mode: String,
    pub signed_at: Option<String>,
    pub issued_at: String,
    pub issued_by_name: Option<String>,
    pub pdf_sha256: String,
    pub content_sha256: String,
    pub size_bytes: i64,
    /// Alergias ativas no momento da emissão (vazio quando não havia).
    pub allergy_alerts: Vec<AllergyAlertDto>,
    pub allergy_acknowledged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IssuedDocumentDto {
    pub id: String,
    pub patient_id: String,
    pub patient_name: String,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
    pub appointment_id: Option<String>,
    pub template_id: Option<String>,
    pub category: String,
    pub title: String,
    pub rendered_content: String,
    pub signed_mode: String,
    pub signed_at: Option<String>,
    pub issued_at: String,
    pub issued_by_name: Option<String>,
    pub pdf_sha256: String,
    pub content_sha256: String,
    pub size_bytes: i64,
    pub has_signature: bool,
    pub allergy_alerts: Vec<AllergyAlertDto>,
    pub allergy_acknowledged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IssuedDocumentPdfDto {
    pub id: String,
    pub file_name: String,
    /// PDF em base64 (para o visualizador interno via data URL).
    pub pdf_base64: String,
    pub size_bytes: i64,
    pub pdf_sha256: String,
    pub page_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedDocumentDto {
    pub file_name: String,
    pub path: String,
    pub size_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentPreviewInput {
    pub patient_id: String,
    pub template_id: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub appointment_id: Option<String>,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocumentPreviewDto {
    pub template_id: String,
    pub category: String,
    pub title: String,
    pub requires_signature: bool,
    pub rendered_content: String,
    pub allergy_alerts: Vec<AllergyAlertDto>,
    pub requires_allergy_ack: bool,
    pub free_placeholders: Vec<String>,
    pub patient_id: String,
    pub patient_name: String,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentIssueInput {
    pub patient_id: String,
    pub template_id: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub appointment_id: Option<String>,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// `NONE`, `PAPER` ou `SCREEN`.
    #[serde(default)]
    pub signed_mode: String,
    /// Data URL PNG (`data:image/png;base64,...`) quando `signed_mode = SCREEN`.
    #[serde(default)]
    pub signature_data: String,
    /// Ciência explícita do alerta de alergia em prescrições.
    #[serde(default)]
    pub allergy_acknowledged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnamnesisPdfInput {
    pub anamnesis_id: String,
}

// ---- WhatsApp templates ----

pub const WHATSAPP_TEMPLATE_CATEGORIES: [&str; 6] = [
    "CONFIRMACAO",
    "LEMBRETE",
    "REAGENDAMENTO",
    "ORCAMENTO",
    "POS_OPERATORIO",
    "GERAL",
];

pub fn whatsapp_template_category_label(category: &str) -> &'static str {
    match category {
        "CONFIRMACAO" => "Confirmação de consulta",
        "LEMBRETE" => "Lembrete de consulta",
        "REAGENDAMENTO" => "Reagendamento",
        "ORCAMENTO" => "Orçamento",
        "POS_OPERATORIO" => "Pós-operatório",
        "GERAL" => "Geral",
        _ => "Outro",
    }
}

pub const WHATSAPP_TEMPLATE_TITLE_MAX: usize = 80;
pub const WHATSAPP_TEMPLATE_BODY_MAX: usize = 1000;
pub const WHATSAPP_MESSAGE_MAX: usize = 1000;
pub const WHATSAPP_VARIABLE_MAX: usize = 300;

/// Placeholders aceitos nos modelos de WhatsApp.
pub const WHATSAPP_PLACEHOLDERS: [&str; 12] = [
    "paciente",
    "clinica",
    "dentista",
    "procedimento",
    "data",
    "hora",
    "endereco",
    "telefone",
    "whatsapp",
    "email",
    "data_extenso",
    "valor",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WhatsappTemplateDto {
    pub id: String,
    pub category: String,
    pub title: String,
    pub body_template: String,
    pub active: bool,
    pub sort_order: i64,
    pub placeholders: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhatsappTemplateInput {
    #[serde(default)]
    pub id: Option<String>,
    pub category: String,
    pub title: String,
    pub body_template: String,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhatsappRenderInput {
    #[serde(default)]
    pub template_id: Option<String>,
    /// Mensagem personalizada (usada quando `template_id` não é informado).
    #[serde(default)]
    pub body: String,
    pub patient_id: String,
    /// Sobrescreve o telefone do paciente (sanitizado e validado pelo backend).
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WhatsappRenderDto {
    pub template_id: Option<String>,
    pub patient_id: String,
    pub patient_name: String,
    pub message: String,
    /// Telefone normalizado no formato `55DDDNNNNNNNNN`.
    pub phone: String,
    pub url: String,
}

// ---------------------------------------------------------------------------
// Fase 6: financeiro, comissões, caixa e estoque
// ---------------------------------------------------------------------------

/// Limite superior técnico para valores monetários lançados na Fase 6 (R$ 1.000.000.000,00).
pub const FINANCE_MAX_AMOUNT_CENTS: i64 = 100_000_000_000;
pub const FINANCE_MAX_INSTALLMENTS: i64 = 60;

pub const RECEIVABLE_STATUSES: [&str; 5] = ["PENDING", "PARTIAL", "PAID", "OVERDUE", "CANCELLED"];

pub fn receivable_status_label(status: &str) -> &'static str {
    match status {
        "PENDING" => "Pendente",
        "PARTIAL" => "Parcial",
        "PAID" => "Pago",
        "OVERDUE" => "Vencido",
        "CANCELLED" => "Cancelado",
        _ => "Desconhecido",
    }
}

pub const EXPENSE_CATEGORIES: [&str; 9] = [
    "ALUGUEL",
    "SALARIOS",
    "MATERIAIS",
    "LABORATORIO",
    "MARKETING",
    "IMPOSTOS",
    "MANUTENCAO",
    "EQUIPAMENTOS",
    "OUTROS",
];

pub fn expense_category_label(category: &str) -> &'static str {
    match category {
        "ALUGUEL" => "Aluguel",
        "SALARIOS" => "Salários",
        "MATERIAIS" => "Materiais",
        "LABORATORIO" => "Laboratório",
        "MARKETING" => "Marketing",
        "IMPOSTOS" => "Impostos",
        "MANUTENCAO" => "Manutenção",
        "EQUIPAMENTOS" => "Equipamentos",
        "OUTROS" => "Outros",
        _ => "Outros",
    }
}

pub const EXPENSE_STATUSES: [&str; 3] = ["PENDING", "PAID", "CANCELLED"];

pub const EXPENSE_RECURRENCES: [&str; 4] = ["NONE", "MONTHLY", "WEEKLY", "YEARLY"];

pub fn expense_recurrence_label(recurrence: &str) -> &'static str {
    match recurrence {
        "MONTHLY" => "Mensal",
        "WEEKLY" => "Semanal",
        "YEARLY" => "Anual",
        _ => "Não recorrente",
    }
}

pub const CASH_SESSION_STATUSES: [&str; 2] = ["ABERTO", "FECHADO"];

pub const COMMISSION_STATUSES: [&str; 4] = ["PENDING", "READY", "PAID", "CANCELLED"];

pub fn commission_status_label(status: &str) -> &'static str {
    match status {
        "PENDING" => "Pendente",
        "READY" => "Disponível",
        "PAID" => "Pago",
        "CANCELLED" => "Cancelado",
        _ => "Desconhecido",
    }
}

pub const INVENTORY_MOVEMENT_TYPES: [&str; 4] = ["IN", "OUT", "ADJUST", "EXPIRED"];

pub fn inventory_movement_type_label(movement_type: &str) -> &'static str {
    match movement_type {
        "IN" => "Entrada",
        "OUT" => "Saída",
        "ADJUST" => "Ajuste",
        "EXPIRED" => "Vencido/Perda",
        _ => "Desconhecido",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaymentMethodDto {
    pub id: String,
    pub name: String,
    pub fee_bps: i64,
    pub active: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReceivableDto {
    pub id: String,
    pub patient_id: String,
    pub patient_name: String,
    pub budget_id: Option<String>,
    pub budget_code: Option<String>,
    pub plan_id: Option<String>,
    pub description: String,
    pub installment_number: i64,
    pub total_installments: i64,
    pub due_date: String,
    pub amount_cents: i64,
    pub paid_cents: i64,
    pub outstanding_cents: i64,
    /// Status efetivo (PENDING vencido é apresentado como OVERDUE).
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub cancelled_at: Option<String>,
    pub cancel_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReceivableFilter {
    #[serde(default)]
    pub patient_id: Option<String>,
    #[serde(default)]
    pub budget_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub from_due: Option<String>,
    #[serde(default)]
    pub to_due: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivableInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub patient_id: String,
    #[serde(default)]
    pub description: String,
    pub amount_cents: i64,
    pub due_date: String,
    #[serde(default = "default_one_i64")]
    pub installments: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivableCancelInput {
    pub id: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetReceivablesInput {
    pub budget_id: String,
    pub first_due_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentAllocationInput {
    pub receivable_id: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentInput {
    pub allocations: Vec<PaymentAllocationInput>,
    pub method_id: String,
    #[serde(default)]
    pub card_fee_bps: Option<i64>,
    /// Desconto concedido no balcão (exige `financial.discount`). Reduz o saldo
    /// devedor dos recebíveis selecionados sem movimentar o caixa.
    #[serde(default)]
    pub discount_cents: i64,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaymentAllocationDto {
    pub id: String,
    pub receivable_id: String,
    pub description: String,
    pub installment_number: i64,
    pub total_installments: i64,
    pub due_date: String,
    pub allocated_cents: i64,
    #[serde(default)]
    pub discount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PaymentDto {
    pub id: String,
    pub receipt_number: String,
    pub patient_id: String,
    pub patient_name: String,
    pub received_at: String,
    pub amount_cents: i64,
    #[serde(default)]
    pub discount_cents: i64,
    pub card_fee_bps: i64,
    pub fee_cents: i64,
    pub net_amount_cents: i64,
    pub method: String,
    pub reference: Option<String>,
    pub notes: Option<String>,
    pub reversed_by_payment_id: Option<String>,
    /// Preenchido quando este pagamento é o estorno negativo de outro pagamento.
    pub reversal_of_payment_id: Option<String>,
    pub cash_session_id: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: String,
    pub allocations: Vec<PaymentAllocationDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PaymentFilter {
    #[serde(default)]
    pub patient_id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub from_date: Option<String>,
    #[serde(default)]
    pub to_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRefundInput {
    pub payment_id: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashSessionOpenInput {
    #[serde(default)]
    pub opening_balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashSessionCloseInput {
    pub counted_closing_cents: i64,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MedicationDto {
    pub id: String,
    pub name: String,
    pub active_ingredient: String,
    pub presentation: String,
    pub concentration: String,
    pub pharmaceutical_form: String,
    pub recipe_extenso: String,
    pub notes: Option<String>,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MedicationInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub active_ingredient: String,
    #[serde(default)]
    pub presentation: String,
    #[serde(default)]
    pub concentration: String,
    #[serde(default)]
    pub pharmaceutical_form: String,
    #[serde(default)]
    pub recipe_extenso: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MedicationFilter {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub include_inactive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CashMovementInput {
    /// "SANGRIA" (retirada) ou "SUPRIMENTO" (reforço).
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub amount_cents: i64,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CashMovementDto {
    pub id: String,
    pub kind: String,
    pub amount_cents: i64,
    pub reason: String,
    pub created_by_name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CashSessionDto {
    pub id: String,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub opened_by_name: Option<String>,
    pub closed_by_name: Option<String>,
    pub opening_balance_cents: i64,
    pub expected_closing_cents: i64,
    pub counted_closing_cents: Option<i64>,
    pub difference_cents: Option<i64>,
    pub payments_total_cents: i64,
    pub payments_net_cents: i64,
    pub cash_payments_cents: i64,
    pub expenses_paid_cents: i64,
    pub payments_count: i64,
    pub expenses_count: i64,
    pub notes: Option<String>,
    pub status: String,
    pub cash_sangria_cents: i64,
    pub cash_suprimento_cents: i64,
    pub movements: Vec<CashMovementDto>,
    pub payments: Vec<PaymentDto>,
    pub expenses: Vec<ExpenseDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CashSessionSummaryDto {
    pub id: String,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub opened_by_name: Option<String>,
    pub closed_by_name: Option<String>,
    pub opening_balance_cents: i64,
    pub expected_closing_cents: Option<i64>,
    pub counted_closing_cents: Option<i64>,
    pub difference_cents: Option<i64>,
    pub payments_total_cents: i64,
    pub expenses_total_cents: i64,
    pub payments_count: i64,
    pub expenses_count: i64,
    pub notes: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub supplier: String,
    pub amount_cents: i64,
    pub due_date: String,
    #[serde(default)]
    pub recurrence: String,
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExpenseDto {
    pub id: String,
    pub description: String,
    pub category: String,
    pub supplier: Option<String>,
    pub amount_cents: i64,
    pub due_date: String,
    pub paid_at: Option<String>,
    pub method: Option<String>,
    pub status: String,
    pub is_overdue: bool,
    pub recurrence: Option<String>,
    pub dentist_id: Option<String>,
    pub dentist_name: Option<String>,
    pub cash_session_id: Option<String>,
    pub notes: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExpenseFilter {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub from_due: Option<String>,
    #[serde(default)]
    pub to_due: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpensePayInput {
    pub id: String,
    pub method_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseCancelInput {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DentistCommissionDto {
    pub id: String,
    pub dentist_id: String,
    pub dentist_name: String,
    pub budget_item_id: Option<String>,
    pub procedure_name: Option<String>,
    pub payment_allocation_id: Option<String>,
    pub base_amount_cents: i64,
    pub lab_deduction_cents: i64,
    pub card_fee_deduction_cents: i64,
    pub commission_bps: i64,
    pub commission_amount_cents: i64,
    pub status: String,
    pub payout_id: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CommissionFilter {
    #[serde(default)]
    pub dentist_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub from_date: Option<String>,
    #[serde(default)]
    pub to_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct CommissionSummaryDto {
    pub ready_cents: i64,
    pub pending_cents: i64,
    pub paid_cents: i64,
    pub cancelled_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommissionPayoutInput {
    pub dentist_id: String,
    pub period_start: String,
    pub period_end: String,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommissionPayoutDto {
    pub id: String,
    pub dentist_id: String,
    pub dentist_name: String,
    pub period_start: String,
    pub period_end: String,
    pub total_cents: i64,
    pub method: Option<String>,
    pub paid_at: String,
    pub notes: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: String,
    pub commissions_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommissionStatementInput {
    #[serde(default)]
    pub dentist_id: Option<String>,
    pub period_start: String,
    pub period_end: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryItemInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub sku: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub min_qty: i64,
    #[serde(default)]
    pub unit_cost_cents: i64,
    #[serde(default)]
    pub supplier: String,
    #[serde(default)]
    pub batch: String,
    #[serde(default)]
    pub expires_at: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryItemDto {
    pub id: String,
    pub name: String,
    pub sku: Option<String>,
    pub category: String,
    pub unit: String,
    pub current_qty: i64,
    pub min_qty: i64,
    pub unit_cost_cents: i64,
    pub total_value_cents: i64,
    pub supplier: Option<String>,
    pub batch: Option<String>,
    pub expires_at: Option<String>,
    pub notes: Option<String>,
    pub active: bool,
    pub is_low: bool,
    pub is_expired: bool,
    pub is_expiring_soon: bool,
    pub days_to_expire: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryMovementInput {
    pub item_id: String,
    pub movement_type: String,
    /// Entrada/saída/vencimento: quantidade positiva. Ajuste: delta assinado (não zero).
    pub qty: i64,
    #[serde(default)]
    pub unit_cost_cents: Option<i64>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub reference: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InventoryMovementDto {
    pub id: String,
    pub item_id: String,
    pub item_name: Option<String>,
    pub movement_type: String,
    pub qty: i64,
    pub unit_cost_cents: Option<i64>,
    pub reason: Option<String>,
    pub reference: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InventoryFilter {
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub only_low: bool,
    #[serde(default)]
    pub only_expired: bool,
    #[serde(default)]
    pub include_inactive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DashboardFinancePointDto {
    pub month: String,
    pub label: String,
    pub received_cents: i64,
    pub expenses_cents: i64,
}

/// PDF gerado pelo backend (recibo, fechamento de caixa, extrato de comissões) para o visualizador interno.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PdfArtifactDto {
    pub file_name: String,
    pub pdf_base64: String,
    pub page_count: i64,
    pub pdf_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfArtifactSaveInput {
    pub file_name: String,
    pub pdf_base64: String,
}

// Reexporta os DTOs da Fase 8 (CFO) para uso via `odontoclinic_shared::dto::*`.
pub use crate::cfo::*;

// Reexporta os DTOs do Lote 9 (artes/papelarias de PDF e branding).
pub use crate::document_art::*;

