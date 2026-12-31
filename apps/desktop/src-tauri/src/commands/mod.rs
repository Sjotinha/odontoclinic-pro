//! Comandos Tauri finos: apenas recebem DTOs, chamam o caso de uso e devolvem DTO/erro estruturado.
//! Nenhuma regra de negócio, RBAC ou criptografia vive aqui.

use crate::state::AppState;
use odontoclinic_application::ports::StoragePort;
use odontoclinic_infrastructure::lock::eject_volume;
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use tauri::State;

/// Executa trabalho potencialmente pesado (Argon2id, SQLCipher, backup) fora da thread da UI.
async fn blocking<T, F>(f: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    match tauri::async_runtime::spawn_blocking(f).await {
        Ok(result) => result,
        Err(e) => Err(AppError::internal("Não foi possível concluir a operação. Tente novamente.").with_details(e.to_string())),
    }
}

#[tauri::command]
pub async fn app_bootstrap(state: State<'_, AppState>) -> AppResult<BootstrapStatusDto> {
    let core = state.core.clone();
    blocking(move || core.bootstrap_status()).await
}

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> AppResult<AppInfoDto> {
    let mut info = state.core.app_info();
    info.webview2_fixed_runtime = state.webview2_fixed;
    Ok(info)
}

#[tauri::command]
pub async fn system_diagnostics(state: State<'_, AppState>) -> AppResult<SystemDiagnosticsDto> {
    let core = state.core.clone();
    let webview2_fixed = state.webview2_fixed;
    blocking(move || {
        let mut diag = core.system_diagnostics()?;
        diag.webview2_fixed_runtime = webview2_fixed;
        Ok(diag)
    })
    .await
}

#[tauri::command]
pub async fn auth_setup(state: State<'_, AppState>, input: SetupInput) -> AppResult<SetupResult> {
    let core = state.core.clone();
    blocking(move || core.setup(input)).await
}

#[tauri::command]
pub async fn auth_login(state: State<'_, AppState>, input: LoginInput) -> AppResult<SessionDto> {
    let core = state.core.clone();
    blocking(move || core.login(input)).await
}

#[tauri::command]
pub async fn auth_lock(state: State<'_, AppState>) -> AppResult<SessionDto> {
    let core = state.core.clone();
    blocking(move || core.lock()).await
}

#[tauri::command]
pub async fn auth_heartbeat(state: State<'_, AppState>) -> AppResult<SessionDto> {
    let core = state.core.clone();
    blocking(move || core.heartbeat()).await
}

#[tauri::command]
pub async fn auth_touch(state: State<'_, AppState>) -> AppResult<SessionDto> {
    let core = state.core.clone();
    blocking(move || core.touch_activity()).await
}

#[tauri::command]
pub async fn session_current(state: State<'_, AppState>) -> AppResult<SessionDto> {
    let core = state.core.clone();
    blocking(move || core.current_session()).await
}

#[tauri::command]
pub async fn auth_recover(state: State<'_, AppState>, input: RecoverAccessInput) -> AppResult<RecoverAccessResult> {
    let core = state.core.clone();
    blocking(move || core.recover_access(input)).await
}

#[tauri::command]
pub async fn auth_change_password(state: State<'_, AppState>, input: ChangePasswordInput) -> AppResult<()> {
    let core = state.core.clone();
    blocking(move || core.change_password(input)).await
}

#[tauri::command]
pub async fn settings_update_local(
    state: State<'_, AppState>,
    input: UpdateLocalSettingsInput,
) -> AppResult<LocalSettingsDto> {
    let core = state.core.clone();
    blocking(move || core.update_local_settings(input)).await
}

#[tauri::command]
pub async fn audit_list(state: State<'_, AppState>, limit: u32) -> AppResult<AuditListDto> {
    let core = state.core.clone();
    blocking(move || core.list_audit(limit)).await
}

#[tauri::command]
pub async fn backup_create(state: State<'_, AppState>) -> AppResult<BackupInfoDto> {
    let core = state.core.clone();
    blocking(move || core.backup_now()).await
}

#[tauri::command]
pub async fn backup_list(state: State<'_, AppState>) -> AppResult<BackupListDto> {
    let core = state.core.clone();
    blocking(move || core.list_backups()).await
}

#[tauri::command]
pub async fn backup_restore(state: State<'_, AppState>, input: RestoreBackupInput) -> AppResult<RestoreReportDto> {
    let core = state.core.clone();
    blocking(move || core.restore_backup(input)).await
}

/// Prepara a remoção segura: integrity check completo, backup opcional, auditoria, fecha o banco,
/// libera o lock de instância e tenta ejetar o volume removível.
#[tauri::command]
pub async fn safe_removal_prepare(
    state: State<'_, AppState>,
    input: SafeRemovalInput,
) -> AppResult<SafeRemovalReportDto> {
    let core = state.core.clone();
    let mut report = blocking(move || core.prepare_safe_removal(input)).await?;

    // O lock de instância só é liberado depois de o banco estar fechado e a chave descartada.
    let lock = state.instance_lock.lock().take();
    drop(lock);
    report.instance_lock_released = true;

    let eject = eject_volume(&state.runtime_root);
    report.volume_ejected = eject.ejected;
    report.message = format!("{} {}", report.message, eject.message);
    tracing::info!(code = "SAFE_REMOVE_LOCK_RELEASED", ejected = eject.ejected);
    Ok(report)
}

