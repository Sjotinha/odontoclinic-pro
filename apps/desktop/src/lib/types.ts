// Tipos espelhando os DTOs Rust (crates/shared/src/dto.rs). Valores monetários em centavos.

export type Role = "ADMINISTRADOR" | "DENTISTA" | "RECEPCAO";

export interface VaultUser {
  user_id: string;
  username: string;
  display_name: string;
  role: string;
}

export type AppearanceTheme = "light" | "dark" | "system";
export type AppearancePalette =
  | "azul-clinico"
  | "verde-saude"
  | "roxo-bemestar"
  | "coral-odonto"
  | "grafite"
  | "areia"
  | "personalizada";
export type AppearanceFont = "inter" | "plus-jakarta" | "dm-sans";
export type AppearanceDensity = "comfortable" | "compact";
export type AppearanceRadius = "sm" | "md" | "lg";
export type AppearanceMotion = "full" | "subtle" | "off";

export type DashboardWidgetId =
  | "welcome"
  | "indicators"
  | "finance_overview"
  | "quick_actions"
  | "recent_activity"
  | "patients_overview"
  | "device_data";

export interface DashboardWidgetPref {
  id: DashboardWidgetId;
  visible: boolean;
}

export interface AppearanceSettings {
  theme: AppearanceTheme;
  palette: AppearancePalette;
  custom_primary: string;
  custom_accent: string;
  font: AppearanceFont;
  density: AppearanceDensity;
  radius: AppearanceRadius;
  motion: AppearanceMotion;
  sidebar_collapsed: boolean;
  dashboard_widgets: DashboardWidgetPref[];
}

export interface LocalSettings {
  auto_lock_minutes: number;
  backup_on_exit: boolean;
  backup_rotation: number;
  last_backup_at: string | null;
  appearance: AppearanceSettings;
}

export interface BootstrapStatus {
  initialized: boolean;
  db_exists: boolean;
  vault_exists: boolean;
  users: VaultUser[];
  clinic_name: string | null;
  settings: LocalSettings;
  app_version: string;
  portable_root: string;
}

export interface SetupInput {
  clinic_name: string;
  admin_name: string;
  username: string;
  password: string;
  load_demo_data: boolean;
}

export interface SetupResult {
  recovery_code: string;
  clinic_name: string;
  username: string;
  demo_seed_enabled: boolean;
}

export interface LoginInput {
  username: string;
  password: string;
}

export interface SessionUser {
  user_id: string;
  username: string;
  display_name: string;
  role: Role;
  dentist_id: string | null;
  permissions: string[];
}

export interface Session {
  authenticated: boolean;
  user: SessionUser | null;
  timeout_minutes: number;
  idle_seconds: number;
  clinic_name: string | null;
  auto_lock_minutes_allowed: number[];
}

export interface RecoverAccessInput {
  recovery_code: string;
  new_password: string;
}

export interface RecoverAccessResult {
  new_recovery_code: string;
  username: string;
}

export interface ChangePasswordInput {
  current_password: string;
  new_password: string;
}

export interface UpdateLocalSettingsInput {
  auto_lock_minutes?: number | null;
  backup_on_exit?: boolean | null;
  backup_rotation?: number | null;
}

export interface BackupInfo {
  file_name: string;
  created_at: string;
  size_bytes: number;
  reason: string;
  clinic_name: string | null;
  db_sha256: string;
}

export interface BackupList {
  backups: BackupInfo[];
  backup_dir: string;
}

export interface RestoreReport {
  restored_from: string;
  pre_restore_backup: string | null;
  integrity_ok: boolean;
  message: string;
}

export interface SafeRemovalReport {
  backup_created: string | null;
  integrity_ok: boolean;
  db_closed: boolean;
  instance_lock_released: boolean;
  volume_ejected: boolean;
  message: string;
}

export interface AuditLog {
  id: string;
  timestamp_utc: string;
  timestamp_br: string;
  user_id: string | null;
  user_role: string | null;
  action: string;
  entity: string;
  entity_id: string | null;
  summary: string;
  before_json: string | null;
  after_json: string | null;
}

export interface AuditList {
  events: AuditLog[];
  limit: number;
}

export interface AppInfo {
  app_version: string;
  portable_root: string;
  data_dir: string;
  logs_dir: string;
  backup_dir: string;
  db_path: string;
  cipher_version: string | null;
  instance_lock_path: string;
  webview2_fixed_runtime: boolean;
}

// ---------------------------------------------------------------------------
// Fase 2 — Clínica, dentistas, cadeiras, usuários, pacientes, preços e painel
// ---------------------------------------------------------------------------

export interface ClinicAddress {
  cep: string;
  logradouro: string;
  numero: string;
  complemento: string;
  bairro: string;
  cidade: string;
  uf: string;
}

export interface ClinicAgenda {
  day_start: string;
  day_end: string;
  slot_minutes: number;
  work_days: number[];
  /** Início/fim do intervalo de pausa (HH:MM). Ambos vazios = sem intervalo. */
  break_start: string;
  break_end: string;
}

export interface ClinicSettings {
  razao_social: string;
  nome_fantasia: string;
  cnpj_cpf: string;
  cro_cl: string;
  telefone: string;
  whatsapp: string;
  email: string;
  site: string;
  instagram: string;
  rodape_pdf: string;
  cor_pdf_hex: string;
  endereco: ClinicAddress;
  agenda: ClinicAgenda;
}

export interface Dentist {
  id: string;
  nome: string;
  cro_numero: string;
  cro_uf: string;
  especialidade: string;
  telefone: string;
  email: string;
  agenda_color: string;
  default_commission_bps: number;
  commission_basis: "CASH" | "COMPETENCE" | string;
  deduct_lab_fee: boolean;
  deduct_card_fee: boolean;
  active: boolean;
  created_at: string;
  updated_at: string;
}

export interface DentistInput {
  id?: string | null;
  nome: string;
  cro_numero: string;
  cro_uf: string;
  especialidade: string;
  telefone: string;
  email: string;
  agenda_color: string;
  default_commission_bps: number;
  commission_basis: string;
  deduct_lab_fee: boolean;
  deduct_card_fee: boolean;
  active: boolean;
}

export interface Chair {
  id: string;
  name: string;
  color: string;
  sort_order: number;
  active: boolean;
  created_at: string;
  updated_at: string;
}

export interface ChairInput {
  id?: string | null;
  name: string;
  color: string;
  sort_order: number;
  active: boolean;
}

