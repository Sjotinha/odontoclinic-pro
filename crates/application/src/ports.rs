//! Portas de saída da aplicação. A infraestrutura implementa `StoragePort`.

use chrono::{DateTime, Utc};
use odontoclinic_domain::audit::AuditEvent;
use odontoclinic_domain::role::Role;
use odontoclinic_shared::error::AppResult;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: Uuid,
    pub username: String,
    pub password_hash: String,
    pub display_name: String,
    pub role: Role,
    pub dentist_id: Option<Uuid>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BootstrapData {
    pub clinic_name: String,
    pub admin: UserRecord,
    pub demo_seed_enabled: bool,
    pub setup_audit: AuditEvent,
}

#[derive(Debug, Clone)]
pub struct AuditRecord {
    pub id: Uuid,
    pub timestamp_utc: DateTime<Utc>,
    pub user_id: Option<Uuid>,
    pub user_role: Option<String>,
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub summary: String,
    pub before_json: Option<String>,
    pub after_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupRecord {
    pub file_name: String,
    pub created_at: String,
    pub size_bytes: u64,
    pub reason: String,
    pub clinic_name: Option<String>,
    pub db_sha256: String,
}

#[derive(Debug, Clone)]
pub struct RestoreReport {
    pub restored_from: String,
    pub pre_restore_backup: Option<String>,
    pub integrity_ok: bool,
}

/// Porta única de persistência usada pelos casos de uso.
///
/// Implementada pela infraestrutura (SQLCipher + sistema de arquivos). Nunca expõe
/// SQL para a camada de aplicação.
pub trait StoragePort: Send + Sync {
    // ---- Informações de caminho ----
    fn portable_root(&self) -> String;
    fn data_dir(&self) -> String;
    fn logs_dir(&self) -> String;
    fn backup_dir(&self) -> String;
    fn db_path(&self) -> String;
    fn lock_file_path(&self) -> String;

    // ---- Arquivos de configuração / cofre ----
    fn read_vault(&self) -> AppResult<Option<String>>;
    fn write_vault(&self, contents: &str) -> AppResult<()>;
    fn read_settings(&self) -> AppResult<Option<String>>;
    fn write_settings(&self, contents: &str) -> AppResult<()>;

    // ---- Ciclo de vida do banco ----
    fn db_file_exists(&self) -> bool;
    fn db_is_open(&self) -> bool;
    /// Cria o banco criptografado, roda migrações e grava os dados de bootstrap atomicamente.
    /// Ao final, a conexão é fechada e a chave zeroizada (o login é feito em seguida).
    fn create_database(&self, dek: &[u8; 32], bootstrap: &BootstrapData) -> AppResult<()>;
    /// Remove arquivos do banco (usado apenas para rollback de um setup que falhou no meio).
    fn remove_database_files(&self) -> AppResult<()>;
    /// Abre o banco com a DEK, aplica PRAGMAs de mídia removível e roda quick_check.
    fn open_database(&self, dek: &[u8; 32]) -> AppResult<()>;
    fn close_database(&self);
    fn full_integrity_check(&self) -> AppResult<()>;
    fn cipher_version(&self) -> AppResult<Option<String>>;
    fn clinic_name(&self) -> AppResult<Option<String>>;

    // ---- Usuários ----
    fn find_user_by_username(&self, username: &str) -> AppResult<Option<UserRecord>>;
    fn find_user_by_id(&self, id: Uuid) -> AppResult<Option<UserRecord>>;
    fn update_password_hash(&self, user_id: Uuid, password_hash: &str) -> AppResult<()>;
    fn update_username(&self, user_id: Uuid, username: &str) -> AppResult<()>;

    // ---- Auditoria ----
    fn append_audit(&self, event: &AuditEvent) -> AppResult<()>;
    fn list_audit(&self, limit: u32) -> AppResult<Vec<AuditRecord>>;

    // ---- Backup / restauração ----
    fn create_backup(&self, reason: &str, retain: u32) -> AppResult<BackupRecord>;
    fn list_backups(&self) -> AppResult<Vec<BackupRecord>>;
    /// Valida o backup, cria backup pré-restauração, substitui o banco atomicamente e reabre.
    fn restore_backup(&self, file_name: &str) -> AppResult<RestoreReport>;

    // ---- Clínica (Fase 2) ----
    fn load_clinic(&self) -> AppResult<Option<ClinicRecord>>;
    fn save_clinic(&self, clinic: &ClinicRecord) -> AppResult<()>;

    // ---- Dentistas / cadeiras ----
    fn list_dentists(&self) -> AppResult<Vec<DentistRecord>>;
    fn find_dentist_by_id(&self, id: Uuid) -> AppResult<Option<DentistRecord>>;
    fn insert_dentist(&self, dentist: &DentistRecord) -> AppResult<()>;
    fn update_dentist(&self, dentist: &DentistRecord) -> AppResult<()>;
    fn list_chairs(&self) -> AppResult<Vec<ChairRecord>>;
    fn find_chair_by_id(&self, id: Uuid) -> AppResult<Option<ChairRecord>>;
    fn insert_chair(&self, chair: &ChairRecord) -> AppResult<()>;
    fn update_chair(&self, chair: &ChairRecord) -> AppResult<()>;

    // ---- Usuários (administração) ----
    fn list_all_users(&self) -> AppResult<Vec<UserRecord>>;
    fn insert_user(&self, user: &UserRecord) -> AppResult<()>;
    fn update_user_admin(&self, user: &UserRecord) -> AppResult<()>;
    fn count_other_active_admins(&self, excluding: Uuid) -> AppResult<i64>;