// ---------------------------------------------------------------------------
// Fase 2 — Aparência, cadastros base e painel
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn appearance_update(
    state: State<'_, AppState>,
    input: AppearanceSettings,
) -> AppResult<LocalSettingsDto> {
    let core = state.core.clone();
    blocking(move || core.update_appearance(input)).await
}

#[tauri::command]
pub async fn clinic_get(state: State<'_, AppState>) -> AppResult<ClinicSettingsDto> {
    let core = state.core.clone();
    blocking(move || core.get_clinic_settings()).await
}

#[tauri::command]
pub async fn clinic_update(state: State<'_, AppState>, input: ClinicSettingsDto) -> AppResult<ClinicSettingsDto> {
    let core = state.core.clone();
    blocking(move || core.update_clinic_settings(input)).await
}

#[tauri::command]
pub async fn dentists_list(state: State<'_, AppState>) -> AppResult<Vec<DentistDto>> {
    let core = state.core.clone();
    blocking(move || core.list_dentists()).await
}

#[tauri::command]
pub async fn dentist_save(state: State<'_, AppState>, input: DentistInput) -> AppResult<DentistDto> {
    let core = state.core.clone();
    blocking(move || core.save_dentist(input)).await
}

#[tauri::command]
pub async fn chairs_list(state: State<'_, AppState>) -> AppResult<Vec<ChairDto>> {
    let core = state.core.clone();
    blocking(move || core.list_chairs()).await
}

#[tauri::command]
pub async fn chair_save(state: State<'_, AppState>, input: ChairInput) -> AppResult<ChairDto> {
    let core = state.core.clone();
    blocking(move || core.save_chair(input)).await
}

#[tauri::command]
pub async fn users_list(state: State<'_, AppState>) -> AppResult<Vec<AdminUserDto>> {
    let core = state.core.clone();
    blocking(move || core.list_users()).await
}

#[tauri::command]
pub async fn user_create(state: State<'_, AppState>, input: CreateUserInput) -> AppResult<AdminUserDto> {
    let core = state.core.clone();
    blocking(move || core.create_user(input)).await
}

#[tauri::command]
pub async fn user_update(state: State<'_, AppState>, input: UpdateUserInput) -> AppResult<AdminUserDto> {
    let core = state.core.clone();
    blocking(move || core.update_user(input)).await
}

#[tauri::command]
pub async fn patients_list(state: State<'_, AppState>, filter: PatientFilter) -> AppResult<PatientListDto> {
    let core = state.core.clone();
    blocking(move || core.list_patients(filter)).await
}

#[tauri::command]
pub async fn patient_get(state: State<'_, AppState>, id: String) -> AppResult<PatientDto> {
    let core = state.core.clone();
    blocking(move || core.get_patient(&id)).await
}

#[tauri::command]
pub async fn patient_whatsapp_contact(
    state: State<'_, AppState>,
    input: PatientWhatsappInput,
) -> AppResult<PatientWhatsappResultDto> {
    let core = state.core.clone();
    blocking(move || core.register_patient_whatsapp_contact(input)).await
}

#[tauri::command]
pub async fn patient_save(state: State<'_, AppState>, input: PatientInput) -> AppResult<PatientDto> {
    let core = state.core.clone();
    blocking(move || core.save_patient(input)).await
}

#[tauri::command]
pub async fn patient_set_archived(
    state: State<'_, AppState>,
    id: String,
    archived: bool,
) -> AppResult<PatientDto> {
    let core = state.core.clone();
    blocking(move || core.set_patient_archived(&id, archived)).await
}

#[tauri::command]
pub async fn patient_alert_save(
    state: State<'_, AppState>,
    input: PatientAlertInput,
) -> AppResult<PatientAlertDto> {
    let core = state.core.clone();
    blocking(move || core.save_patient_alert(input)).await
}

#[tauri::command]
pub async fn patient_alert_set_active(
    state: State<'_, AppState>,
    alert_id: String,
    active: bool,
) -> AppResult<PatientAlertDto> {
    let core = state.core.clone();
    blocking(move || core.set_patient_alert_active(&alert_id, active)).await
}

#[tauri::command]
pub async fn price_tables_list(state: State<'_, AppState>) -> AppResult<Vec<PriceTableDto>> {
    let core = state.core.clone();
    blocking(move || core.list_price_tables()).await
}

#[tauri::command]
pub async fn price_table_get(state: State<'_, AppState>, id: String) -> AppResult<PriceTableDetailDto> {
    let core = state.core.clone();
    blocking(move || core.get_price_table(&id)).await
}

#[tauri::command]
pub async fn price_table_save(state: State<'_, AppState>, input: PriceTableInput) -> AppResult<PriceTableDto> {
    let core = state.core.clone();
    blocking(move || core.save_price_table(input)).await
}