export interface AdminUser {
  id: string;
  username: string;
  display_name: string;
  role: Role | string;
  dentist_id: string | null;
  dentist_name: string | null;
  active: boolean;
  is_self: boolean;
  created_at: string;
  updated_at: string;
}

export interface CreateUserInput {
  display_name: string;
  username: string;
  role: string;
  dentist_id?: string | null;
  password: string;
}

export interface UpdateUserInput {
  id: string;
  display_name: string;
  role: string;
  dentist_id?: string | null;
  active: boolean;
  new_password?: string | null;
}

export type AlertType = "ALERGIA" | "CONDICAO" | "MEDICAMENTO" | "OUTRO";
export type AlertSeverity = "CRITICO" | "ATENCAO" | "INFO";

export interface PatientAlert {
  id: string;
  patient_id: string;
  tipo: AlertType | string;
  descricao: string;
  severidade: AlertSeverity | string;
  ativo: boolean;
  source: string;
  created_at: string;
  updated_at: string;
}

export interface PatientInput {
  id?: string | null;
  nome_completo: string;
  nome_social?: string;
  cpf: string;
  rg: string;
  data_nascimento: string;
  sexo: string;
  estado_civil: string;
  profissao: string;
  telefone: string;
  whatsapp: string;
  email: string;
  cep: string;
  logradouro: string;
  numero: string;
  complemento: string;
  bairro: string;
  cidade: string;
  uf: string;
  responsavel_nome: string;
  responsavel_cpf: string;
  responsavel_telefone: string;
  price_table_id: string | null;
  origem: string;
  notas_administrativas: string;
}

export interface SystemDiagnostics {
  app_version: string;
  checked_at: string;
  portable_root: string;
  data_dir: string;
  logs_dir: string;
  backup_dir: string;
  db_path: string;
  cipher_version: string | null;
  db_open: boolean;
  db_size_bytes: number;
  integrity_ok: boolean;
  integrity_message: string;
  backups_count: number;
  last_backup_at: string | null;
  last_backup_file: string | null;
  webview2_fixed_runtime: boolean;
}

export interface Patient {
  id: string;
  nome_completo: string;
  nome_social: string | null;
  cpf: string | null;
  rg: string | null;
  data_nascimento: string | null;
  sexo: string | null;
  estado_civil: string | null;
  profissao: string | null;
  telefone: string | null;
  whatsapp: string | null;
  email: string | null;
  cep: string | null;
  logradouro: string | null;
  numero: string | null;
  complemento: string | null;
  bairro: string | null;
  cidade: string | null;
  uf: string | null;
  responsavel_nome: string | null;
  responsavel_cpf: string | null;
  responsavel_telefone: string | null;
  price_table_id: string | null;
  price_table_name: string | null;
  origem: string | null;
  notas_administrativas: string | null;
  active: boolean;
  archived_at: string | null;
  created_at: string;
  updated_at: string;
  alerts: PatientAlert[];
}

export interface PatientSummary {
  id: string;
  nome_completo: string;
  nome_social: string | null;
  cpf: string | null;
  data_nascimento: string | null;
  telefone: string | null;
  whatsapp: string | null;
  email: string | null;
  price_table_id: string | null;
  price_table_name: string | null;
  active: boolean;
  archived_at: string | null;
  created_at: string;
  alert_count: number;
  critical_alert_count: number;
}

export interface PatientList {
  items: PatientSummary[];
  total: number;
  active_total: number;
  archived_total: number;
}

export interface PatientFilter {
  query: string;
  status: string;
}

export interface PatientAlertInput {
  id?: string | null;
  patient_id: string;
  tipo: string;
  descricao: string;
  severidade: string;
  ativo: boolean;
}

export interface PriceTable {
  id: string;
  name: string;
  type: "PARTICULAR" | "CONVENIO" | string;
  active: boolean;
  is_default: boolean;
  item_count: number;
  created_at: string;
  updated_at: string;
}

export interface PriceTableInput {
  id?: string | null;
  name: string;
  type: string;
  active: boolean;
}

export interface PriceTableItem {
  id: string;
  price_table_id: string;
  procedure_id: string;
  procedure_name: string;
  procedure_category: string;
  procedure_code: string | null;
  default_duration_min: number;
  price_cents: number;
  lab_cost_cents: number | null;
  commission_override_bps: number | null;
  active: boolean;
  updated_at: string;
}

export interface PriceTableDetail {
  table: PriceTable;
  items: PriceTableItem[];
}

export interface PriceTableItemInput {
  table_id: string;
  procedure_id: string;
  price_cents: number;
  lab_cost_cents?: number | null;
  commission_override_bps?: number | null;
  active: boolean;
}

export interface Procedure {
  id: string;
  category: string;
  code: string | null;
  name: string;
  description: string | null;
  default_duration_min: number;
  active: boolean;
  created_at: string;
  updated_at: string;
}

export interface ProcedureInput {
  id?: string | null;
  category: string;
  code: string;
  name: string;
  description: string;
  default_duration_min: number;
  active: boolean;
}

export interface DashboardSummary {
  patients_active: number;
  patients_archived: number;
  dentists_active: number;
  users_active: number;
  chairs_active: number;
  procedures_active: number;
  price_tables_active: number;
  appointments_today: number;
  alerts_critical: number;
  // Fase 6: indicadores financeiros e de estoque
  receivables_open_count: number;
  receivables_open_cents: number;
  receivables_overdue_count: number;
  receivables_overdue_cents: number;
  received_today_cents: number;
  expenses_pending_count: number;
  expenses_pending_cents: number;
  cash_open: boolean;
  commissions_ready_cents: number;
  inventory_low_count: number;
  inventory_expired_count: number;
  inventory_value_cents: number;
}

/** Intenção de navegação vinda da paleta de comandos / ações rápidas (ex.: abrir "novo paciente"). */
export interface PageIntent {
  action: string;
  nonce: number;
}

// ---------------------------------------------------------------------------
// Fase 3 — Agenda interativa
// ---------------------------------------------------------------------------

export type AppointmentStatus =
  | "AGENDADO"
  | "CONFIRMADO"
  | "AGUARDANDO"
  | "EM_ATENDIMENTO"
  | "CONCLUIDO"
  | "FALTOU"
  | "CANCELADO";

export const APPOINTMENT_STATUSES: AppointmentStatus[] = [
  "AGENDADO",
  "CONFIRMADO",
  "AGUARDANDO",
  "EM_ATENDIMENTO",
  "CONCLUIDO",
  "FALTOU",
  "CANCELADO",
];