    // ---- Pacientes e alertas ----
    fn list_patients(&self, query: Option<&str>, status: &str) -> AppResult<Vec<PatientRow>>;
    fn count_patients(&self) -> AppResult<(i64, i64)>;
    fn find_patient_by_id(&self, id: Uuid) -> AppResult<Option<PatientRecord>>;
    fn find_patient_by_cpf(&self, cpf: &str, exclude: Option<Uuid>) -> AppResult<Option<(Uuid, String)>>;
    /// Localiza paciente com o mesmo nome completo (sem diferenciar caixa/acentos) e data de nascimento.
    fn find_patient_by_name_and_birth(
        &self,
        nome_completo: &str,
        data_nascimento: &str,
        exclude: Option<Uuid>,
    ) -> AppResult<Option<(Uuid, String)>>;
    /// Indica se o paciente possui vínculo assistencial (agenda, orçamento ou evolução) com o dentista.
    fn patient_linked_to_dentist(&self, patient_id: Uuid, dentist_id: Uuid) -> AppResult<bool>;
    fn insert_patient(&self, patient: &PatientRecord) -> AppResult<()>;
    fn update_patient(&self, patient: &PatientRecord) -> AppResult<()>;
    fn set_patient_archived(&self, id: Uuid, archived: bool, at: DateTime<Utc>) -> AppResult<()>;
    fn list_patient_alerts(&self, patient_id: Uuid) -> AppResult<Vec<PatientAlertRecord>>;
    fn find_patient_alert_by_id(&self, id: Uuid) -> AppResult<Option<PatientAlertRecord>>;
    fn insert_patient_alert(&self, alert: &PatientAlertRecord) -> AppResult<()>;
    fn update_patient_alert(&self, alert: &PatientAlertRecord) -> AppResult<()>;

    // ---- Tabelas de preço, itens e procedimentos ----
    fn list_price_tables(&self) -> AppResult<Vec<PriceTableRecord>>;
    fn find_price_table_by_id(&self, id: Uuid) -> AppResult<Option<PriceTableRecord>>;
    fn insert_price_table(&self, table: &PriceTableRecord) -> AppResult<()>;
    fn update_price_table(&self, table: &PriceTableRecord) -> AppResult<()>;
    fn set_default_price_table(&self, id: Uuid, at: DateTime<Utc>) -> AppResult<()>;
    fn list_price_table_items(&self, table_id: Uuid) -> AppResult<Vec<PriceTableItemRecord>>;
    fn find_price_table_item(&self, table_id: Uuid, procedure_id: Uuid) -> AppResult<Option<PriceTableItemRecord>>;
    fn find_price_item_by_id(&self, id: Uuid) -> AppResult<Option<PriceTableItemRecord>>;
    fn insert_price_table_item(&self, item: &PriceTableItemRecord) -> AppResult<()>;
    fn update_price_table_item(&self, item: &PriceTableItemRecord) -> AppResult<()>;
    fn delete_price_table_item(&self, id: Uuid) -> AppResult<()>;
    fn list_procedures(&self, include_inactive: bool) -> AppResult<Vec<ProcedureRecord>>;
    fn find_procedure_by_id(&self, id: Uuid) -> AppResult<Option<ProcedureRecord>>;
    fn find_procedure_by_name(&self, category: &str, name: &str, exclude: Option<Uuid>) -> AppResult<Option<Uuid>>;
    fn insert_procedure(&self, procedure: &ProcedureRecord) -> AppResult<()>;
    fn update_procedure(&self, procedure: &ProcedureRecord) -> AppResult<()>;

    // ---- Painel ----
    fn dashboard_counts(&self, day_start_utc: &str, day_end_utc: &str) -> AppResult<DashboardCounts>;

    // ---- Agenda (Fase 3) ----
    fn list_appointments_overlapping(&self, from_utc: &str, to_utc: &str) -> AppResult<Vec<AppointmentDetailRow>>;
    fn find_appointment_by_id(&self, id: Uuid) -> AppResult<Option<AppointmentRecord>>;
    fn find_appointment_detail_by_id(&self, id: Uuid) -> AppResult<Option<AppointmentDetailRow>>;
    /// Quantidade de faltas consecutivas do paciente (últimos atendimentos finalizados: FALTOU até o primeiro CONCLUIDO).
    fn patient_missed_streak(&self, patient_id: Uuid) -> AppResult<i64>;
    /// Grava o agendamento e o registro de histórico na mesma transação.
    fn save_appointment(
        &self,
        appointment: &AppointmentRecord,
        history: &AppointmentHistoryRecord,
        is_new: bool,
    ) -> AppResult<()>;
    fn list_appointment_history(&self, appointment_id: Uuid) -> AppResult<Vec<AppointmentHistoryRecord>>;
    fn list_schedule_blocks_overlapping(&self, from_utc: &str, to_utc: &str) -> AppResult<Vec<ScheduleBlockRecord>>;
    fn find_schedule_block_by_id(&self, id: Uuid) -> AppResult<Option<ScheduleBlockRecord>>;
    fn insert_schedule_block(&self, block: &ScheduleBlockRecord) -> AppResult<()>;
    fn update_schedule_block(&self, block: &ScheduleBlockRecord) -> AppResult<()>;
    fn delete_schedule_block(&self, id: Uuid) -> AppResult<()>;

    // ---- Prontuário (Fase 4): anamnese ----
    fn insert_anamnesis_with_alerts(
        &self,
        record: &AnamnesisRecord,
        alerts: &[PatientAlertRecord],
    ) -> AppResult<()>;
    fn list_anamnesis_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<AnamnesisRecord>>;
    fn find_anamnesis_by_id(&self, id: Uuid) -> AppResult<Option<AnamnesisRecord>>;