#[tauri::command]
pub async fn price_table_set_default(state: State<'_, AppState>, id: String) -> AppResult<Vec<PriceTableDto>> {
    let core = state.core.clone();
    blocking(move || core.set_default_price_table(&id)).await
}

#[tauri::command]
pub async fn price_table_item_upsert(
    state: State<'_, AppState>,
    input: PriceTableItemInput,
) -> AppResult<PriceTableItemDto> {
    let core = state.core.clone();
    blocking(move || core.upsert_price_table_item(input)).await
}

#[tauri::command]
pub async fn price_table_item_remove(state: State<'_, AppState>, item_id: String) -> AppResult<()> {
    let core = state.core.clone();
    blocking(move || core.remove_price_table_item(&item_id)).await
}

#[tauri::command]
pub async fn procedures_list(state: State<'_, AppState>, include_inactive: bool) -> AppResult<Vec<ProcedureDto>> {
    let core = state.core.clone();
    blocking(move || core.list_procedures(include_inactive)).await
}

#[tauri::command]
pub async fn procedure_save(state: State<'_, AppState>, input: ProcedureInput) -> AppResult<ProcedureDto> {
    let core = state.core.clone();
    blocking(move || core.save_procedure(input)).await
}

#[tauri::command]
pub async fn dashboard_summary(state: State<'_, AppState>) -> AppResult<DashboardSummaryDto> {
    let core = state.core.clone();
    blocking(move || core.dashboard_summary()).await
}

// ---------------------------------------------------------------------------
// Fase 3 — Agenda interativa
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn agenda_list(state: State<'_, AppState>, filter: AgendaFilter) -> AppResult<AgendaListDto> {
    let core = state.core.clone();
    blocking(move || core.list_agenda(filter)).await
}

#[tauri::command]
pub async fn appointment_save(
    state: State<'_, AppState>,
    input: AppointmentInput,
) -> AppResult<SaveAppointmentResult> {
    let core = state.core.clone();
    blocking(move || core.save_appointment(input)).await
}

#[tauri::command]
pub async fn appointment_set_status(
    state: State<'_, AppState>,
    input: AppointmentStatusInput,
) -> AppResult<AppointmentDto> {
    let core = state.core.clone();
    blocking(move || core.set_appointment_status(input)).await
}

#[tauri::command]
pub async fn appointment_whatsapp_contact(
    state: State<'_, AppState>,
    input: AppointmentWhatsappInput,
) -> AppResult<AppointmentDto> {
    let core = state.core.clone();
    blocking(move || core.register_whatsapp_contact(input)).await
}

#[tauri::command]
pub async fn appointment_history_list(
    state: State<'_, AppState>,
    appointment_id: String,
) -> AppResult<Vec<AppointmentHistoryDto>> {
    let core = state.core.clone();
    blocking(move || core.list_appointment_history(&appointment_id)).await
}

#[tauri::command]
pub async fn schedule_block_save(
    state: State<'_, AppState>,
    input: ScheduleBlockInput,
) -> AppResult<ScheduleBlockDto> {
    let core = state.core.clone();
    blocking(move || core.save_schedule_block(input)).await
}

#[tauri::command]
pub async fn schedule_block_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    let core = state.core.clone();
    blocking(move || core.delete_schedule_block(&id)).await
}

#[tauri::command]
pub async fn whatsapp_link(
    state: State<'_, AppState>,
    phone: String,
    message: String,
) -> AppResult<WhatsappLinkDto> {
    let core = state.core.clone();
    blocking(move || core.whatsapp_link(&phone, &message)).await
}

#[tauri::command]
pub async fn whatsapp_open(
    state: State<'_, AppState>,
    phone: String,
    message: String,
) -> AppResult<WhatsappLinkDto> {
    let core = state.core.clone();
    let link = blocking(move || core.whatsapp_link(&phone, &message)).await?;
    odontoclinic_infrastructure::system::open_external_whatsapp_url(&link.url)?;
    tracing::info!(code = "WHATSAPP_LINK_OPENED");
    Ok(link)
}

// ---------------------------------------------------------------------------
// Fase 4 — Anamnese, odontograma, orçamentos e evolução clínica
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn anamnesis_list(state: State<'_, AppState>, patient_id: String) -> AppResult<Vec<AnamnesisDto>> {
    let core = state.core.clone();
    blocking(move || core.list_anamnesis(&patient_id)).await
}

#[tauri::command]
pub async fn anamnesis_save(state: State<'_, AppState>, input: AnamnesisInput) -> AppResult<AnamnesisDto> {
    let core = state.core.clone();
    blocking(move || core.save_anamnesis(input)).await
}

#[tauri::command]
pub async fn odontogram_get(state: State<'_, AppState>, patient_id: String) -> AppResult<OdontogramDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_get(&patient_id)).await
}

#[tauri::command]
pub async fn odontogram_add(state: State<'_, AppState>, input: OdontogramInput) -> AppResult<OdontogramDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_add(input)).await
}

#[tauri::command]
pub async fn odontogram_apply_budget_item(
    state: State<'_, AppState>,
    input: OdontogramApplyInput,
) -> AppResult<OdontogramDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_apply_budget_item(input)).await
}