export interface AgendaFilter {
  /** Data inicial AAAA-MM-DD em America/Sao_Paulo. */
  from_date: string;
  /** Data final inclusiva AAAA-MM-DD em America/Sao_Paulo. */
  to_date: string;
  dentist_id?: string | null;
  chair_id?: string | null;
}

export interface AgendaProcedure {
  id: string;
  category: string;
  code: string | null;
  name: string;
  default_duration_min: number;
}

export interface AgendaMeta {
  clinic_agenda: ClinicAgenda;
  today: string;
  now_utc: string;
  server_time: string;
  dentists: Dentist[];
  chairs: Chair[];
  procedures: AgendaProcedure[];
  can_manage: boolean;
}

export interface Appointment {
  id: string;
  patient_id: string;
  patient_name: string;
  patient_whatsapp: string | null;
  patient_phone: string | null;
  patient_alert_count: number;
  patient_critical_alerts: number;
  dentist_id: string;
  dentist_name: string;
  dentist_color: string;
  chair_id: string | null;
  chair_name: string | null;
  chair_color: string | null;
  procedure_id: string | null;
  procedure_label: string | null;
  start_at: string;
  end_at: string;
  duration_min: number;
  status: AppointmentStatus | string;
  fit_in: boolean;
  notes: string | null;
  cancel_reason: string | null;
  has_conflict: boolean;
  /** Faltas consecutivas do paciente antes desta consulta (0 = nenhuma recente). */
  missed_streak?: number;
  created_at: string;
  updated_at: string;
}

export interface AppointmentInput {
  id?: string | null;
  patient_id: string;
  dentist_id: string;
  chair_id?: string | null;
  procedure_id?: string | null;
  procedure_label: string;
  date: string;
  start_time: string;
  duration_min: number;
  status?: string;
  fit_in?: boolean;
  notes: string;
}

export interface AppointmentConflict {
  /** `PATIENT`, `DENTIST`, `CHAIR` ou `OUTSIDE_HOURS`. */
  kind: string;
  id: string;
  label: string;
  start_time: string;
  end_time: string;
}

export interface SaveAppointmentResult {
  appointment: Appointment;
  conflicts: AppointmentConflict[];
}

export interface AppointmentStatusInput {
  id: string;
  status: AppointmentStatus | string;
  reason: string;
}

export interface AppointmentWhatsappInput {
  appointment_id: string;
  template_id: string | null;
  kind: "CONFIRMACAO" | "LEMBRETE" | "REAGENDAMENTO";
  channel: "OPEN" | "COPY" | "LINK";
  mark_confirmed: boolean;
}

export interface PatientWhatsappInput {
  patient_id: string;
  channel: "OPEN" | "COPY" | "LINK";
}

export interface PatientWhatsappResult {
  patient_id: string;
  patient_name: string;
  phone: string;
  message: string;
  url: string;
}

export interface AppointmentHistory {
  id: string;
  appointment_id: string;
  action: string;
  from_status: string | null;
  to_status: string | null;
  summary: string;
  changed_by_name: string | null;
  created_at: string;
}

export interface ScheduleBlock {
  id: string;
  dentist_id: string | null;
  dentist_name: string | null;
  chair_id: string | null;
  chair_name: string | null;
  title: string;
  start_at: string;
  end_at: string;
  start_date: string;
  start_time: string;
  end_date: string;
  end_time: string;
  recurrence: string;
  notes: string | null;
  created_at: string;
  updated_at: string;
}

export interface ScheduleBlockInput {
  id?: string | null;
  dentist_id?: string | null;
  chair_id?: string | null;
  title: string;
  start_date: string;
  start_time: string;
  end_date: string;
  end_time: string;
  notes: string;
  recurrence: string;
}

export interface AgendaList {
  appointments: Appointment[];
  blocks: ScheduleBlock[];
  meta: AgendaMeta;
}

export interface WhatsappLink {
  url: string;
  phone: string;
}

// ---------------------------------------------------------------------------
// Fase 4 — Prontuário: anamnese, odontograma, orçamentos e evolução clínica
// ---------------------------------------------------------------------------

export type AnamnesisSignedMode = "NONE" | "PAPER" | "SCREEN";

/** Respostas estruturadas da anamnese (15 booleanas + 5 textuais). */
export interface AnamnesisAnswers {
  alergias: boolean;
  alergias_descricao: string;
  medicamentos_em_uso: boolean;
  medicamentos_descricao: string;
  doencas_sistemicas: boolean;
  doencas_descricao: string;
  cirurgias_previas: boolean;
  cirurgias_descricao: string;
  outras_informacoes: string;
  cardiopatia: boolean;
  hipertensao: boolean;
  diabetes: boolean;
  gestante: boolean;
  tabagismo: boolean;
  etilismo: boolean;
  anticoagulante: boolean;
  asma: boolean;
  epilepsia: boolean;
  hepatite: boolean;
  hiv: boolean;
  [key: string]: boolean | string;
}

export interface Anamnesis {
  id: string;
  patient_id: string;
  dentist_id: string | null;
  dentist_name: string | null;
  answers: Record<string, boolean | string>;
  blood_pressure: string | null;
  /** Frequência cardíaca (bpm) na anamnese legada (opcional). */
  heart_rate_bpm?: number | null;
  chief_complaint: string;
  observations: string | null;
  signed_mode: AnamnesisSignedMode | string;
  signed_at: string | null;
  /** Data URL PNG da assinatura (somente leitura após salvar). */
  signature_data: string | null;
  content_sha256: string;
  created_at: string;
  /** Fase 8 (CFO): `COMPLETE` ou `SUMMARY`. */
  mode?: string;
  /** 17 blocos da anamnese CFO (valores texto ou objeto com itens). */
  blocks?: Record<string, unknown>;
  /** Inventario odontologico estruturado. */
  inventory?: Record<string, unknown>;
  /** Declaracao de veracidade e dados do signatario. */
  declaration?: Record<string, unknown>;
  /** Metadados de assinatura (capacidade civil, testemunha etc.). */
  signature_meta?: Record<string, unknown>;
  prefilled_by_patient?: boolean;
}

export interface AnamnesisInput {
  patient_id: string;
  dentist_id?: string | null;
  answers: Record<string, boolean | string>;
  blood_pressure: string;
  heart_rate_bpm?: number | null;
  chief_complaint: string;
  observations: string;
  signed_mode: string;
  signature_data: string;
}