    // ---- Prontuário (Fase 4): odontograma ----
    fn list_odontogram_entries(&self, patient_id: Uuid) -> AppResult<Vec<OdontogramEntryRecord>>;
    fn list_odontogram_links(&self, patient_id: Uuid) -> AppResult<Vec<OdontogramLinkRow>>;
    /// Insere o registro e suprem os registros atuais do mesmo dente/face na mesma transação.
    fn insert_odontogram_entry_superseding(&self, entry: &OdontogramEntryRecord) -> AppResult<()>;
    fn insert_odontogram_entry_layered(&self, entry: &OdontogramEntryRecord) -> AppResult<()>;
    fn find_odontogram_entry_by_id(&self, id: Uuid) -> AppResult<Option<OdontogramEntryRecord>>;
    fn find_odontogram_freeze(&self, patient_id: Uuid) -> AppResult<Option<OdontogramFreezeRecord>>;
    fn insert_odontogram_freeze(&self, freeze: &OdontogramFreezeRecord) -> AppResult<()>;
    fn find_odontogram_descriptive(&self, patient_id: Uuid) -> AppResult<Option<OdontogramDescriptiveRecord>>;
    fn upsert_odontogram_descriptive(&self, descriptive: &OdontogramDescriptiveRecord) -> AppResult<()>;
    fn link_budget_item_odontogram(&self, item_id: Uuid, entry_id: Uuid) -> AppResult<()>;

    // ---- Prontuário (Fase 4): orçamentos ----
    fn list_budgets(&self, patient_id: Option<Uuid>, status: Option<&str>) -> AppResult<Vec<BudgetRecord>>;
    fn find_budget_by_id(&self, id: Uuid) -> AppResult<Option<BudgetRecord>>;
    /// Insere o orçamento atribuindo `code_seq` (por paciente) e `code` (sequência global).
    fn insert_budget(&self, budget: &BudgetRecord) -> AppResult<(i64, String)>;
    fn update_budget_editable(&self, budget: &BudgetRecord) -> AppResult<()>;
    /// Atualiza o status somente se o status persistido ainda for `expected_status` (controle otimista).
    fn update_budget_status(&self, budget: &BudgetRecord, expected_status: &str) -> AppResult<()>;
    fn list_budget_plans(&self, budget_id: Uuid) -> AppResult<Vec<BudgetPlanRecord>>;
    fn find_budget_plan_by_id(&self, id: Uuid) -> AppResult<Option<BudgetPlanRecord>>;
    fn insert_budget_plan(&self, plan: &BudgetPlanRecord) -> AppResult<()>;
    fn update_budget_plan(&self, plan: &BudgetPlanRecord) -> AppResult<()>;
    fn delete_budget_plan(&self, id: Uuid) -> AppResult<()>;
    fn set_selected_budget_plan(&self, budget_id: Uuid, plan_id: Uuid, at: DateTime<Utc>) -> AppResult<()>;
    fn list_budget_items_by_plan(&self, plan_id: Uuid) -> AppResult<Vec<BudgetItemRow>>;
    fn list_budget_items_by_budget(&self, budget_id: Uuid) -> AppResult<Vec<BudgetItemRow>>;
    fn find_budget_item_detail(&self, id: Uuid) -> AppResult<Option<BudgetItemRow>>;
    fn insert_budget_item(&self, item: &BudgetItemRecord) -> AppResult<()>;
    fn update_budget_item(&self, item: &BudgetItemRecord) -> AppResult<()>;
    fn delete_budget_item(&self, id: Uuid) -> AppResult<()>;
    fn update_budget_item_execution(
        &self,
        id: Uuid,
        execution_status: &str,
        completed_at: Option<DateTime<Utc>>,
        at: DateTime<Utc>,
        event: &BudgetEventRecord,
    ) -> AppResult<()>;
    fn insert_budget_event(&self, event: &BudgetEventRecord) -> AppResult<()>;
    fn list_budget_events(&self, budget_id: Uuid) -> AppResult<Vec<BudgetEventRecord>>;
    fn approve_budget_tx(&self, tx: &BudgetApprovalTx) -> AppResult<()>;

    // ---- Prontuário (Fase 4): evolução clínica ----
    fn insert_evolution(&self, evolution: &EvolutionRecord) -> AppResult<()>;
    fn update_evolution(&self, evolution: &EvolutionRecord) -> AppResult<()>;
    fn find_evolution_by_id(&self, id: Uuid) -> AppResult<Option<EvolutionRecord>>;
    fn list_evolutions_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<EvolutionRecord>>;

    // ---- Documentos, assinaturas e WhatsApp (Fase 5) ----
    fn list_document_templates(&self, category: Option<&str>, include_inactive: bool) -> AppResult<Vec<DocumentTemplateRecord>>;
    fn find_document_template_by_id(&self, id: Uuid) -> AppResult<Option<DocumentTemplateRecord>>;
    fn insert_document_template(&self, template: &DocumentTemplateRecord) -> AppResult<()>;
    fn update_document_template(&self, template: &DocumentTemplateRecord) -> AppResult<()>;
    /// Remove a marcação de padrão dos demais modelos da mesma categoria (mantém `keep_id`).
    fn unset_default_document_templates(&self, category: &str, keep_id: Uuid, at: DateTime<Utc>) -> AppResult<()>;
    /// Insere o documento emitido (imutável por trigger) e devolve o id gravado.
    fn insert_issued_document(&self, document: &IssuedDocumentRecord) -> AppResult<()>;
    fn list_issued_documents(&self, patient_id: Option<Uuid>, category: Option<&str>) -> AppResult<Vec<IssuedDocumentSummaryRecord>>;
    fn find_issued_document_by_id(&self, id: Uuid) -> AppResult<Option<IssuedDocumentRecord>>;
    fn list_whatsapp_templates(&self, include_inactive: bool) -> AppResult<Vec<WhatsappTemplateRecord>>;
    fn find_whatsapp_template_by_id(&self, id: Uuid) -> AppResult<Option<WhatsappTemplateRecord>>;
    fn insert_whatsapp_template(&self, template: &WhatsappTemplateRecord) -> AppResult<()>;
    fn update_whatsapp_template(&self, template: &WhatsappTemplateRecord) -> AppResult<()>;
    /// Salva uma cópia do PDF em `data/documents/` e devolve o caminho completo gravado.
    fn save_document_copy(&self, file_name: &str, bytes: &[u8]) -> AppResult<String>;