#[tauri::command]
pub async fn budgets_list(state: State<'_, AppState>, filter: BudgetFilter) -> AppResult<Vec<BudgetSummaryDto>> {
    let core = state.core.clone();
    blocking(move || core.list_budgets(filter)).await
}

#[tauri::command]
pub async fn budget_get(state: State<'_, AppState>, id: String) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.get_budget(&id)).await
}

#[tauri::command]
pub async fn budget_save(state: State<'_, AppState>, input: BudgetInput) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.save_budget(input)).await
}

#[tauri::command]
pub async fn budget_plan_save(state: State<'_, AppState>, input: BudgetPlanInput) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.save_budget_plan(input)).await
}

#[tauri::command]
pub async fn budget_plan_remove(
    state: State<'_, AppState>,
    budget_id: String,
    plan_id: String,
) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.remove_budget_plan(&budget_id, &plan_id)).await
}

#[tauri::command]
pub async fn budget_plan_select(
    state: State<'_, AppState>,
    budget_id: String,
    plan_id: String,
) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.select_budget_plan(&budget_id, &plan_id)).await
}

#[tauri::command]
pub async fn budget_item_save(state: State<'_, AppState>, input: BudgetItemInput) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.save_budget_item(input)).await
}

#[tauri::command]
pub async fn budget_item_remove(
    state: State<'_, AppState>,
    budget_id: String,
    item_id: String,
) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.remove_budget_item(&budget_id, &item_id)).await
}

#[tauri::command]
pub async fn budget_item_set_execution(
    state: State<'_, AppState>,
    input: BudgetItemExecutionInput,
) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.set_budget_item_execution(input)).await
}

#[tauri::command]
pub async fn budget_status_set(state: State<'_, AppState>, input: BudgetStatusInput) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.set_budget_status(input)).await
}

#[tauri::command]
pub async fn budget_approve(state: State<'_, AppState>, input: BudgetApproveInput) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.approve_budget(input)).await
}

#[tauri::command]
pub async fn evolutions_list(state: State<'_, AppState>, patient_id: String) -> AppResult<Vec<EvolutionDto>> {
    let core = state.core.clone();
    blocking(move || core.list_evolutions(&patient_id)).await
}

#[tauri::command]
pub async fn evolution_save(state: State<'_, AppState>, input: EvolutionInput) -> AppResult<EvolutionDto> {
    let core = state.core.clone();
    blocking(move || core.save_evolution(input)).await
}

#[tauri::command]
pub async fn evolution_update(state: State<'_, AppState>, input: EvolutionUpdateInput) -> AppResult<EvolutionDto> {
    let core = state.core.clone();
    blocking(move || core.update_evolution(input)).await
}

#[tauri::command]
pub async fn evolution_addendum_add(
    state: State<'_, AppState>,
    input: EvolutionAddendumInput,
) -> AppResult<EvolutionDto> {
    let core = state.core.clone();
    blocking(move || core.add_evolution_addendum(input)).await
}

#[tauri::command]
pub async fn document_templates_list(
    state: State<'_, AppState>,
    category: Option<String>,
    include_inactive: Option<bool>,
) -> AppResult<Vec<DocumentTemplateDto>> {
    let core = state.core.clone();
    blocking(move || core.list_document_templates(category.as_deref(), include_inactive.unwrap_or(false))).await
}

#[tauri::command]
pub async fn document_template_save(
    state: State<'_, AppState>,
    input: DocumentTemplateInput,
) -> AppResult<DocumentTemplateDto> {
    let core = state.core.clone();
    blocking(move || core.save_document_template(input)).await
}

#[tauri::command]
pub async fn document_preview(
    state: State<'_, AppState>,
    input: DocumentPreviewInput,
) -> AppResult<DocumentPreviewDto> {
    let core = state.core.clone();
    blocking(move || core.preview_document(input)).await
}

#[tauri::command]
pub async fn document_preview_pdf(
    state: State<'_, AppState>,
    input: DocumentPreviewInput,
) -> AppResult<PdfArtifactDto> {
    let core = state.core.clone();
    blocking(move || core.preview_document_pdf(input)).await
}

#[tauri::command]
pub async fn document_issue(
    state: State<'_, AppState>,
    input: DocumentIssueInput,
) -> AppResult<IssuedDocumentDto> {
    let core = state.core.clone();
    blocking(move || core.issue_document(input)).await
}

#[tauri::command]
pub async fn document_issue_anamnesis(
    state: State<'_, AppState>,
    input: AnamnesisPdfInput,
) -> AppResult<IssuedDocumentDto> {
    let core = state.core.clone();
    blocking(move || core.issue_anamnesis_pdf(input)).await
}

#[tauri::command]
pub async fn documents_list(
    state: State<'_, AppState>,
    filter: DocumentFilter,
) -> AppResult<Vec<IssuedDocumentSummaryDto>> {
    let core = state.core.clone();
    blocking(move || core.list_issued_documents(filter)).await
}