export interface OdontogramBudgetLink {
  item_id: string;
  budget_id: string;
  budget_code: string;
  budget_title: string;
  plan_name: string;
  procedure_name: string;
  tooth_code: string | null;
  surface: string | null;
  approval_status: string;
  execution_status: string;
}

export interface OdontogramEntry {
  id: string;
  patient_id: string;
  /** `PERMANENT` ou `DECIDUOUS` (derivado do código FDI). */
  dentition: string;
  scope: string;
  tooth_code: string | null;
  /** `null` = dente inteiro; caso contrário V, P, L, M, D, O ou I. */
  surface: string | null;
  condition: string;
  notes: string | null;
  source_budget_item_id: string | null;
  recorded_by_name: string | null;
  recorded_at: string;
  is_current: boolean;
  superseded_by_id: string | null;
  linked_items: OdontogramBudgetLink[];
  /** `INITIAL`, `PLANNED` ou `EXECUTED`. */
  phase: string;
  /** `PRESENCE`, `ROOT_ENDO`, `IMPLANT`, `CORONAL_FACE`, `PROSTHESIS` ou `ORTHO_PERIO`. */
  layer: string;
  /** Alvo anatomico: `WHOLE`, face (`V`..`I`, `CERVICAL`) ou raiz (`ROOT_*`). */
  target_part: string;
  material: string | null;
  implant_state: string | null;
  /** `THIRD_PARTY` ou `CLINIC`. */
  origin: string;
  /** `BASE` ou `ADDENDUM`. */
  entry_kind: string;
  amends_entry_id: string | null;
  reason: string | null;
  source_evolution_id: string | null;
}

export interface SignaturePolicy {
  capacity: string;
  patient_may_sign: boolean;
  responsible_required: boolean;
  responsible_corroborates: boolean;
  a_rogo_allowed: boolean;
  warning: string;
}

export interface OdontogramFreeze {
  patient_id: string;
  frozen_at: string;
  frozen_by_name: string | null;
  content_sha256: string;
  frozen: boolean;
  entries_count: number;
  addendums_count: number;
}

export interface Odontogram {
  patient_id: string;
  entries: OdontogramEntry[];
  freeze: OdontogramFreeze | null;
  descriptive: string;
  descriptive_is_custom: boolean;
  descriptive_updated_at: string | null;
  descriptive_updated_by_name: string | null;
  signature_policy: SignaturePolicy | null;
}

export interface OdontogramInput {
  patient_id: string;
  tooth_code: string;
  surface: string;
  condition: string;
  notes: string;
  source_budget_item_id?: string | null;
}

export interface OdontogramApplyInput {
  item_id: string;
  condition: string;
  notes: string;
}

export type BudgetStatus = "RASCUNHO" | "ENVIADO" | "APROVADO_TOTAL" | "APROVADO_PARCIAL" | "RECUSADO" | "EXPIRADO";
export type BudgetDecision = "APPROVED" | "DEFERRED" | "REJECTED";
export type BudgetExecutionStatus = "PENDING" | "IN_PROGRESS" | "COMPLETED" | "CANCELLED";

export interface BudgetFilter {
  patient_id?: string | null;
  status?: string | null;
}

export interface BudgetSummary {
  id: string;
  code: string;
  patient_id: string;
  patient_name: string;
  dentist_id: string;
  dentist_name: string;
  title: string;
  status: BudgetStatus | string;
  valid_until: string | null;
  selected_plan_id: string | null;
  items_count: number;
  total_cents: number;
  approved_total_cents: number;
  approved_items_count: number;
  created_at: string;
  updated_at: string;
  approved_at: string | null;
}

export interface BudgetItem {
  id: string;
  plan_id: string;
  procedure_id: string | null;
  procedure_name: string;
  procedure_code: string | null;
  category: string | null;
  tooth_scope: string | null;
  tooth_code: string | null;
  surfaces: string[];
  unit_price_cents: number;
  discount_cents: number;
  net_cents: number;
  lab_cost_cents: number;
  dentist_id: string;
  dentist_name: string | null;
  execution_status: BudgetExecutionStatus | string;
  approval_status: string;
  odontogram_entry_id: string | null;
  odontogram_condition: string | null;
  notes: string | null;
  sort_order: number;
  created_at: string;
}

export interface BudgetPlan {
  id: string;
  budget_id: string;
  name: string;
  is_selected: boolean;
  subtotal_cents: number;
  discount_type: "FIXED" | "PERCENT" | string | null;
  discount_value: number;
  discount_cents: number;
  total_cents: number;
  /** Parcela do desconto global do orçamento aplicada a este plano. */
  budget_discount_cents: number;
  final_total_cents: number;
  installment_count: number;
  installment_value_cents: number;
  last_installment_cents: number;
  items_count: number;
  approved_items_count: number;
  approved_total_cents: number;
  sort_order: number;
  created_at: string;
  items: BudgetItem[];
}

export interface BudgetEvent {
  id: string;
  action: string;
  summary: string;
  user_name: string | null;
  created_at: string;
}

export interface Budget {
  id: string;
  code: string;
  patient_id: string;
  patient_name: string;
  dentist_id: string;
  dentist_name: string;
  price_table_id: string;
  price_table_name: string;
  title: string;
  status: BudgetStatus | string;
  global_discount_type: string | null;
  global_discount_value: number;
  notes: string | null;
  valid_until: string | null;
  approved_plan_id: string | null;
  approved_total_cents: number;
  approved_items_count: number;
  decision_notes: string | null;
  approved_by_name: string | null;
  approved_at: string | null;
  created_at: string;
  updated_at: string;
  plans: BudgetPlan[];
  history: BudgetEvent[];
  can_edit: boolean;
  can_approve: boolean;
  can_manage: boolean;
  can_odontogram: boolean;
}

export interface BudgetInput {
  id?: string | null;
  patient_id: string;
  dentist_id: string;
  title: string;
  notes: string;
  valid_until: string;
  global_discount_type?: string | null;
  global_discount_value: number;
}

export interface BudgetPlanInput {
  id?: string | null;
  budget_id: string;
  name: string;
  discount_type?: string | null;
  discount_value: number;
  installment_count: number;
}

export interface BudgetItemInput {
  id?: string | null;
  plan_id: string;
  procedure_id: string;
  dentist_id?: string | null;
  unit_price_cents?: number | null;
  discount_cents: number;
  tooth_code: string;
  surfaces: string[];
  notes: string;
}

export interface BudgetStatusInput {
  id: string;
  status: string;
  notes: string;
}

export interface BudgetApproveDecisionInput {
  item_id: string;
  decision: string;
}