    // ---- Artes/papelarias de PDF e branding (Lote 9) ----
    fn load_active_art_profile(&self) -> AppResult<Option<DocumentArtProfileRecord>>;
    /// Grava (upsert) o perfil ativo único de arte.
    fn save_art_profile(&self, profile: &DocumentArtProfileRecord) -> AppResult<()>;
    fn list_art_overrides(&self) -> AppResult<Vec<DocumentArtOverrideRecord>>;
    fn save_art_override(&self, record: &DocumentArtOverrideRecord) -> AppResult<()>;
    fn delete_art_override(&self, doc_type: &str) -> AppResult<()>;
    fn list_branding_assets(&self) -> AppResult<Vec<BrandingAssetRecord>>;
    fn find_branding_asset_by_id(&self, id: Uuid) -> AppResult<Option<BrandingAssetRecord>>;
    /// Grava o arquivo em `data/assets/branding/<uuid>.<ext>` e os metadados na mesma operação.
    fn insert_branding_asset(&self, record: &BrandingAssetRecord, bytes: &[u8]) -> AppResult<()>;
    fn read_branding_asset(&self, relative_path: &str) -> AppResult<Vec<u8>>;

    // ---- Fase 8: CFO, anexos, LGPD e auditoria de acesso ----
    fn load_clinic_cfo(&self) -> AppResult<ClinicCfoRecord>;
    fn save_clinic_cfo(&self, record: &ClinicCfoRecord) -> AppResult<()>;
    fn load_patient_cfo_extra(&self, patient_id: Uuid) -> AppResult<Option<PatientCfoExtraRecord>>;
    fn save_patient_cfo_extra(&self, patient_id: Uuid, record: &PatientCfoExtraRecord, at: DateTime<Utc>) -> AppResult<()>;
    fn insert_physical_exam(&self, exam: &PhysicalExamRecord) -> AppResult<()>;
    fn update_physical_exam(&self, exam: &PhysicalExamRecord) -> AppResult<()>;
    fn find_physical_exam_by_id(&self, id: Uuid) -> AppResult<Option<PhysicalExamRecord>>;
    fn list_physical_exams_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<PhysicalExamRecord>>;
    fn insert_clinical_diagnosis(&self, diagnosis: &ClinicalDiagnosisRecord) -> AppResult<()>;
    fn list_clinical_diagnoses_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<ClinicalDiagnosisRecord>>;
    fn insert_cfo_annex(&self, annex: &CfoAnnexRecord) -> AppResult<()>;
    fn update_cfo_annex(&self, annex: &CfoAnnexRecord) -> AppResult<()>;
    fn find_cfo_annex_by_id(&self, id: Uuid) -> AppResult<Option<CfoAnnexRecord>>;
    fn list_cfo_annexes_by_patient(&self, patient_id: Uuid) -> AppResult<Vec<CfoAnnexRecord>>;
    fn list_audit_by_entity(&self, entity: &str, entity_id: &str, limit: u32) -> AppResult<Vec<AuditRecord>>;
    fn latest_patient_record_at(&self, patient_id: Uuid) -> AppResult<Option<DateTime<Utc>>>;

    // ---- Financeiro, comissões e caixa (Fase 6) ----
    fn list_payment_methods(&self) -> AppResult<Vec<PaymentMethodRecord>>;
    fn list_receivables(&self, patient_id: Option<Uuid>, budget_id: Option<Uuid>) -> AppResult<Vec<ReceivableRecord>>;
    fn find_receivable_by_id(&self, id: Uuid) -> AppResult<Option<ReceivableRecord>>;
    fn insert_receivable(&self, receivable: &ReceivableRecord) -> AppResult<()>;
    fn update_receivable(&self, receivable: &ReceivableRecord) -> AppResult<()>;
    /// Insere pagamento, alocações e comissões e atualiza contas/estorno/cancelamentos na mesma transação.
    /// Devolve o número do recibo atribuído (`REC-{ano}-{seq:04}`).
    fn insert_payment_tx(&self, tx: &PaymentTx) -> AppResult<String>;
    fn find_payment_by_id(&self, id: Uuid) -> AppResult<Option<PaymentRecord>>;
    fn list_payments(
        &self,
        patient_id: Option<Uuid>,
        session_id: Option<Uuid>,
        from_utc: Option<&str>,
        to_utc: Option<&str>,
    ) -> AppResult<Vec<PaymentRow>>;
    fn list_payment_allocations(&self, payment_id: Uuid) -> AppResult<Vec<PaymentAllocationRow>>;
    fn list_all_allocations_for_payment(&self, payment_id: Uuid) -> AppResult<Vec<PaymentAllocationRecord>>;
    fn list_cash_sessions(&self, limit: i64) -> AppResult<Vec<CashSessionRecord>>;
    fn find_open_cash_session(&self) -> AppResult<Option<CashSessionRecord>>;
    fn find_cash_session_by_id(&self, id: Uuid) -> AppResult<Option<CashSessionRecord>>;
    fn insert_cash_session(&self, session: &CashSessionRecord) -> AppResult<()>;
    fn update_cash_session(&self, session: &CashSessionRecord) -> AppResult<()>;
    fn list_cash_movements(&self, session_id: Uuid) -> AppResult<Vec<CashMovementRecord>>;
    fn insert_cash_movement(&self, movement: &CashMovementRecord) -> AppResult<()>;
    fn list_medications(&self, include_inactive: bool) -> AppResult<Vec<MedicationRecord>>;
    fn find_medication_by_id(&self, id: Uuid) -> AppResult<Option<MedicationRecord>>;
    fn insert_medication(&self, medication: &MedicationRecord) -> AppResult<()>;
    fn update_medication(&self, medication: &MedicationRecord) -> AppResult<()>;
    fn list_expenses(&self, status: Option<&str>) -> AppResult<Vec<ExpenseRecord>>;
    fn list_expenses_by_session(&self, session_id: Uuid) -> AppResult<Vec<ExpenseRecord>>;
    fn list_expenses_paid_between(&self, from_utc: &str, to_utc: &str) -> AppResult<Vec<ExpenseRecord>>;
    fn find_expense_by_id(&self, id: Uuid) -> AppResult<Option<ExpenseRecord>>;
    fn insert_expense(&self, expense: &ExpenseRecord) -> AppResult<()>;
    fn update_expense(&self, expense: &ExpenseRecord) -> AppResult<()>;
    fn list_commissions(&self, dentist_id: Option<Uuid>, status: Option<&str>) -> AppResult<Vec<DentistCommissionRecord>>;
    fn insert_commissions(&self, commissions: &[DentistCommissionRecord]) -> AppResult<()>;
    fn list_commissions_by_payment(&self, payment_id: Uuid) -> AppResult<Vec<DentistCommissionRecord>>;
    fn create_payout_tx(&self, payout: &CommissionPayoutRecord, commissions: &[DentistCommissionRecord]) -> AppResult<()>;
    fn list_commission_payouts(&self, dentist_id: Option<Uuid>) -> AppResult<Vec<CommissionPayoutRecord>>;
    fn finance_dashboard_counts(
        &self,
        today_local: &str,
        day_start_utc: &str,
        day_end_utc: &str,
    ) -> AppResult<FinanceDashboardCounts>;