#[tauri::command]
pub async fn document_get(state: State<'_, AppState>, id: String) -> AppResult<IssuedDocumentDto> {
    let core = state.core.clone();
    blocking(move || core.get_issued_document(&id)).await
}

#[tauri::command]
pub async fn document_pdf(state: State<'_, AppState>, id: String) -> AppResult<IssuedDocumentPdfDto> {
    let core = state.core.clone();
    blocking(move || core.document_pdf(&id)).await
}

#[tauri::command]
pub async fn document_save_copy(
    state: State<'_, AppState>,
    id: String,
    reason: String,
) -> AppResult<SavedDocumentDto> {
    let core = state.core.clone();
    blocking(move || core.save_document_copy_audited(&id, &reason)).await
}

#[tauri::command]
pub async fn document_print(state: State<'_, AppState>, id: String) -> AppResult<SavedDocumentDto> {
    let core = state.core.clone();
    let docs_dir = state.runtime_root.join("data").join("documents");
    blocking(move || {
        let saved = core.prepare_document_print(&id)?;
        odontoclinic_infrastructure::system::print_pdf_file(&saved.path, &docs_dir)?;
        Ok(saved)
    })
    .await
}

// ---------------------------------------------------------------------------
// Lote 9: artes/papelarias de PDF e branding
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn document_art_state(state: State<'_, AppState>) -> AppResult<DocumentArtStateDto> {
    let core = state.core.clone();
    blocking(move || core.document_art_state()).await
}

#[tauri::command]
pub async fn document_art_save(
    state: State<'_, AppState>,
    input: DocumentArtSaveInput,
) -> AppResult<DocumentArtStateDto> {
    let core = state.core.clone();
    blocking(move || core.save_document_art(input)).await
}

#[tauri::command]
pub async fn document_art_override_save(
    state: State<'_, AppState>,
    input: DocumentArtOverrideInput,
) -> AppResult<DocumentArtStateDto> {
    let core = state.core.clone();
    blocking(move || core.save_document_art_override(input)).await
}

#[tauri::command]
pub async fn document_art_override_reset(
    state: State<'_, AppState>,
    doc_type: String,
) -> AppResult<DocumentArtStateDto> {
    let core = state.core.clone();
    blocking(move || core.reset_document_art_override(&doc_type)).await
}

#[tauri::command]
pub async fn branding_logo_upload(
    state: State<'_, AppState>,
    input: BrandingLogoUploadInput,
) -> AppResult<BrandingAssetDto> {
    let core = state.core.clone();
    blocking(move || core.upload_branding_logo(input)).await
}

#[tauri::command]
pub async fn branding_asset_data_url(state: State<'_, AppState>, asset_id: String) -> AppResult<String> {
    let core = state.core.clone();
    blocking(move || core.branding_asset_data_url(&asset_id)).await
}

#[tauri::command]
pub async fn document_art_export(state: State<'_, AppState>) -> AppResult<DocumentArtExportDto> {
    let core = state.core.clone();
    blocking(move || core.export_document_art()).await
}

#[tauri::command]
pub async fn document_art_import(
    state: State<'_, AppState>,
    input: DocumentArtImportInput,
) -> AppResult<DocumentArtStateDto> {
    let core = state.core.clone();
    blocking(move || core.import_document_art(input)).await
}

#[tauri::command]
pub async fn document_art_test_pdf(
    state: State<'_, AppState>,
    input: DocumentArtTestPdfInput,
) -> AppResult<PdfArtifactDto> {
    let core = state.core.clone();
    blocking(move || core.generate_document_art_test_pdf(input)).await
}

#[tauri::command]
pub async fn budget_pdf(state: State<'_, AppState>, budget_id: String) -> AppResult<PdfArtifactDto> {
    let core = state.core.clone();
    blocking(move || core.generate_budget_pdf(&budget_id)).await
}

// ---------------------------------------------------------------------------
// Fase 6: financeiro, comissões, caixa, estoque e PDFs gerados
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn payment_methods_list(state: State<'_, AppState>) -> AppResult<Vec<PaymentMethodDto>> {
    let core = state.core.clone();
    blocking(move || core.list_payment_methods()).await
}

#[tauri::command]
pub async fn receivables_list(state: State<'_, AppState>, filter: ReceivableFilter) -> AppResult<Vec<ReceivableDto>> {
    let core = state.core.clone();
    blocking(move || core.list_receivables(filter)).await
}

#[tauri::command]
pub async fn receivable_save(state: State<'_, AppState>, input: ReceivableInput) -> AppResult<Vec<ReceivableDto>> {
    let core = state.core.clone();
    blocking(move || core.save_receivable(input)).await
}

#[tauri::command]
pub async fn receivable_cancel(state: State<'_, AppState>, input: ReceivableCancelInput) -> AppResult<ReceivableDto> {
    let core = state.core.clone();
    blocking(move || core.cancel_receivable(input)).await
}

#[tauri::command]
pub async fn receivables_generate_from_budget(
    state: State<'_, AppState>,
    input: BudgetReceivablesInput,
) -> AppResult<Vec<ReceivableDto>> {
    let core = state.core.clone();
    blocking(move || core.generate_receivables_from_budget(input)).await
}