export interface BudgetApproveInput {
  id: string;
  plan_id: string;
  decisions: BudgetApproveDecisionInput[];
  notes: string;
}

export interface BudgetItemExecutionInput {
  item_id: string;
  status: string;
}

export interface EvolutionMaterial {
  name: string;
  quantity: number;
  unit: string;
  notes: string;
}

export interface Evolution {
  id: string;
  patient_id: string;
  dentist_id: string;
  dentist_name: string | null;
  appointment_id: string | null;
  tooth_scope: string | null;
  description: string;
  materials_used: string | null;
  materials?: EvolutionMaterial[];
  parent_evolution_id: string | null;
  locked_after_at: string;
  is_locked: boolean;
  can_edit: boolean;
  can_add_addendum: boolean;
  created_by_name: string | null;
  created_at: string;
  updated_at: string;
  addendums: Evolution[];
  tooth_region?: string | null;
  procedures_performed?: string | null;
  intercurrences?: string | null;
  guidance?: string | null;
  exams_requested?: string | null;
  justified_absence?: boolean;
  unjustified_absence?: boolean;
  patient_signature_mode?: string;
  patient_signer_type?: string;
  has_patient_signature?: boolean;
  assistant_visto?: string | null;
  retification_reason?: string | null;
  is_retification?: boolean;
}

export interface EvolutionInput {
  patient_id: string;
  dentist_id: string;
  appointment_id?: string | null;
  tooth_scope: string;
  description: string;
  materials_used: string;
  materials?: EvolutionMaterial[];
  tooth_region?: string;
  procedures_performed?: string;
  intercurrences?: string;
  guidance?: string;
  exams_requested?: string;
  justified_absence?: boolean;
  unjustified_absence?: boolean;
  patient_signature_mode?: string;
  patient_signature_data?: string;
  patient_signer_type?: string;
  assistant_visto?: string;
  planned_odontogram_entry_ids?: string[];
}

export interface EvolutionUpdateInput {
  id: string;
  tooth_scope: string;
  description: string;
  materials_used: string;
}

export interface EvolutionAddendumInput {
  evolution_id: string;
  description: string;
  materials_used: string;
  materials?: EvolutionMaterial[];
  reason?: string;
  tooth_region?: string;
  procedures_performed?: string;
  intercurrences?: string;
  guidance?: string;
  exams_requested?: string;
}

// ---------------------------------------------------------------------------
// Fase 5 - Motor PDF, documentos, assinaturas e WhatsApp
// ---------------------------------------------------------------------------

export type DocumentCategory =
  | "POST_OP"
  | "CONSENT_GENERAL"
  | "CONSENT_SPECIFIC"
  | "PRESCRIPTION"
  | "PRESCRIPTION_CONTROLLED"
  | "CERTIFICATE"
  | "DECLARATION"
  | "EXAM_ORDER";

export type DocumentSignedMode = "NONE" | "PAPER" | "SCREEN";

export interface Medication {
  id: string;
  name: string;
  active_ingredient: string;
  presentation: string;
  concentration: string;
  pharmaceutical_form: string;
  recipe_extenso: string;
  notes: string | null;
  active: boolean;
  created_at: string;
  updated_at: string;
}

export interface MedicationInput {
  id?: string | null;
  name: string;
  active_ingredient: string;
  presentation: string;
  concentration: string;
  pharmaceutical_form: string;
  recipe_extenso: string;
  notes: string;
  active: boolean;
}

export interface MedicationFilter {
  query?: string;
  include_inactive?: boolean;
}

export interface DocumentTemplate {
  id: string;
  category: DocumentCategory | string;
  title: string;
  specialty: string | null;
  body_template: string;
  requires_signature: boolean;
  is_default: boolean;
  active: boolean;
  placeholders: string[];
  free_placeholders: string[];
  created_at: string;
  updated_at: string;
}

export interface DocumentTemplateInput {
  id?: string | null;
  category: string;
  title: string;
  specialty: string;
  body_template: string;
  requires_signature: boolean;
  is_default: boolean;
  active: boolean;
}

export interface AllergyAlert {
  id: string;
  tipo: string;
  descricao: string;
  severidade: string;
  source: string;
}

export interface DocumentFilter {
  patient_id?: string | null;
  category?: string | null;
  date_from?: string | null;
  date_to?: string | null;
  signed_mode?: string | null;
}

export interface IssuedDocumentSummary {
  id: string;
  patient_id: string;
  patient_name: string;
  dentist_id: string | null;
  dentist_name: string | null;
  appointment_id: string | null;
  template_id: string | null;
  category: DocumentCategory | string;
  title: string;
  signed_mode: DocumentSignedMode | string;
  signed_at: string | null;
  issued_at: string;
  issued_by_name: string | null;
  pdf_sha256: string;
  content_sha256: string;
  size_bytes: number;
  allergy_alerts: AllergyAlert[];
  allergy_acknowledged: boolean;
}

export interface IssuedDocument {
  id: string;
  patient_id: string;
  patient_name: string;
  dentist_id: string | null;
  dentist_name: string | null;
  appointment_id: string | null;
  template_id: string | null;
  category: DocumentCategory | string;
  title: string;
  rendered_content: string;
  signed_mode: DocumentSignedMode | string;
  signed_at: string | null;
  issued_at: string;
  issued_by_name: string | null;
  pdf_sha256: string;
  content_sha256: string;
  size_bytes: number;
  has_signature: boolean;
  allergy_alerts: AllergyAlert[];
  allergy_acknowledged: boolean;
}

export interface IssuedDocumentPdf {
  id: string;
  file_name: string;
  pdf_base64: string;
  size_bytes: number;
  pdf_sha256: string;
  page_count: number;
}

export interface SavedDocument {
  file_name: string;
  path: string;
  size_bytes: number;
}

export interface DocumentPreviewInput {
  patient_id: string;
  template_id: string;
  dentist_id?: string | null;
  appointment_id?: string | null;
  variables: Record<string, string>;
}

export interface DocumentPreview {
  template_id: string;
  category: string;
  title: string;
  requires_signature: boolean;
  rendered_content: string;
  allergy_alerts: AllergyAlert[];
  requires_allergy_ack: boolean;
  free_placeholders: string[];
  patient_id: string;
  patient_name: string;
  dentist_id: string | null;
  dentist_name: string | null;
}

export interface DocumentIssueInput {
  patient_id: string;
  template_id: string;
  dentist_id?: string | null;
  appointment_id?: string | null;
  variables: Record<string, string>;
  signed_mode: DocumentSignedMode | string;
  signature_data: string;
  allergy_acknowledged: boolean;
}

