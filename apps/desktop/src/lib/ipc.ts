import { invoke } from "@tauri-apps/api/core";
import type {
  AdminUser,
  AgendaFilter,
  AgendaList,
  Anamnesis,
  AnamnesisInput,
  AnamnesisPdfInput,
  AppearanceSettings,
  AppInfo,
  Appointment,
  AppointmentHistory,
  AppointmentInput,
  AppointmentStatusInput,
  AppointmentWhatsappInput,
  AuditList,
  BackupInfo,
  BackupList,
  BootstrapStatus,
  Budget,
  BudgetApproveInput,
  BudgetFilter,
  BudgetInput,
  BudgetItemExecutionInput,
  BudgetItemInput,
  BudgetPlanInput,
  BudgetStatusInput,
  BudgetSummary,
  Chair,
  ChairInput,
  ChangePasswordInput,
  ClinicSettings,
  CreateUserInput,
  DashboardSummary,
  Dentist,
  DentistInput,
  DocumentFilter,
  DocumentIssueInput,
  DocumentPreview,
  DocumentPreviewInput,
  DocumentTemplate,
  DocumentTemplateInput,
  Evolution,
  EvolutionAddendumInput,
  EvolutionInput,
  EvolutionUpdateInput,
  IssuedDocument,
  IssuedDocumentPdf,
  IssuedDocumentSummary,
  LocalSettings,
  LoginInput,
  Odontogram,
  OdontogramApplyInput,
  OdontogramInput,
  Patient,
  PatientAlert,
  PatientAlertInput,
  PatientFilter,
  PatientInput,
  PatientList,
  PatientWhatsappInput,
  PatientWhatsappResult,
  PriceTable,
  PriceTableDetail,
  PriceTableInput,
  PriceTableItem,
  PriceTableItemInput,
  Procedure,
  ProcedureInput,
  RecoverAccessInput,
  RecoverAccessResult,
  RestoreReport,
  SafeRemovalReport,
  SaveAppointmentResult,
  SavedDocument,
  ScheduleBlock,
  ScheduleBlockInput,
  Session,
  SystemDiagnostics,
  SetupInput,
  SetupResult,
  UpdateLocalSettingsInput,
  UpdateUserInput,
  WhatsappLink,
  WhatsappRender,
  WhatsappRenderInput,
  WhatsappTemplate,
  WhatsappTemplateInput,
  BudgetReceivablesInput,
  CashMovementInput,
  CashSession,
  Medication,
  MedicationFilter,
  MedicationInput,
  CashSessionCloseInput,
  CashSessionOpenInput,
  CashSessionSummary,
  CommissionFilter,
  CommissionPayout,
  CommissionPayoutInput,
  CommissionStatementInput,
  CommissionSummary,
  DashboardFinancePoint,
  DentistCommission,
  Expense,
  ExpenseCancelInput,
  ExpenseFilter,
  ExpenseInput,
  ExpensePayInput,
  InventoryFilter,
  InventoryItem,
  InventoryItemInput,
  InventoryMovement,
  InventoryMovementInput,
  Payment,
  PaymentFilter,
  PaymentInput,
  PaymentMethod,
  PaymentRefundInput,
  PdfArtifact,
  PdfArtifactSaveInput,
  Receivable,
  ReceivableCancelInput,
  ReceivableFilter,
  ReceivableInput,
  AnamnesisCfoInput,
  CfoAnnex,
  CfoAnnexInput,
  CfoAnnexIssueInput,
  CfoAnnexRevokeInput,
  CfoAnnexTemplate,
  ClinicCfo,
  ClinicalDiagnosis,
  ClinicalDiagnosisInput,
  OdontogramAddendumInput,
  OdontogramBudgetInput,
  OdontogramDescriptiveInput,
  OdontogramFreezeInput,
  OdontogramLayerInput,
  OdontogramPdfInput,
  PatientAccess,
  PatientCfoExtra,
  PatientRecordExport,
  PatientRecordExportInput,
  PatientRetention,
  PhysicalExam,
  PhysicalExamInput,
  ArtDocType,
  ArtPreset,
  ArtTheme,
  BrandingAsset,
  BrandingLogoUploadInput,
  DocumentArtExport,
  DocumentArtImportInput,
  DocumentArtOverrideInput,
  DocumentArtSaveInput,
  DocumentArtState,
  DocumentArtTestPdfInput,
} from "./types";