#[tauri::command]
pub async fn payments_list(state: State<'_, AppState>, filter: PaymentFilter) -> AppResult<Vec<PaymentDto>> {
    let core = state.core.clone();
    blocking(move || core.list_payments(filter)).await
}

#[tauri::command]
pub async fn payment_create(state: State<'_, AppState>, input: PaymentInput) -> AppResult<PaymentDto> {
    let core = state.core.clone();
    blocking(move || core.create_payment(input)).await
}

#[tauri::command]
pub async fn payment_reverse(state: State<'_, AppState>, input: PaymentRefundInput) -> AppResult<PaymentDto> {
    let core = state.core.clone();
    blocking(move || core.reverse_payment(input)).await
}

#[tauri::command]
pub async fn payment_receipt_pdf(state: State<'_, AppState>, id: String) -> AppResult<PdfArtifactDto> {
    let core = state.core.clone();
    blocking(move || core.payment_receipt_pdf(&id)).await
}

#[tauri::command]
pub async fn expenses_list(state: State<'_, AppState>, filter: ExpenseFilter) -> AppResult<Vec<ExpenseDto>> {
    let core = state.core.clone();
    blocking(move || core.list_expenses(filter)).await
}

#[tauri::command]
pub async fn expense_save(state: State<'_, AppState>, input: ExpenseInput) -> AppResult<ExpenseDto> {
    let core = state.core.clone();
    blocking(move || core.save_expense(input)).await
}

#[tauri::command]
pub async fn expense_pay(state: State<'_, AppState>, input: ExpensePayInput) -> AppResult<ExpenseDto> {
    let core = state.core.clone();
    blocking(move || core.pay_expense(input)).await
}

#[tauri::command]
pub async fn expense_cancel(state: State<'_, AppState>, input: ExpenseCancelInput) -> AppResult<ExpenseDto> {
    let core = state.core.clone();
    blocking(move || core.cancel_expense(input)).await
}

#[tauri::command]
pub async fn cash_current(state: State<'_, AppState>) -> AppResult<Option<CashSessionDto>> {
    let core = state.core.clone();
    blocking(move || core.current_cash_session()).await
}

#[tauri::command]
pub async fn cash_open(state: State<'_, AppState>, input: CashSessionOpenInput) -> AppResult<CashSessionDto> {
    let core = state.core.clone();
    blocking(move || core.open_cash_session(input)).await
}

#[tauri::command]
pub async fn cash_close(state: State<'_, AppState>, input: CashSessionCloseInput) -> AppResult<CashSessionDto> {
    let core = state.core.clone();
    blocking(move || core.close_cash_session(input)).await
}

#[tauri::command]
pub async fn cash_movement_create(
    state: State<'_, AppState>,
    input: CashMovementInput,
) -> AppResult<CashSessionDto> {
    let core = state.core.clone();
    blocking(move || core.register_cash_movement(input)).await
}

#[tauri::command]
pub async fn cash_sessions_list(state: State<'_, AppState>, limit: Option<i64>) -> AppResult<Vec<CashSessionSummaryDto>> {
    let core = state.core.clone();
    blocking(move || core.list_cash_sessions(limit)).await
}

#[tauri::command]
pub async fn cash_session_get(state: State<'_, AppState>, id: String) -> AppResult<CashSessionDto> {
    let core = state.core.clone();
    blocking(move || core.get_cash_session(&id)).await
}

#[tauri::command]
pub async fn cash_session_pdf(state: State<'_, AppState>, id: String) -> AppResult<PdfArtifactDto> {
    let core = state.core.clone();
    blocking(move || core.cash_session_pdf(&id)).await
}

#[tauri::command]
pub async fn medications_list(state: State<'_, AppState>, filter: MedicationFilter) -> AppResult<Vec<MedicationDto>> {
    let core = state.core.clone();
    blocking(move || core.list_medications(filter)).await
}

#[tauri::command]
pub async fn medication_save(state: State<'_, AppState>, input: MedicationInput) -> AppResult<MedicationDto> {
    let core = state.core.clone();
    blocking(move || core.save_medication(input)).await
}

#[tauri::command]
pub async fn commissions_list(state: State<'_, AppState>, filter: CommissionFilter) -> AppResult<Vec<DentistCommissionDto>> {
    let core = state.core.clone();
    blocking(move || core.list_commissions(filter)).await
}

#[tauri::command]
pub async fn commission_summary(
    state: State<'_, AppState>,
    dentist_id: Option<String>,
) -> AppResult<CommissionSummaryDto> {
    let core = state.core.clone();
    blocking(move || core.commission_summary(dentist_id.as_deref())).await
}

#[tauri::command]
pub async fn commission_payout_create(
    state: State<'_, AppState>,
    input: CommissionPayoutInput,
) -> AppResult<CommissionPayoutDto> {
    let core = state.core.clone();
    blocking(move || core.create_commission_payout(input)).await
}

#[tauri::command]
pub async fn commission_payouts_list(
    state: State<'_, AppState>,
    dentist_id: Option<String>,
) -> AppResult<Vec<CommissionPayoutDto>> {
    let core = state.core.clone();
    blocking(move || core.list_commission_payouts(dentist_id.as_deref())).await
}