export interface AnamnesisPdfInput {
  anamnesis_id: string;
}

export type WhatsappTemplateCategory = "CONFIRMACAO" | "LEMBRETE" | "REAGENDAMENTO" | "ORCAMENTO" | "POS_OPERATORIO" | "GERAL";

export interface WhatsappTemplate {
  id: string;
  category: WhatsappTemplateCategory | string;
  title: string;
  body_template: string;
  active: boolean;
  sort_order: number;
  placeholders: string[];
  created_at: string;
  updated_at: string;
}

export interface WhatsappTemplateInput {
  id?: string | null;
  category: string;
  title: string;
  body_template: string;
  active: boolean;
  sort_order: number;
}

export interface WhatsappRenderInput {
  template_id?: string | null;
  body: string;
  patient_id: string;
  phone: string;
  dentist_id?: string | null;
  variables: Record<string, string>;
}

export interface WhatsappRender {
  template_id: string | null;
  patient_id: string;
  patient_name: string;
  message: string;
  phone: string;
  url: string;
}

// ---------------------------------------------------------------------------
// Fase 6: financeiro, comissões, caixa e estoque
// ---------------------------------------------------------------------------

export type ReceivableStatus = "PENDING" | "PARTIAL" | "PAID" | "OVERDUE" | "CANCELLED";

export interface PaymentMethod {
  id: string;
  name: string;
  fee_bps: number;
  active: boolean;
  sort_order: number;
}

export interface Receivable {
  id: string;
  patient_id: string;
  patient_name: string;
  budget_id: string | null;
  budget_code: string | null;
  plan_id: string | null;
  description: string;
  installment_number: number;
  total_installments: number;
  due_date: string;
  amount_cents: number;
  paid_cents: number;
  outstanding_cents: number;
  status: ReceivableStatus | string;
  created_at: string;
  updated_at: string;
  cancelled_at: string | null;
  cancel_reason: string | null;
}

export interface ReceivableFilter {
  patient_id?: string | null;
  budget_id?: string | null;
  status?: string | null;
  from_due?: string | null;
  to_due?: string | null;
}

export interface ReceivableInput {
  id?: string | null;
  patient_id: string;
  description: string;
  amount_cents: number;
  due_date: string;
  installments: number;
}

export interface ReceivableCancelInput {
  id: string;
  reason: string;
}

export interface BudgetReceivablesInput {
  budget_id: string;
  first_due_date: string;
}

export interface PaymentAllocationInput {
  receivable_id: string;
  amount_cents: number;
}

export interface PaymentInput {
  allocations: PaymentAllocationInput[];
  method_id: string;
  card_fee_bps?: number | null;
  discount_cents?: number;
  reference: string;
  notes: string;
}

export interface PaymentAllocation {
  id: string;
  receivable_id: string;
  description: string;
  installment_number: number;
  total_installments: number;
  due_date: string;
  allocated_cents: number;
  discount_cents: number;
}

export interface Payment {
  id: string;
  receipt_number: string;
  patient_id: string;
  patient_name: string;
  received_at: string;
  amount_cents: number;
  discount_cents: number;
  card_fee_bps: number;
  fee_cents: number;
  net_amount_cents: number;
  method: string;
  reference: string | null;
  notes: string | null;
  reversed_by_payment_id: string | null;
  reversal_of_payment_id: string | null;
  cash_session_id: string | null;
  created_by_name: string | null;
  created_at: string;
  allocations: PaymentAllocation[];
}

export interface PaymentFilter {
  patient_id?: string | null;
  session_id?: string | null;
  from_date?: string | null;
  to_date?: string | null;
}

export interface PaymentRefundInput {
  payment_id: string;
  reason: string;
}

export interface CashSessionOpenInput {
  opening_balance_cents: number;
}

export interface CashSessionCloseInput {
  counted_closing_cents: number;
  notes: string;
}

export interface CashMovementInput {
  kind: "SANGRIA" | "SUPRIMENTO";
  amount_cents: number;
  reason: string;
}

export interface CashMovement {
  id: string;
  kind: "SANGRIA" | "SUPRIMENTO" | string;
  amount_cents: number;
  reason: string;
  created_by_name: string | null;
  created_at: string;
}

export interface CashSession {
  id: string;
  opened_at: string;
  closed_at: string | null;
  opened_by_name: string | null;
  closed_by_name: string | null;
  opening_balance_cents: number;
  expected_closing_cents: number;
  counted_closing_cents: number | null;
  difference_cents: number | null;
  payments_total_cents: number;
  payments_net_cents: number;
  cash_payments_cents: number;
  expenses_paid_cents: number;
  payments_count: number;
  expenses_count: number;
  notes: string | null;
  status: string;
  cash_sangria_cents: number;
  cash_suprimento_cents: number;
  movements: CashMovement[];
  payments: Payment[];
  expenses: Expense[];
}

export interface CashSessionSummary {
  id: string;
  opened_at: string;
  closed_at: string | null;
  opened_by_name: string | null;
  closed_by_name: string | null;
  opening_balance_cents: number;
  expected_closing_cents: number | null;
  counted_closing_cents: number | null;
  difference_cents: number | null;
  payments_total_cents: number;
  expenses_total_cents: number;
  payments_count: number;
  expenses_count: number;
  notes: string | null;
  status: string;
}

export interface ExpenseInput {
  id?: string | null;
  description: string;
  category: string;
  supplier: string;
  amount_cents: number;
  due_date: string;
  recurrence: string;
  dentist_id?: string | null;
  notes: string;
}

export interface Expense {
  id: string;
  description: string;
  category: string;
  supplier: string | null;
  amount_cents: number;
  due_date: string;
  paid_at: string | null;
  method: string | null;
  status: string;
  is_overdue: boolean;
  recurrence: string | null;
  dentist_id: string | null;
  dentist_name: string | null;
  cash_session_id: string | null;
  notes: string | null;
  created_by_name: string | null;
  created_at: string;
  updated_at: string;
}

export interface ExpenseFilter {
  status?: string | null;
  from_due?: string | null;
  to_due?: string | null;
}

export interface ExpensePayInput {
  id: string;
  method_id: string;
}

export interface ExpenseCancelInput {
  id: string;
}

export interface DentistCommission {
  id: string;
  dentist_id: string;
  dentist_name: string;
  budget_item_id: string | null;
  procedure_name: string | null;
  payment_allocation_id: string | null;
  base_amount_cents: number;
  lab_deduction_cents: number;
  card_fee_deduction_cents: number;
  commission_bps: number;
  commission_amount_cents: number;
  status: string;
  payout_id: string | null;
  notes: string | null;
  created_at: string;
}