/** Erro estruturado devolvido pelo backend Rust. */
export class IpcError extends Error {
  readonly code: string;
  readonly details?: string;

  constructor(code: string, message: string, details?: string) {
    super(message);
    this.name = "IpcError";
    this.code = code;
    this.details = details;
  }
}

function toIpcError(raw: unknown): IpcError {
  if (raw && typeof raw === "object") {
    const obj = raw as Record<string, unknown>;
    if (typeof obj.code === "string" && typeof obj.message === "string") {
      return new IpcError(obj.code, obj.message, typeof obj.details === "string" ? obj.details : undefined);
    }
  }
  if (typeof raw === "string") {
    return new IpcError("INTERNAL", raw);
  }
  return new IpcError("INTERNAL", "Ocorreu um erro inesperado. Tente novamente.");
}

// Indícios de mensagem já textual em PT-BR (evita trocar mensagens de negócio do backend).
const PT_MESSAGE_HINT = /[áàâãéêíóôõúç]|\b(não|erro|falha|inválid|permiss|arquivo|banco|senha|sess|conex|clínica|paciente)/i;

/** Converte qualquer falha em mensagem amigável em PT-BR para o usuário. */
export function errorMessage(err: unknown): string {
  const fallback = "Não foi possível concluir a operação. Tente novamente.";
  if (err instanceof IpcError) {
    // Erros de negócio do backend (código específico) já vêm em PT-BR.
    if (err.code !== "INTERNAL") return err.message;
    // INTERNAL pode vir do Tauri/JS em inglês; só exibe se parecer mensagem PT-BR.
    return PT_MESSAGE_HINT.test(err.message) ? err.message : fallback;
  }
  if (err instanceof Error) {
    const msg = err.message.trim();
    // Erros nativos/JS/Tauri costumam vir em inglês; não expor texto técnico ao usuário.
    if (msg && PT_MESSAGE_HINT.test(msg)) return msg;
    return fallback;
  }
  return "Ocorreu um erro inesperado. Tente novamente.";
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (raw) {
    throw toIpcError(raw);
  }
}