#[tauri::command]
pub async fn commission_statement_pdf(
    state: State<'_, AppState>,
    input: CommissionStatementInput,
) -> AppResult<PdfArtifactDto> {
    let core = state.core.clone();
    blocking(move || core.commission_statement_pdf(input)).await
}

#[tauri::command]
pub async fn inventory_items_list(state: State<'_, AppState>, filter: InventoryFilter) -> AppResult<Vec<InventoryItemDto>> {
    let core = state.core.clone();
    blocking(move || core.list_inventory_items(filter)).await
}

#[tauri::command]
pub async fn inventory_item_save(state: State<'_, AppState>, input: InventoryItemInput) -> AppResult<InventoryItemDto> {
    let core = state.core.clone();
    blocking(move || core.save_inventory_item(input)).await
}

#[tauri::command]
pub async fn inventory_movements_list(state: State<'_, AppState>, item_id: String) -> AppResult<Vec<InventoryMovementDto>> {
    let core = state.core.clone();
    blocking(move || core.list_inventory_movements(&item_id)).await
}

#[tauri::command]
pub async fn inventory_movement_create(
    state: State<'_, AppState>,
    input: InventoryMovementInput,
) -> AppResult<InventoryMovementDto> {
    let core = state.core.clone();
    blocking(move || core.create_inventory_movement(input)).await
}

#[tauri::command]
pub async fn pdf_artifact_save(state: State<'_, AppState>, input: PdfArtifactSaveInput) -> AppResult<SavedDocumentDto> {
    let core = state.core.clone();
    blocking(move || core.save_pdf_artifact(input)).await
}

#[tauri::command]
pub async fn pdf_artifact_print(state: State<'_, AppState>, input: PdfArtifactSaveInput) -> AppResult<SavedDocumentDto> {
    let core = state.core.clone();
    let docs_dir = state.runtime_root.join("data").join("documents");
    blocking(move || {
        let saved = core.print_pdf_artifact(input)?;
        odontoclinic_infrastructure::system::print_pdf_file(&saved.path, &docs_dir)?;
        Ok(saved)
    })
    .await
}

#[tauri::command]
pub async fn dashboard_finance_series(state: State<'_, AppState>) -> AppResult<Vec<DashboardFinancePointDto>> {
    let core = state.core.clone();
    blocking(move || core.dashboard_finance_series()).await
}

#[tauri::command]
pub async fn whatsapp_templates_list(
    state: State<'_, AppState>,
    include_inactive: Option<bool>,
) -> AppResult<Vec<WhatsappTemplateDto>> {
    let core = state.core.clone();
    blocking(move || core.list_whatsapp_templates(include_inactive.unwrap_or(false))).await
}

#[tauri::command]
pub async fn whatsapp_template_save(
    state: State<'_, AppState>,
    input: WhatsappTemplateInput,
) -> AppResult<WhatsappTemplateDto> {
    let core = state.core.clone();
    blocking(move || core.save_whatsapp_template(input)).await
}

#[tauri::command]
pub async fn whatsapp_template_render(
    state: State<'_, AppState>,
    input: WhatsappRenderInput,
) -> AppResult<WhatsappRenderDto> {
    let core = state.core.clone();
    blocking(move || core.render_whatsapp_template(input)).await
}

// ---------------------------------------------------------------------------
// Fase 8 — Prontuário CFO, odontograma em camadas, anexos, LGPD e PDFs
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn clinic_cfo_get(state: State<'_, AppState>) -> AppResult<ClinicCfoDto> {
    let core = state.core.clone();
    blocking(move || core.clinic_cfo_get()).await
}

#[tauri::command]
pub async fn clinic_cfo_save(state: State<'_, AppState>, input: ClinicCfoDto) -> AppResult<ClinicCfoDto> {
    let core = state.core.clone();
    blocking(move || core.clinic_cfo_save(input)).await
}

#[tauri::command]
pub async fn patient_cfo_get(state: State<'_, AppState>, patient_id: String) -> AppResult<PatientCfoExtraDto> {
    let core = state.core.clone();
    blocking(move || core.patient_cfo_get(&patient_id)).await
}

#[tauri::command]
pub async fn patient_cfo_save(
    state: State<'_, AppState>,
    patient_id: String,
    input: PatientCfoExtraDto,
) -> AppResult<PatientCfoExtraDto> {
    let core = state.core.clone();
    blocking(move || core.patient_cfo_save(&patient_id, input)).await
}

#[tauri::command]
pub async fn patient_retention(state: State<'_, AppState>, patient_id: String) -> AppResult<PatientRetentionDto> {
    let core = state.core.clone();
    blocking(move || core.patient_retention(&patient_id)).await
}

#[tauri::command]
pub async fn odontogram_add_layered(
    state: State<'_, AppState>,
    input: OdontogramLayerInput,
) -> AppResult<OdontogramDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_add_layered(input)).await
}

#[tauri::command]
pub async fn odontogram_add_addendum(
    state: State<'_, AppState>,
    input: OdontogramAddendumInput,
) -> AppResult<OdontogramDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_add_addendum(input)).await
}