    // ---- Estoque / kardex (Fase 6) ----
    fn list_inventory_items(&self, include_inactive: bool) -> AppResult<Vec<InventoryItemRecord>>;
    fn find_inventory_item_by_id(&self, id: Uuid) -> AppResult<Option<InventoryItemRecord>>;
    fn insert_inventory_item(&self, item: &InventoryItemRecord) -> AppResult<()>;
    fn update_inventory_item(&self, item: &InventoryItemRecord) -> AppResult<()>;
    /// Atualiza o saldo/custo do item e insere a movimentação imutável na mesma transação.
    fn apply_inventory_movement(&self, item: &InventoryItemRecord, movement: &InventoryMovementRecord) -> AppResult<()>;
    fn list_inventory_movements(&self, item_id: Uuid) -> AppResult<Vec<InventoryMovementRow>>;
}

// ---------------------------------------------------------------------------
// Registros da Fase 2 (cadastros base)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ClinicRecord {
    pub razao_social: String,
    pub nome_fantasia: String,
    pub cnpj_cpf: Option<String>,
    pub cro_cl: Option<String>,
    pub endereco_json: String,
    pub telefone: Option<String>,
    pub whatsapp: Option<String>,
    pub email: Option<String>,
    pub site: Option<String>,
    pub instagram: Option<String>,
    pub rodape_pdf: Option<String>,
    pub cor_pdf_hex: Option<String>,
    pub agenda_json: String,
}