export interface CommissionFilter {
  dentist_id?: string | null;
  status?: string | null;
  from_date?: string | null;
  to_date?: string | null;
}

export interface CommissionSummary {
  ready_cents: number;
  pending_cents: number;
  paid_cents: number;
  cancelled_cents: number;
}

export interface CommissionPayoutInput {
  dentist_id: string;
  period_start: string;
  period_end: string;
  method: string;
  notes: string;
}

export interface CommissionPayout {
  id: string;
  dentist_id: string;
  dentist_name: string;
  period_start: string;
  period_end: string;
  total_cents: number;
  method: string | null;
  paid_at: string;
  notes: string | null;
  created_by_name: string | null;
  created_at: string;
  commissions_count: number;
}

export interface CommissionStatementInput {
  dentist_id?: string | null;
  period_start: string;
  period_end: string;
}

export interface InventoryItemInput {
  id?: string | null;
  name: string;
  sku: string;
  category: string;
  unit: string;
  min_qty: number;
  unit_cost_cents: number;
  supplier: string;
  batch: string;
  expires_at: string;
  notes: string;
}

export interface InventoryItem {
  id: string;
  name: string;
  sku: string | null;
  category: string;
  unit: string;
  current_qty: number;
  min_qty: number;
  unit_cost_cents: number;
  total_value_cents: number;
  supplier: string | null;
  batch: string | null;
  expires_at: string | null;
  notes: string | null;
  active: boolean;
  is_low: boolean;
  is_expired: boolean;
  is_expiring_soon: boolean;
  days_to_expire: number | null;
  created_at: string;
  updated_at: string;
}

export interface InventoryMovementInput {
  item_id: string;
  movement_type: string;
  qty: number;
  unit_cost_cents?: number | null;
  reason: string;
  reference: string;
}

export interface InventoryMovement {
  id: string;
  item_id: string;
  item_name: string | null;
  movement_type: string;
  qty: number;
  unit_cost_cents: number | null;
  reason: string | null;
  reference: string | null;
  created_by_name: string | null;
  created_at: string;
}

export interface InventoryFilter {
  search: string;
  only_low: boolean;
  only_expired: boolean;
  include_inactive: boolean;
}

export interface DashboardFinancePoint {
  month: string;
  label: string;
  received_cents: number;
  expenses_cents: number;
}

export interface PdfArtifact {
  file_name: string;
  pdf_base64: string;
  page_count: number;
  pdf_sha256: string;
}

export interface PdfArtifactSaveInput {
  file_name: string;
  pdf_base64: string;
}

// ---------------------------------------------------------------------------
// Fase 8 - Prontuario CFO (Manual do Prontuario do Paciente, CFO 2026)
// ---------------------------------------------------------------------------

export interface PatientRetention {
  patient_id: string;
  patient_name: string;
  birth_date: string | null;
  age_years: number | null;
  is_minor: boolean;
  signature_policy: SignaturePolicy;
  last_record_at: string | null;
  minimum_retention_until: string | null;
  recommendation: string;
  legal_basis: string;
  notes: string;
}

export interface OdontogramLayerInput {
  patient_id: string;
  tooth_code: string;
  condition: string;
  phase?: string;
  layer?: string;
  target_part?: string;
  material?: string;
  implant_state?: string;
  origin?: string;
  notes?: string;
  source_budget_item_id?: string | null;
}

export interface OdontogramAddendumInput {
  patient_id: string;
  tooth_code?: string;
  condition: string;
  layer?: string;
  target_part?: string;
  material?: string;
  implant_state?: string;
  origin?: string;
  notes?: string;
  reason: string;
  amends_entry_id?: string | null;
}

export interface OdontogramFreezeInput {
  patient_id: string;
}

export interface OdontogramDescriptiveInput {
  patient_id: string;
  text: string;
}

export interface OdontogramPdfInput {
  patient_id: string;
  phase?: string;
}

export interface OdontogramBudgetInput {
  entry_id: string;
  procedure_id: string;
  dentist_id: string;
  budget_id?: string | null;
  plan_id?: string | null;
  unit_price_cents?: number | null;
  notes?: string;
}

export interface ClinicCfo {
  entity_type: string;
  professional_name: string;
  professional_cro_numero: string;
  professional_cro_uf: string;
  epao_cro_registration: string;
  cnes: string;
  rt_name: string;
  rt_cro_numero: string;
  rt_cro_uf: string;
  extra: Record<string, unknown>;
}

export interface PatientCfoExtra {
  nome_social: string;
  contato_emergencia_nome: string;
  contato_emergencia_parentesco: string;
  contato_emergencia_telefone: string;
  responsavel_parentesco: string;
  origem_indicacao: string;
  observacoes_clinicas: string;
  extra: Record<string, unknown>;
}

export interface AnamnesisCfoInput {
  patient_id: string;
  dentist_id?: string | null;
  mode: string;
  blocks: Record<string, unknown>;
  inventory: Record<string, unknown>;
  declaration: Record<string, unknown>;
  blood_pressure: string;
  chief_complaint: string;
  observations: string;
  signed_mode: string;
  signature_data: string;
  signer_type: string;
  signer_name: string;
  signer_document: string;
  prefilled_by_patient: boolean;
}

export interface PhysicalExamInput {
  id?: string | null;
  patient_id: string;
  dentist_id?: string | null;
  exam_date: string;
  biotype: string;
  heart_rate_bpm?: number | null;
  blood_pressure: string;
  ambulation: string;
  emotional_state: string;
  facial_symmetry: string;
  lymph_nodes: string;
  extraoral: string;
  intraoral: string;
  occlusion_angle: string;
  anterior_guidance: string;
  laterality: string;
  occlusal_interferences: string;
  dtm: string;
  diagnosis: string;
  notes: string;
  extra: Record<string, unknown>;
}