export const api = {
  bootstrap: () => call<BootstrapStatus>("app_bootstrap"),
  appInfo: () => call<AppInfo>("app_info"),
  systemDiagnostics: () => call<SystemDiagnostics>("system_diagnostics"),

  setup: (input: SetupInput) => call<SetupResult>("auth_setup", { input }),
  login: (input: LoginInput) => call<Session>("auth_login", { input }),
  lock: () => call<Session>("auth_lock"),
  heartbeat: () => call<Session>("auth_heartbeat"),
  touch: () => call<Session>("auth_touch"),
  currentSession: () => call<Session>("session_current"),
  recoverAccess: (input: RecoverAccessInput) => call<RecoverAccessResult>("auth_recover", { input }),
  changePassword: (input: ChangePasswordInput) => call<null>("auth_change_password", { input }),

  updateLocalSettings: (input: UpdateLocalSettingsInput) =>
    call<LocalSettings>("settings_update_local", { input }),

  auditList: (limit: number) => call<AuditList>("audit_list", { limit }),
  backupCreate: () => call<BackupInfo>("backup_create"),
  backupList: () => call<BackupList>("backup_list"),
  backupRestore: (fileName: string) => call<RestoreReport>("backup_restore", { input: { file_name: fileName } }),
  safeRemovalPrepare: (runBackup: boolean) =>
    call<SafeRemovalReport>("safe_removal_prepare", { input: { run_backup: runBackup } }),

  // ---- Fase 2 ----
  appearanceUpdate: (input: AppearanceSettings) => call<LocalSettings>("appearance_update", { input }),

  clinicGet: () => call<ClinicSettings>("clinic_get"),
  clinicUpdate: (input: ClinicSettings) => call<ClinicSettings>("clinic_update", { input }),

  dentistsList: () => call<Dentist[]>("dentists_list"),
  dentistSave: (input: DentistInput) => call<Dentist>("dentist_save", { input }),

  chairsList: () => call<Chair[]>("chairs_list"),
  chairSave: (input: ChairInput) => call<Chair>("chair_save", { input }),

  usersList: () => call<AdminUser[]>("users_list"),
  userCreate: (input: CreateUserInput) => call<AdminUser>("user_create", { input }),
  userUpdate: (input: UpdateUserInput) => call<AdminUser>("user_update", { input }),

  patientsList: (filter: PatientFilter) => call<PatientList>("patients_list", { filter }),
  patientGet: (id: string) => call<Patient>("patient_get", { id }),
  patientWhatsappContact: (input: PatientWhatsappInput) =>
    call<PatientWhatsappResult>("patient_whatsapp_contact", { input }),
  patientSave: (input: PatientInput) => call<Patient>("patient_save", { input }),
  patientSetArchived: (id: string, archived: boolean) =>
    call<Patient>("patient_set_archived", { id, archived }),
  patientAlertSave: (input: PatientAlertInput) => call<PatientAlert>("patient_alert_save", { input }),
  patientAlertSetActive: (alertId: string, active: boolean) =>
    call<PatientAlert>("patient_alert_set_active", { alertId, active }),

  priceTablesList: () => call<PriceTable[]>("price_tables_list"),
  priceTableGet: (id: string) => call<PriceTableDetail>("price_table_get", { id }),
  priceTableSave: (input: PriceTableInput) => call<PriceTable>("price_table_save", { input }),
  priceTableSetDefault: (id: string) => call<PriceTable[]>("price_table_set_default", { id }),
  priceTableItemUpsert: (input: PriceTableItemInput) =>
    call<PriceTableItem>("price_table_item_upsert", { input }),
  priceTableItemRemove: (itemId: string) => call<null>("price_table_item_remove", { itemId }),

  proceduresList: (includeInactive: boolean) => call<Procedure[]>("procedures_list", { includeInactive }),
  procedureSave: (input: ProcedureInput) => call<Procedure>("procedure_save", { input }),

  dashboardSummary: () => call<DashboardSummary>("dashboard_summary"),

  // ---- Fase 3: agenda ----
  agendaList: (filter: AgendaFilter) => call<AgendaList>("agenda_list", { filter }),
  appointmentSave: (input: AppointmentInput) => call<SaveAppointmentResult>("appointment_save", { input }),
  appointmentSetStatus: (input: AppointmentStatusInput) => call<Appointment>("appointment_set_status", { input }),
  appointmentWhatsappContact: (input: AppointmentWhatsappInput) =>
    call<Appointment>("appointment_whatsapp_contact", { input }),
  appointmentHistoryList: (appointmentId: string) =>
    call<AppointmentHistory[]>("appointment_history_list", { appointmentId }),
  scheduleBlockSave: (input: ScheduleBlockInput) => call<ScheduleBlock>("schedule_block_save", { input }),
  scheduleBlockDelete: (id: string) => call<null>("schedule_block_delete", { id }),
  whatsappLink: (phone: string, message: string) => call<WhatsappLink>("whatsapp_link", { phone, message }),
  whatsappOpen: (phone: string, message: string) => call<WhatsappLink>("whatsapp_open", { phone, message }),

  // ---- Fase 4: prontuário ----
  anamnesisList: (patientId: string) => call<Anamnesis[]>("anamnesis_list", { patientId }),
  anamnesisSave: (input: AnamnesisInput) => call<Anamnesis>("anamnesis_save", { input }),

  odontogramGet: (patientId: string) => call<Odontogram>("odontogram_get", { patientId }),
  odontogramAdd: (input: OdontogramInput) => call<Odontogram>("odontogram_add", { input }),
  odontogramApplyBudgetItem: (input: OdontogramApplyInput) =>
    call<Odontogram>("odontogram_apply_budget_item", { input }),
  odontogramAddToBudget: (input: OdontogramBudgetInput) => call<Budget>("odontogram_add_to_budget", { input }),

  budgetsList: (filter: BudgetFilter) => call<BudgetSummary[]>("budgets_list", { filter }),
  budgetGet: (id: string) => call<Budget>("budget_get", { id }),
  budgetSave: (input: BudgetInput) => call<Budget>("budget_save", { input }),
  budgetPlanSave: (input: BudgetPlanInput) => call<Budget>("budget_plan_save", { input }),
  budgetPlanRemove: (budgetId: string, planId: string) => call<Budget>("budget_plan_remove", { budgetId, planId }),
  budgetPlanSelect: (budgetId: string, planId: string) => call<Budget>("budget_plan_select", { budgetId, planId }),
  budgetItemSave: (input: BudgetItemInput) => call<Budget>("budget_item_save", { input }),
  budgetItemRemove: (budgetId: string, itemId: string) => call<Budget>("budget_item_remove", { budgetId, itemId }),
  budgetItemSetExecution: (input: BudgetItemExecutionInput) => call<Budget>("budget_item_set_execution", { input }),
  budgetStatusSet: (input: BudgetStatusInput) => call<Budget>("budget_status_set", { input }),
  budgetApprove: (input: BudgetApproveInput) => call<Budget>("budget_approve", { input }),

  evolutionsList: (patientId: string) => call<Evolution[]>("evolutions_list", { patientId }),
  evolutionSave: (input: EvolutionInput) => call<Evolution>("evolution_save", { input }),
  evolutionUpdate: (input: EvolutionUpdateInput) => call<Evolution>("evolution_update", { input }),
  evolutionAddendumAdd: (input: EvolutionAddendumInput) => call<Evolution>("evolution_addendum_add", { input }),

  // ---- Fase 5: motor PDF, documentos, assinaturas e WhatsApp ----
  documentTemplatesList: (category: string | null, includeInactive: boolean) =>
    call<DocumentTemplate[]>("document_templates_list", { category, includeInactive }),
  documentTemplateSave: (input: DocumentTemplateInput) =>
    call<DocumentTemplate>("document_template_save", { input }),
  medicationsList: (filter: MedicationFilter) => call<Medication[]>("medications_list", { filter }),
  medicationSave: (input: MedicationInput) => call<Medication>("medication_save", { input }),
  documentPreview: (input: DocumentPreviewInput) => call<DocumentPreview>("document_preview", { input }),
  documentPreviewPdf: (input: DocumentPreviewInput) => call<PdfArtifact>("document_preview_pdf", { input }),
  documentIssue: (input: DocumentIssueInput) => call<IssuedDocument>("document_issue", { input }),
  documentIssueAnamnesis: (input: AnamnesisPdfInput) =>
    call<IssuedDocument>("document_issue_anamnesis", { input }),
  documentsList: (filter: DocumentFilter) => call<IssuedDocumentSummary[]>("documents_list", { filter }),
  documentGet: (id: string) => call<IssuedDocument>("document_get", { id }),
  documentPdf: (id: string) => call<IssuedDocumentPdf>("document_pdf", { id }),
  documentSaveCopy: (id: string, reason: string) => call<SavedDocument>("document_save_copy", { id, reason }),
  documentPrint: (id: string) => call<SavedDocument>("document_print", { id }),
  whatsappTemplatesList: (includeInactive: boolean) =>
    call<WhatsappTemplate[]>("whatsapp_templates_list", { includeInactive }),
  whatsappTemplateSave: (input: WhatsappTemplateInput) =>
    call<WhatsappTemplate>("whatsapp_template_save", { input }),
  whatsappTemplateRender: (input: WhatsappRenderInput) =>
    call<WhatsappRender>("whatsapp_template_render", { input }),

  // ---- Fase 6: financeiro, caixa, comissões e estoque ----
  paymentMethodsList: () => call<PaymentMethod[]>("payment_methods_list"),
  receivablesList: (filter: ReceivableFilter) => call<Receivable[]>("receivables_list", { filter }),
  receivableSave: (input: ReceivableInput) => call<Receivable[]>("receivable_save", { input }),
  receivableCancel: (input: ReceivableCancelInput) => call<Receivable>("receivable_cancel", { input }),
  receivablesGenerateFromBudget: (input: BudgetReceivablesInput) =>
    call<Receivable[]>("receivables_generate_from_budget", { input }),
  paymentsList: (filter: PaymentFilter) => call<Payment[]>("payments_list", { filter }),
  paymentCreate: (input: PaymentInput) => call<Payment>("payment_create", { input }),
  paymentReverse: (input: PaymentRefundInput) => call<Payment>("payment_reverse", { input }),
  paymentReceiptPdf: (id: string) => call<PdfArtifact>("payment_receipt_pdf", { id }),
  expensesList: (filter: ExpenseFilter) => call<Expense[]>("expenses_list", { filter }),
  expenseSave: (input: ExpenseInput) => call<Expense>("expense_save", { input }),
  expensePay: (input: ExpensePayInput) => call<Expense>("expense_pay", { input }),
  expenseCancel: (input: ExpenseCancelInput) => call<Expense>("expense_cancel", { input }),
  cashCurrent: () => call<CashSession | null>("cash_current"),
  cashOpen: (input: CashSessionOpenInput) => call<CashSession>("cash_open", { input }),
  cashClose: (input: CashSessionCloseInput) => call<CashSession>("cash_close", { input }),
  cashMovementCreate: (input: CashMovementInput) => call<CashSession>("cash_movement_create", { input }),
  cashSessionsList: (limit?: number | null) => call<CashSessionSummary[]>("cash_sessions_list", { limit: limit ?? null }),
  cashSessionGet: (id: string) => call<CashSession>("cash_session_get", { id }),
  cashSessionPdf: (id: string) => call<PdfArtifact>("cash_session_pdf", { id }),
  commissionsList: (filter: CommissionFilter) => call<DentistCommission[]>("commissions_list", { filter }),
  commissionSummary: (dentistId?: string | null) =>
    call<CommissionSummary>("commission_summary", { dentistId: dentistId ?? null }),
  commissionPayoutCreate: (input: CommissionPayoutInput) =>
    call<CommissionPayout>("commission_payout_create", { input }),
  commissionPayoutsList: (dentistId?: string | null) =>
    call<CommissionPayout[]>("commission_payouts_list", { dentistId: dentistId ?? null }),
  commissionStatementPdf: (input: CommissionStatementInput) =>
    call<PdfArtifact>("commission_statement_pdf", { input }),
  inventoryItemsList: (filter: InventoryFilter) => call<InventoryItem[]>("inventory_items_list", { filter }),
  inventoryItemSave: (input: InventoryItemInput) => call<InventoryItem>("inventory_item_save", { input }),
  inventoryMovementsList: (itemId: string) => call<InventoryMovement[]>("inventory_movements_list", { itemId }),
  inventoryMovementCreate: (input: InventoryMovementInput) =>
    call<InventoryMovement>("inventory_movement_create", { input }),
  pdfArtifactSave: (input: PdfArtifactSaveInput) => call<SavedDocument>("pdf_artifact_save", { input }),
  pdfArtifactPrint: (input: PdfArtifactSaveInput) => call<SavedDocument>("pdf_artifact_print", { input }),
  dashboardFinanceSeries: () => call<DashboardFinancePoint[]>("dashboard_finance_series"),

  // ---- Fase 8: prontuario CFO, odontograma em camadas, anexos e LGPD ----
  clinicCfoGet: () => call<ClinicCfo>("clinic_cfo_get"),
  clinicCfoSave: (input: ClinicCfo) => call<ClinicCfo>("clinic_cfo_save", { input }),
  patientCfoGet: (patientId: string) => call<PatientCfoExtra>("patient_cfo_get", { patientId }),
  patientCfoSave: (patientId: string, input: PatientCfoExtra) =>
    call<PatientCfoExtra>("patient_cfo_save", { patientId, input }),
  patientRetention: (patientId: string) => call<PatientRetention>("patient_retention", { patientId }),
  odontogramAddLayered: (input: OdontogramLayerInput) =>
    call<Odontogram>("odontogram_add_layered", { input }),
  odontogramAddAddendum: (input: OdontogramAddendumInput) =>
    call<Odontogram>("odontogram_add_addendum", { input }),
  odontogramFreeze: (input: OdontogramFreezeInput) => call<Odontogram>("odontogram_freeze", { input }),
  odontogramSaveDescriptive: (input: OdontogramDescriptiveInput) =>
    call<Odontogram>("odontogram_save_descriptive", { input }),
  odontogramPdf: (input: OdontogramPdfInput) => call<IssuedDocument>("odontogram_pdf", { input }),
  anamnesisSaveCfo: (input: AnamnesisCfoInput) => call<Anamnesis>("anamnesis_save_cfo", { input }),
  evolutionRetify: (input: EvolutionAddendumInput) => call<Evolution>("evolution_retify", { input }),
  physicalExamList: (patientId: string) => call<PhysicalExam[]>("physical_exam_list", { patientId }),
  physicalExamSave: (input: PhysicalExamInput) => call<PhysicalExam>("physical_exam_save", { input }),
  clinicalDiagnosisList: (patientId: string) =>
    call<ClinicalDiagnosis[]>("clinical_diagnosis_list", { patientId }),
  clinicalDiagnosisAdd: (input: ClinicalDiagnosisInput) =>
    call<ClinicalDiagnosis>("clinical_diagnosis_add", { input }),
  cfoAnnexTemplates: () => call<CfoAnnexTemplate[]>("cfo_annex_templates"),
  cfoAnnexList: (patientId: string) => call<CfoAnnex[]>("cfo_annex_list", { patientId }),
  cfoAnnexGet: (id: string) => call<CfoAnnex>("cfo_annex_get", { id }),
  cfoAnnexSave: (input: CfoAnnexInput) => call<CfoAnnex>("cfo_annex_save", { input }),
  cfoAnnexIssue: (input: CfoAnnexIssueInput) => call<CfoAnnex>("cfo_annex_issue", { input }),
  cfoAnnexRevoke: (input: CfoAnnexRevokeInput) => call<CfoAnnex>("cfo_annex_revoke", { input }),
  patientAccessList: (patientId: string, limit?: number | null) =>
    call<PatientAccess[]>("patient_access_list", { patientId, limit: limit ?? null }),
  patientRecordExport: (input: PatientRecordExportInput) =>
    call<PatientRecordExport>("patient_record_export", { input }),

  // ---- Lote 9: artes/papelarias de PDF e branding ----
  documentArtState: () => call<DocumentArtState>("document_art_state"),
  documentArtSave: (input: DocumentArtSaveInput) =>
    call<DocumentArtState>("document_art_save", { input }),
  documentArtOverrideSave: (input: DocumentArtOverrideInput) =>
    call<DocumentArtState>("document_art_override_save", { input }),
  documentArtOverrideReset: (docType: string) =>
    call<DocumentArtState>("document_art_override_reset", { docType }),
  brandingLogoUpload: (input: BrandingLogoUploadInput) =>
    call<BrandingAsset>("branding_logo_upload", { input }),
  brandingAssetDataUrl: (assetId: string) => call<string>("branding_asset_data_url", { assetId }),
  documentArtExport: () => call<DocumentArtExport>("document_art_export"),
  documentArtImport: (input: DocumentArtImportInput) =>
    call<DocumentArtState>("document_art_import", { input }),
  documentArtTestPdf: (input: DocumentArtTestPdfInput) =>
    call<PdfArtifact>("document_art_test_pdf", { input }),
  budgetPdf: (budgetId: string) => call<PdfArtifact>("budget_pdf", { budgetId }),
};

// Referências de tipo reexportadas para uso no estúdio de artes.
export type {
  ArtDocType,
  ArtPreset,
  ArtTheme,
  BrandingAsset,
  DocumentArtExport,
};