#[derive(Debug, Clone)]
pub struct DentistRecord {
    pub id: Uuid,
    pub nome: String,
    pub cro_numero: Option<String>,
    pub cro_uf: Option<String>,
    pub especialidade: Option<String>,
    pub telefone: Option<String>,
    pub email: Option<String>,
    pub agenda_color: String,
    pub default_commission_bps: i64,
    pub commission_basis: String,
    pub deduct_lab_fee: bool,
    pub deduct_card_fee: bool,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ChairRecord {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PatientRecord {
    pub id: Uuid,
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
    pub price_table_id: Option<Uuid>,
    pub price_table_name: Option<String>,
    pub origem: Option<String>,
    pub notas_administrativas: Option<String>,
    pub active: bool,
    pub archived_at: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl PatientRecord {
    /// Nome de exibição: prefere o nome social quando informado (agenda, documentos, PDFs e recibo).
    pub fn display_name(&self) -> &str {
        self.nome_social
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(self.nome_completo.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct PatientRow {
    pub id: Uuid,
    pub nome_completo: String,
    pub nome_social: Option<String>,
    pub cpf: Option<String>,
    pub data_nascimento: Option<String>,
    pub telefone: Option<String>,
    pub whatsapp: Option<String>,
    pub email: Option<String>,
    pub price_table_id: Option<Uuid>,
    pub price_table_name: Option<String>,
    pub active: bool,
    pub archived_at: Option<String>,
    pub created_at: DateTime<Utc>,
    pub alert_count: i64,
    pub critical_alert_count: i64,
}

#[derive(Debug, Clone)]
pub struct PatientAlertRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub tipo: String,
    pub descricao: String,
    pub severidade: String,
    pub ativo: bool,
    pub source: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PriceTableRecord {
    pub id: Uuid,
    pub name: String,
    pub table_type: String,
    pub active: bool,
    pub is_default: bool,
    pub item_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PriceTableItemRecord {
    pub id: Uuid,
    pub price_table_id: Uuid,
    pub procedure_id: Uuid,
    pub procedure_name: String,
    pub procedure_category: String,
    pub procedure_code: Option<String>,
    pub default_duration_min: i64,
    pub price_cents: i64,
    pub lab_cost_cents: Option<i64>,
    pub commission_override_bps: Option<i64>,
    pub active: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ProcedureRecord {
    pub id: Uuid,
    pub category: String,
    pub code: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub default_duration_min: i64,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct DashboardCounts {
    pub patients_active: i64,
    pub patients_archived: i64,
    pub dentists_active: i64,
    pub users_active: i64,
    pub chairs_active: i64,
    pub procedures_active: i64,
    pub price_tables_active: i64,
    pub appointments_today: i64,
    pub alerts_critical: i64,
}

// ---------------------------------------------------------------------------
// Registros da Fase 3 (agenda)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AppointmentRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub dentist_id: Uuid,
    pub chair_id: Option<Uuid>,
    pub procedure_id: Option<Uuid>,
    pub procedure_label: Option<String>,
    pub start_at: DateTime<Utc>,
    pub duration_min: i64,
    pub status: String,
    pub notes: Option<String>,
    pub fit_in: bool,
    pub cancel_reason: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct AppointmentDetailRow {
    pub record: AppointmentRecord,
    pub patient_name: String,
    pub patient_whatsapp: Option<String>,
    pub patient_phone: Option<String>,
    pub patient_alert_count: i64,
    pub patient_critical_alerts: i64,
    pub dentist_name: String,
    pub dentist_color: String,
    pub chair_name: Option<String>,
    pub chair_color: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppointmentHistoryRecord {
    pub id: Uuid,
    pub appointment_id: Uuid,
    pub action: String,
    pub from_status: Option<String>,
    pub to_status: Option<String>,
    pub summary: String,
    pub changed_by: Option<Uuid>,
    pub changed_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ScheduleBlockRecord {
    pub id: Uuid,
    pub dentist_id: Option<Uuid>,
    pub chair_id: Option<Uuid>,
    pub title: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub recurrence: String,
    pub notes: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// Registros da Fase 4 (prontuário: anamnese, odontograma, orçamentos, evolução)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AnamnesisRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub dentist_id: Option<Uuid>,
    pub dentist_name: Option<String>,
    pub answers_json: String,
    pub blood_pressure: Option<String>,
    /// Frequência cardíaca (bpm) informada na anamnese legada (opcional).
    pub heart_rate_bpm: Option<i64>,
    pub chief_complaint: String,
    pub observations: Option<String>,
    pub signed_mode: String,
    pub signature_data: Option<String>,
    pub content_sha256: String,
    pub signed_at: Option<DateTime<Utc>>,
    pub snapshot_json: String,
    pub created_at: DateTime<Utc>,
    pub mode: String,
    pub blocks_json: String,
    pub inventory_json: String,
    pub declaration_json: String,
    pub signature_meta_json: String,
    pub prefilled_by_patient: bool,
}

#[derive(Debug, Clone)]
pub struct OdontogramEntryRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub dentition: String,
    pub scope: String,
    pub tooth_code: Option<String>,
    pub region_code: Option<String>,
    pub surface: Option<String>,
    pub condition: String,
    pub notes: Option<String>,
    pub source_budget_item_id: Option<Uuid>,
    pub recorded_by: Option<Uuid>,
    pub recorded_by_name: Option<String>,
    pub recorded_at: DateTime<Utc>,
    pub is_current: bool,
    pub superseded_by_id: Option<Uuid>,
    pub phase: String,
    pub layer: String,
    pub target_part: String,
    pub material: Option<String>,
    pub implant_state: Option<String>,
    pub origin: String,
    pub metadata_json: String,
    pub source_evolution_id: Option<Uuid>,
    pub entry_kind: String,
    pub amends_entry_id: Option<Uuid>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct OdontogramFreezeRecord {
    pub patient_id: Uuid,
    pub frozen_at: DateTime<Utc>,
    pub frozen_by: Option<Uuid>,
    pub frozen_by_name: Option<String>,
    pub content_sha256: String,
    pub snapshot_json: String,
}

#[derive(Debug, Clone)]
pub struct OdontogramDescriptiveRecord {
    pub patient_id: Uuid,
    pub text: String,
    pub updated_by: Option<Uuid>,
    pub updated_by_name: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// Vínculo de um item de orçamento com um registro do odontograma.
#[derive(Debug, Clone)]
pub struct OdontogramLinkRow {
    pub entry_id: Uuid,
    pub item_id: Uuid,
    pub budget_id: Uuid,
    pub budget_code: String,
    pub budget_title: String,
    pub plan_name: String,
    pub procedure_name: String,
    pub tooth_code: Option<String>,
    pub surface: Option<String>,
    pub approval_status: String,
    pub execution_status: String,
}

#[derive(Debug, Clone)]
pub struct BudgetRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub dentist_id: Uuid,
    pub dentist_name: String,
    pub price_table_id: Uuid,
    pub price_table_name: String,
    pub title: String,
    pub code_seq: i64,
    pub code: String,
    pub status: String,
    pub global_discount_type: Option<String>,
    pub global_discount_value: i64,
    pub notes: Option<String>,
    pub valid_until: Option<String>,
    pub approved_plan_id: Option<Uuid>,
    pub approved_total_cents: i64,
    pub approved_items_count: i64,
    pub decision_notes: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_by_name: Option<String>,
    pub approved_at: Option<DateTime<Utc>>,
    pub sent_at: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BudgetPlanRecord {
    pub id: Uuid,
    pub budget_id: Uuid,
    pub name: String,
    pub is_selected: bool,
    pub subtotal_cents: i64,
    pub discount_type: Option<String>,
    pub discount_value: i64,
    pub discount_cents: i64,
    pub total_cents: i64,
    pub installment_count: i64,
    pub sort_order: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BudgetItemRecord {
    pub id: Uuid,
    pub plan_id: Uuid,
    pub procedure_id: Option<Uuid>,
    pub procedure_name_snapshot: String,
    pub tooth_scope: Option<String>,
    pub tooth_code: Option<String>,
    pub surfaces_json: Option<String>,
    pub unit_price_cents_snapshot: i64,
    pub discount_cents: i64,
    pub lab_cost_cents_snapshot: i64,
    pub dentist_id: Uuid,
    pub execution_status: String,
    pub approval_status: String,
    pub completed_at: Option<DateTime<Utc>>,
    pub odontogram_entry_id: Option<Uuid>,
    pub sort_order: i64,
    pub notes: Option<String>,
    pub approval_updated_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BudgetItemRow {
    pub record: BudgetItemRecord,
    pub budget_id: Uuid,
    pub procedure_code: Option<String>,
    pub category: Option<String>,
    pub dentist_name: Option<String>,
    pub odontogram_condition: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BudgetEventRecord {
    pub id: Uuid,
    pub budget_id: Uuid,
    pub action: String,
    pub summary: String,
    pub user_id: Option<Uuid>,
    pub user_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Dados gravados atomicamente na aprovação (parcial ou total) de um orçamento.
#[derive(Debug, Clone)]
pub struct BudgetApprovalTx {
    pub budget_id: Uuid,
    pub status: String,
    pub approved_plan_id: Uuid,
    pub approved_total_cents: i64,
    pub approved_items_count: i64,
    pub decision_notes: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// `(item_id, approval_status)` de todos os itens do plano aprovado.
    pub items: Vec<(Uuid, String)>,
    pub event: BudgetEventRecord,
}

#[derive(Debug, Clone)]
pub struct EvolutionRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub dentist_id: Uuid,
    pub dentist_name: Option<String>,
    pub appointment_id: Option<Uuid>,
    pub tooth_scope: Option<String>,
    pub description: String,
    pub materials_used: Option<String>,
    /// JSON com a lista estruturada de materiais utilizados (evolução clínica).
    pub materials_json: Option<String>,
    pub parent_evolution_id: Option<Uuid>,
    pub locked_after_at: DateTime<Utc>,
    pub created_by: Option<Uuid>,
    pub created_by_name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub tooth_region: Option<String>,
    pub procedures_performed: Option<String>,
    pub intercurrences: Option<String>,
    pub guidance: Option<String>,
    pub exams_requested: Option<String>,
    pub justified_absence: bool,
    pub unjustified_absence: bool,
    pub patient_signature_mode: String,
    pub patient_signature_data: Option<String>,
    pub patient_signer_type: String,
    pub assistant_visto: Option<String>,
    pub retification_reason: Option<String>,
}

// ---------------------------------------------------------------------------
// Registros da Fase 8 (CFO): configuração, exame físico, diagnóstico e anexos
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ClinicCfoRecord {
    pub entity_type: String,
    pub professional_name: Option<String>,
    pub professional_cro_numero: Option<String>,
    pub professional_cro_uf: Option<String>,
    pub epao_cro_registration: Option<String>,
    pub cnes: Option<String>,
    pub rt_name: Option<String>,
    pub rt_cro_numero: Option<String>,
    pub rt_cro_uf: Option<String>,
    pub cfo_json: String,
}

#[derive(Debug, Clone)]
pub struct PatientCfoExtraRecord {
    pub nome_social: Option<String>,
    pub cfo_json: String,
}

#[derive(Debug, Clone)]
pub struct PhysicalExamRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub dentist_id: Option<Uuid>,
    pub dentist_name: Option<String>,
    pub exam_date: DateTime<Utc>,
    pub biotype: Option<String>,
    pub heart_rate_bpm: Option<i64>,
    pub blood_pressure: Option<String>,
    pub ambulation: Option<String>,
    pub emotional_state: Option<String>,
    pub facial_symmetry: Option<String>,
    pub lymph_nodes: Option<String>,
    pub extraoral: Option<String>,
    pub intraoral: Option<String>,
    pub occlusion_angle: Option<String>,
    pub anterior_guidance: Option<String>,
    pub laterality: Option<String>,
    pub occlusal_interferences: Option<String>,
    pub dtm: Option<String>,
    pub diagnosis: String,
    pub notes: Option<String>,
    pub cfo_json: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ClinicalDiagnosisRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub physical_exam_id: Option<Uuid>,
    pub dentist_id: Option<Uuid>,
    pub description: String,
    pub cid: Option<String>,
    pub suspected_lesion: bool,
    pub referral_required: bool,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CfoAnnexRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub dentist_id: Option<Uuid>,
    pub dentist_name: Option<String>,
    pub annex_type: String,
    pub title: String,
    pub status: String,
    pub payload_json: String,
    pub issued_document_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// Registros da Fase 5 (documentos, assinaturas e WhatsApp)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DocumentTemplateRecord {
    pub id: Uuid,
    pub category: String,
    pub title: String,
    pub specialty: Option<String>,
    pub body_template: String,
    pub requires_signature: bool,
    pub is_default: bool,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct IssuedDocumentRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub dentist_id: Option<Uuid>,
    pub dentist_name: Option<String>,
    pub appointment_id: Option<Uuid>,
    pub template_id: Option<Uuid>,
    pub category: String,
    pub title: String,
    pub rendered_content_snapshot: String,
    pub metadata_json: String,
    pub pdf_blob: Vec<u8>,
    pub pdf_sha256: String,
    pub signed_mode: String,
    pub signature_image: Option<String>,
    pub content_sha256: String,
    pub signed_at: Option<DateTime<Utc>>,
    pub issued_at: DateTime<Utc>,
    pub issued_by: Option<Uuid>,
    pub issued_by_name: Option<String>,
    /// Snapshot imutável da arte/papelaria usada na emissão (JSON de `ArtThemeSnapshot`).
    pub theme_snapshot_json: Option<String>,
    /// SHA-256 do asset de logo usado no cabeçalho (vazio quando fallback vetorial).
    pub logo_asset_sha256: Option<String>,
}

/// Linha de listagem (sem o blob do PDF nem o conteúdo completo).
#[derive(Debug, Clone)]
pub struct IssuedDocumentSummaryRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub dentist_id: Option<Uuid>,
    pub dentist_name: Option<String>,
    pub appointment_id: Option<Uuid>,
    pub template_id: Option<Uuid>,
    pub category: String,
    pub title: String,
    pub metadata_json: String,
    pub pdf_sha256: String,
    pub signed_mode: String,
    pub content_sha256: String,
    pub signed_at: Option<DateTime<Utc>>,
    pub issued_at: DateTime<Utc>,
    pub issued_by: Option<Uuid>,
    pub issued_by_name: Option<String>,
    pub size_bytes: i64,
}

#[derive(Debug, Clone)]
pub struct BrandingAssetRecord {
    pub id: Uuid,
    pub file_name: String,
    pub relative_path: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
    pub size_bytes: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct DocumentArtProfileRecord {
    pub id: Uuid,
    pub name: String,
    pub theme_json: String,
    pub active: bool,
    pub updated_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct DocumentArtOverrideRecord {
    pub doc_type: String,
    pub override_json: String,
    pub updated_by: Option<Uuid>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct WhatsappTemplateRecord {
    pub id: Uuid,
    pub category: String,
    pub title: String,
    pub body_template: String,
    pub active: bool,
    pub sort_order: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// Registros da Fase 6 (financeiro, comissões, caixa e estoque)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PaymentMethodRecord {
    pub id: Uuid,
    pub name: String,
    pub fee_bps: i64,
    pub active: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone)]
pub struct ReceivableRecord {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub budget_id: Option<Uuid>,
    pub budget_code: Option<String>,
    pub plan_id: Option<Uuid>,
    pub description: String,
    pub installment_number: i64,
    pub total_installments: i64,
    pub due_date: String,
    pub amount_cents: i64,
    pub paid_cents: i64,
    pub status: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub cancel_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MedicationRecord {
    pub id: Uuid,
    pub name: String,
    pub active_ingredient: String,
    pub presentation: String,
    pub concentration: String,
    pub pharmaceutical_form: String,
    pub recipe_extenso: String,
    pub notes: Option<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CashMovementRecord {
    pub id: Uuid,
    pub session_id: Uuid,
    pub kind: String,
    pub amount_cents: i64,
    pub reason: String,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CashSessionRecord {
    pub id: Uuid,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub opened_by: Option<Uuid>,
    pub opened_by_name: Option<String>,
    pub closed_by: Option<Uuid>,
    pub closed_by_name: Option<String>,
    pub opening_balance_cents: i64,
    pub expected_closing_cents: Option<i64>,
    pub counted_closing_cents: Option<i64>,
    pub notes: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct PaymentRecord {
    pub id: Uuid,
    pub receipt_number: String,
    pub patient_id: Uuid,
    pub received_at: DateTime<Utc>,
    pub amount_cents: i64,
    pub discount_cents: i64,
    pub card_fee_bps: i64,
    pub net_amount_cents: i64,
    pub method: String,
    pub reference: Option<String>,
    pub notes: Option<String>,
    pub reversed_by_payment_id: Option<Uuid>,
    pub reversal_of_payment_id: Option<Uuid>,
    pub cash_session_id: Option<Uuid>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PaymentRow {
    pub record: PaymentRecord,
    pub patient_name: String,
    pub created_by_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PaymentAllocationRecord {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub receivable_id: Uuid,
    pub allocated_cents: i64,
    /// Desconto concedido nesta alocação (não movimenta o caixa).
    pub discount_cents: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PaymentAllocationRow {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub receivable_id: Uuid,
    pub description: String,
    pub installment_number: i64,
    pub total_installments: i64,
    pub due_date: String,
    pub allocated_cents: i64,
    pub discount_cents: i64,
}

/// Dados gravados atomicamente no registro de um pagamento (ou estorno).
#[derive(Debug, Clone)]
pub struct PaymentTx {
    pub payment: PaymentRecord,
    pub allocations: Vec<PaymentAllocationRecord>,
    pub receivables_update: Vec<ReceivableRecord>,
    /// Atualização do pagamento original (ex.: `reversed_by_payment_id`) no estorno.
    pub original_update: Option<PaymentRecord>,
    pub commissions_insert: Vec<DentistCommissionRecord>,
    pub commissions_cancel: Vec<Uuid>,
}

#[derive(Debug, Clone)]
pub struct ExpenseRecord {
    pub id: Uuid,
    pub description: String,
    pub category: String,
    pub supplier: Option<String>,
    pub amount_cents: i64,
    pub due_date: String,
    pub paid_at: Option<DateTime<Utc>>,
    pub method: Option<String>,
    pub status: String,
    pub recurrence: Option<String>,
    pub dentist_id: Option<Uuid>,
    pub dentist_name: Option<String>,
    pub cash_session_id: Option<Uuid>,
    pub notes: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CommissionPayoutRecord {
    pub id: Uuid,
    pub dentist_id: Uuid,
    pub dentist_name: String,
    pub period_start: String,
    pub period_end: String,
    pub total_cents: i64,
    pub method: Option<String>,
    pub paid_at: DateTime<Utc>,
    pub notes: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub commissions_count: i64,
}

#[derive(Debug, Clone)]
pub struct DentistCommissionRecord {
    pub id: Uuid,
    pub dentist_id: Uuid,
    pub dentist_name: String,
    pub budget_item_id: Option<Uuid>,
    pub procedure_name: Option<String>,
    pub payment_allocation_id: Option<Uuid>,
    pub base_amount_cents: i64,
    pub lab_deduction_cents: i64,
    pub card_fee_deduction_cents: i64,
    pub commission_bps: i64,
    pub commission_amount_cents: i64,
    pub status: String,
    pub payout_id: Option<Uuid>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct FinanceDashboardCounts {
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

#[derive(Debug, Clone)]
pub struct InventoryItemRecord {
    pub id: Uuid,
    pub name: String,
    pub sku: Option<String>,
    pub category: String,
    pub unit: String,
    pub current_qty: i64,
    pub min_qty: i64,
    pub unit_cost_cents: i64,
    pub supplier: Option<String>,
    pub batch: Option<String>,
    pub expires_at: Option<String>,
    pub notes: Option<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct InventoryMovementRecord {
    pub id: Uuid,
    pub item_id: Uuid,
    pub movement_type: String,
    pub qty: i64,
    pub unit_cost_cents: Option<i64>,
    pub reason: Option<String>,
    pub reference: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct InventoryMovementRow {
    pub record: InventoryMovementRecord,
    pub item_name: Option<String>,
    pub created_by_name: Option<String>,
}