export interface PhysicalExam {
  id: string;
  patient_id: string;
  dentist_id: string | null;
  dentist_name: string | null;
  exam_date: string;
  biotype: string;
  heart_rate_bpm: number | null;
  blood_pressure: string;
  ambulation: string;
  emotional_state: string;
  facial_symmetry: string;
  lymph_nodes: string;
  extraoral: string;
  intraoral: string;
  occlusion_angle: string;
  anterior_guidance: string;
  laterality: string;
  occlusal_interferences: string;
  dtm: string;
  diagnosis: string;
  notes: string;
  extra: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface ClinicalDiagnosisInput {
  patient_id: string;
  physical_exam_id?: string | null;
  dentist_id?: string | null;
  description: string;
  cid: string;
  suspected_lesion: boolean;
  referral_required: boolean;
}

export interface ClinicalDiagnosis {
  id: string;
  patient_id: string;
  physical_exam_id: string | null;
  dentist_id: string | null;
  description: string;
  cid: string;
  suspected_lesion: boolean;
  referral_required: boolean;
  created_by_name: string | null;
  created_at: string;
}

export interface CfoAnnexInput {
  id?: string | null;
  patient_id: string;
  dentist_id?: string | null;
  annex_type: string;
  title?: string;
  payload: Record<string, unknown>;
}

export interface CfoAnnexIssueInput {
  id: string;
  signed_mode: string;
  signature_data?: string;
  patient_signature_data?: string;
  signer_type?: string;
  signer_name?: string;
  signer_document?: string;
  witness_name?: string;
  witness_document?: string;
  fingerprint_collected?: boolean;
  two_copies?: boolean;
  allergy_acknowledged?: boolean;
}

export interface CfoAnnex {
  id: string;
  patient_id: string;
  patient_name: string;
  dentist_id: string | null;
  annex_type: string;
  annex_label: string;
  title: string;
  status: string;
  payload: Record<string, unknown>;
  issued_document_id: string | null;
  created_by_name: string | null;
  created_at: string;
  updated_at: string;
}

export interface CfoAnnexRevokeInput {
  id: string;
  reason: string;
}

export interface CfoAnnexField {
  key: string;
  label: string;
  kind: string;
  required: boolean;
  options: string[];
}

export interface CfoAnnexTemplate {
  annex_type: string;
  label: string;
  description: string;
  editor_notes: string[];
  fields: CfoAnnexField[];
}

export interface PatientAccess {
  id: string;
  timestamp: string;
  user_name: string | null;
  user_role: string | null;
  action: string;
  summary: string;
}

export interface PatientRecordExportInput {
  patient_id: string;
  reason: string;
}

export interface PatientRecordExport {
  document_id: string | null;
  file_name: string;
  path: string | null;
  size_bytes: number;
  sha256: string;
  sections: string[];
  generated_at: string;
}

// ---------------------------------------------------------------------------
// Lote 9: artes e papelarias de PDF (branding)
// ---------------------------------------------------------------------------

export type ArtFontFamily = "SERIF" | "SANS";
export type ArtMarginPreset = "COMPACT" | "STANDARD" | "WIDE";
export type ArtContinuation = "FULL" | "COMPACT" | "FOOTER_ONLY";
export type ArtLogoFrame = "NONE" | "CIRCLE" | "ROUNDED" | "THIN_BORDER";
export type ArtLogoAlign = "LEFT" | "CENTER" | "RIGHT";
export type ArtLogoFallback = "EMBLEM" | "MONOGRAM";
export type ArtWatermarkStyle = "EMBLEM" | "LOGO";
export type ArtPageFormat = "A4" | "A5" | "A4_2UP";

export interface ArtColors {
  primary: string;
  primary_light: string;
  secondary: string;
  tint: string;
  tint_strong: string;
  border: string;
  ink: string;
  muted: string;
  paper: string;
}

export interface ArtHeaderConfig {
  top_bar: boolean;
  curves: boolean;
  divider: boolean;
  frame: boolean;
  show_logo: boolean;
  logo_frame: ArtLogoFrame | string;
  logo_align: ArtLogoAlign | string;
  logo_height_px: number;
  fallback: ArtLogoFallback | string;
  contact_in_header: boolean;
}

export interface ArtWatermarkConfig {
  show: boolean;
  opacity: number;
  style: ArtWatermarkStyle | string;
}

export interface ArtFooterConfig {
  show_page_numbers: boolean;
  show_document_id: boolean;
  show_contact: boolean;
  custom_text: string;
}

export interface ArtTheme {
  schema: number;
  preset_id: string;
  name: string;
  colors: ArtColors;
  font_family: ArtFontFamily | string;
  base_font_size: number;
  margin_preset: ArtMarginPreset | string;
  continuation: ArtContinuation | string;
  header: ArtHeaderConfig;
  watermark: ArtWatermarkConfig;
  patient_card: boolean;
  footer: ArtFooterConfig;
  seal_text: string;
  rubrica_text: string;
}

export interface DocumentArtOverride {
  page_format?: ArtPageFormat | string | null;
  custom_title?: string | null;
  seal_text?: string | null;
  show_watermark?: boolean | null;
  watermark_opacity?: number | null;
  show_curves?: boolean | null;
  contact_in_header?: boolean | null;
  contact_in_footer?: boolean | null;
  header_text?: string | null;
  intro_text?: string | null;
  closing_text?: string | null;
  footer_text?: string | null;
}

export interface BrandingAsset {
  id: string;
  file_name: string;
  relative_path: string;
  mime_type: string;
  width: number;
  height: number;
  sha256: string;
  size_bytes: number;
  created_at: string;
}

export interface ArtPreset {
  id: string;
  name: string;
  description: string;
  theme: ArtTheme;
}

export interface ArtDocType {
  doc_type: string;
  label: string;
  description: string;
  formats: string[];
  default_format: string;
}

export interface DocumentArtOverrideEntry {
  doc_type: string;
  label: string;
  doc_override: DocumentArtOverride;
}

export interface DocumentArtState {
  theme: ArtTheme;
  presets: ArtPreset[];
  doc_types: ArtDocType[];
  overrides: DocumentArtOverrideEntry[];
  assets: BrandingAsset[];
  logo_asset_id: string | null;
  logo_alt_asset_id: string | null;
  warnings: string[];
  can_manage: boolean;
}

export interface DocumentArtSaveInput {
  theme: ArtTheme;
  logo_asset_id?: string | null;
  logo_alt_asset_id?: string | null;
}

export interface DocumentArtOverrideInput {
  doc_type: string;
  doc_override: DocumentArtOverride;
}

export interface BrandingLogoUploadInput {
  file_name: string;
  mime_type: string;
  data_base64: string;
}

export interface DocumentArtExport {
  file_name: string;
  theme_json: string;
  overrides_json: string;
  schema: number;
  exported_at: string;
}

export interface DocumentArtImportInput {
  theme_json: string;
  overrides_json?: string | null;
}

export interface DocumentArtTestPdfInput {
  doc_type: string;
  page_format?: string | null;
}