#[tauri::command]
pub async fn odontogram_freeze(
    state: State<'_, AppState>,
    input: OdontogramFreezeInput,
) -> AppResult<OdontogramDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_freeze(input)).await
}

#[tauri::command]
pub async fn odontogram_save_descriptive(
    state: State<'_, AppState>,
    input: OdontogramDescriptiveInput,
) -> AppResult<OdontogramDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_save_descriptive(input)).await
}

#[tauri::command]
pub async fn odontogram_pdf(
    state: State<'_, AppState>,
    input: OdontogramPdfInput,
) -> AppResult<IssuedDocumentDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_pdf(input)).await
}

#[tauri::command]
pub async fn odontogram_add_to_budget(
    state: State<'_, AppState>,
    input: OdontogramBudgetInput,
) -> AppResult<BudgetDto> {
    let core = state.core.clone();
    blocking(move || core.odontogram_add_to_budget(input)).await
}

#[tauri::command]
pub async fn anamnesis_save_cfo(
    state: State<'_, AppState>,
    input: AnamnesisCfoInput,
) -> AppResult<AnamnesisDto> {
    let core = state.core.clone();
    blocking(move || core.save_anamnesis_cfo(input)).await
}

#[tauri::command]
pub async fn evolution_retify(
    state: State<'_, AppState>,
    input: EvolutionAddendumInput,
) -> AppResult<EvolutionDto> {
    let core = state.core.clone();
    blocking(move || core.retify_evolution(input)).await
}

#[tauri::command]
pub async fn physical_exam_list(
    state: State<'_, AppState>,
    patient_id: String,
) -> AppResult<Vec<PhysicalExamDto>> {
    let core = state.core.clone();
    blocking(move || core.list_physical_exams(&patient_id)).await
}

#[tauri::command]
pub async fn physical_exam_save(
    state: State<'_, AppState>,
    input: PhysicalExamInput,
) -> AppResult<PhysicalExamDto> {
    let core = state.core.clone();
    blocking(move || core.save_physical_exam(input)).await
}

#[tauri::command]
pub async fn clinical_diagnosis_list(
    state: State<'_, AppState>,
    patient_id: String,
) -> AppResult<Vec<ClinicalDiagnosisDto>> {
    let core = state.core.clone();
    blocking(move || core.list_clinical_diagnoses(&patient_id)).await
}

#[tauri::command]
pub async fn clinical_diagnosis_add(
    state: State<'_, AppState>,
    input: ClinicalDiagnosisInput,
) -> AppResult<ClinicalDiagnosisDto> {
    let core = state.core.clone();
    blocking(move || core.add_clinical_diagnosis(input)).await
}

#[tauri::command]
pub async fn cfo_annex_templates(state: State<'_, AppState>) -> AppResult<Vec<CfoAnnexTemplateDto>> {
    let core = state.core.clone();
    blocking(move || core.cfo_annex_templates()).await
}

#[tauri::command]
pub async fn cfo_annex_list(state: State<'_, AppState>, patient_id: String) -> AppResult<Vec<CfoAnnexDto>> {
    let core = state.core.clone();
    blocking(move || core.list_cfo_annexes(&patient_id)).await
}

#[tauri::command]
pub async fn cfo_annex_get(state: State<'_, AppState>, id: String) -> AppResult<CfoAnnexDto> {
    let core = state.core.clone();
    blocking(move || core.get_cfo_annex(&id)).await
}

#[tauri::command]
pub async fn cfo_annex_save(state: State<'_, AppState>, input: CfoAnnexInput) -> AppResult<CfoAnnexDto> {
    let core = state.core.clone();
    blocking(move || core.save_cfo_annex(input)).await
}

#[tauri::command]
pub async fn cfo_annex_issue(state: State<'_, AppState>, input: CfoAnnexIssueInput) -> AppResult<CfoAnnexDto> {
    let core = state.core.clone();
    blocking(move || core.issue_cfo_annex(input)).await
}

#[tauri::command]
pub async fn cfo_annex_revoke(state: State<'_, AppState>, input: CfoAnnexRevokeInput) -> AppResult<CfoAnnexDto> {
    let core = state.core.clone();
    blocking(move || core.revoke_cfo_annex(input)).await
}

#[tauri::command]
pub async fn patient_access_list(
    state: State<'_, AppState>,
    patient_id: String,
    limit: Option<u32>,
) -> AppResult<Vec<PatientAccessDto>> {
    let core = state.core.clone();
    blocking(move || core.list_patient_access(&patient_id, limit)).await
}

#[tauri::command]
pub async fn patient_record_export(
    state: State<'_, AppState>,
    input: PatientRecordExportInput,
) -> AppResult<PatientRecordExportDto> {
    let core = state.core.clone();
    blocking(move || core.export_patient_record(input)).await
}

/// Usado apenas em testes de compilação: mantém a porta de storage referenciada no crate desktop.
#[allow(dead_code)]
fn _storage_port_marker(storage: &dyn StoragePort) -> String {
    storage.portable_root()
}
