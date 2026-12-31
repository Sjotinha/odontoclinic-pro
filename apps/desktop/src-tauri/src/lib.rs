//! Ponto de entrada do aplicativo desktop Tauri 2.
//!
//! Ordem de inicialização: caminhos portáteis → pastas → logs → WebView2 fixo opcional →
//! lock de instância única → storage SQLCipher → núcleo da aplicação → janela.

mod commands;
mod state;

use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::SystemClock;
use odontoclinic_infrastructure::lock::{configure_webview2_fixed_runtime, show_error_box, InstanceLock};
use odontoclinic_infrastructure::logging::init_logging;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use parking_lot::Mutex;
use state::AppState;
use std::sync::Arc;
use tauri::Manager;

pub fn run() {
    let paths = match PortablePaths::from_current_exe() {
        Ok(p) => p,
        Err(e) => {
            show_error_box("OdontoClinic Pro", &format!("Falha ao resolver a pasta portátil: {e}"));
            std::process::exit(1);
        }
    };
    if let Err(e) = paths.ensure_dirs() {
        show_error_box("OdontoClinic Pro", &e.message);
        std::process::exit(1);
    }
    if let Err(e) = init_logging(&paths.logs_dir) {
        show_error_box("OdontoClinic Pro", &e.message);
        std::process::exit(1);
    }
    tracing::info!(code = "APP_START", version = env!("CARGO_PKG_VERSION"));

    // Se houver WebView2 Fixed Version em runtime/, usa antes de o Tauri criar a webview.
    let webview2_fixed = configure_webview2_fixed_runtime(paths.root());

    // Instância única: lock exclusivo no arquivo + mutex nomeado por pasta base.
    let instance_lock = match InstanceLock::acquire(paths.root(), &paths.lock_file) {
        Ok(lock) => lock,
        Err(e) => {
            tracing::warn!(code = "APP_INSTANCE_BLOCKED");
            show_error_box("OdontoClinic Pro", &e.message);
            std::process::exit(1);
        }
    };

    let storage = Arc::new(SqliteStorage::new(paths.clone()));
    let core = Arc::new(AppCore::production(storage, Arc::new(SystemClock)));

    let app_state = AppState {
        core,
        instance_lock: Mutex::new(Some(instance_lock)),
        runtime_root: paths.root().to_path_buf(),
        webview2_fixed,
    };

    let app = tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::app_bootstrap,
            commands::app_info,
            commands::system_diagnostics,
            commands::auth_setup,
            commands::auth_login,
            commands::auth_lock,
            commands::auth_heartbeat,
            commands::auth_touch,
            commands::session_current,
            commands::auth_recover,
            commands::auth_change_password,
            commands::settings_update_local,
            commands::audit_list,
            commands::backup_create,
            commands::backup_list,
            commands::backup_restore,
            commands::safe_removal_prepare,
            commands::appearance_update,
            commands::clinic_get,
            commands::clinic_update,
            commands::dentists_list,
            commands::dentist_save,
            commands::chairs_list,
            commands::chair_save,
            commands::users_list,
            commands::user_create,
            commands::user_update,
            commands::patients_list,
            commands::patient_get,
            commands::patient_whatsapp_contact,
            commands::patient_save,
            commands::patient_set_archived,
            commands::patient_alert_save,
            commands::patient_alert_set_active,
            commands::price_tables_list,
            commands::price_table_get,
            commands::price_table_save,
            commands::price_table_set_default,
            commands::price_table_item_upsert,
            commands::price_table_item_remove,
            commands::procedures_list,
            commands::procedure_save,
            commands::dashboard_summary,
            commands::agenda_list,
            commands::appointment_save,
            commands::appointment_set_status,
            commands::appointment_whatsapp_contact,
            commands::appointment_history_list,
            commands::schedule_block_save,
            commands::schedule_block_delete,
            commands::whatsapp_link,
            commands::whatsapp_open,
            commands::anamnesis_list,
            commands::anamnesis_save,
            commands::odontogram_get,
            commands::odontogram_add,
            commands::odontogram_apply_budget_item,
            commands::budgets_list,
            commands::budget_get,
            commands::budget_save,
            commands::budget_plan_save,
            commands::budget_plan_remove,
            commands::budget_plan_select,
            commands::budget_item_save,
            commands::budget_item_remove,
            commands::budget_item_set_execution,
            commands::budget_status_set,
            commands::budget_approve,
            commands::evolutions_list,
            commands::evolution_save,
            commands::evolution_update,
            commands::evolution_addendum_add,
            commands::document_templates_list,
            commands::document_template_save,
            commands::document_preview,
            commands::document_preview_pdf,
            commands::document_issue,
            commands::document_issue_anamnesis,
            commands::documents_list,
            commands::document_get,
            commands::document_pdf,
            commands::document_save_copy,
            commands::document_print,
            commands::document_art_state,
            commands::document_art_save,
            commands::document_art_override_save,
            commands::document_art_override_reset,
            commands::branding_logo_upload,
            commands::branding_asset_data_url,
            commands::document_art_export,
            commands::document_art_import,
            commands::document_art_test_pdf,
            commands::budget_pdf,
            commands::payment_methods_list,
            commands::receivables_list,
            commands::receivable_save,
            commands::receivable_cancel,
            commands::receivables_generate_from_budget,
            commands::payments_list,
            commands::payment_create,
            commands::payment_reverse,
            commands::payment_receipt_pdf,
            commands::expenses_list,
            commands::expense_save,
            commands::expense_pay,
            commands::expense_cancel,
            commands::cash_current,
            commands::cash_open,
            commands::cash_close,
            commands::cash_movement_create,
            commands::cash_sessions_list,
            commands::cash_session_get,
            commands::cash_session_pdf,
            commands::commissions_list,
            commands::commission_summary,
            commands::commission_payout_create,
            commands::commission_payouts_list,
            commands::commission_statement_pdf,
            commands::inventory_items_list,
            commands::inventory_item_save,
            commands::inventory_movements_list,
            commands::inventory_movement_create,
            commands::medications_list,
            commands::medication_save,
            commands::pdf_artifact_save,
            commands::pdf_artifact_print,
            commands::dashboard_finance_series,
            commands::whatsapp_templates_list,
            commands::whatsapp_template_save,
            commands::whatsapp_template_render,
            commands::clinic_cfo_get,
            commands::clinic_cfo_save,
            commands::patient_cfo_get,
            commands::patient_cfo_save,
            commands::patient_retention,
            commands::odontogram_add_layered,
            commands::odontogram_add_addendum,
            commands::odontogram_freeze,
            commands::odontogram_save_descriptive,
            commands::odontogram_pdf,
            commands::odontogram_add_to_budget,
            commands::anamnesis_save_cfo,
            commands::evolution_retify,
            commands::physical_exam_list,
            commands::physical_exam_save,
            commands::clinical_diagnosis_list,
            commands::clinical_diagnosis_add,
            commands::cfo_annex_templates,
            commands::cfo_annex_list,
            commands::cfo_annex_get,
            commands::cfo_annex_save,
            commands::cfo_annex_issue,
            commands::cfo_annex_revoke,
            commands::patient_access_list,
            commands::patient_record_export,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    state.shutdown();
                }
            }
        })
        .build(tauri::generate_context!())
        .unwrap_or_else(|e| {
            show_error_box("OdontoClinic Pro", &format!("Falha ao iniciar a interface: {e}"));
            std::process::exit(1);
        });

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.shutdown();
            }
            tracing::info!(code = "APP_EXIT");
        }
    });
}
