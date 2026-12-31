//! Perfis de acesso (RBAC) e catálogo de permissões. Fonte de verdade no backend Rust.

use odontoclinic_shared::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Role {
    Administrador,
    Dentista,
    Recepcao,
    Tecnico,
}

impl Role {
    pub const fn as_str(self) -> &'static str {
        match self {
            Role::Administrador => "ADMINISTRADOR",
            Role::Dentista => "DENTISTA",
            Role::Recepcao => "RECEPCAO",
            Role::Tecnico => "TECNICO",
        }
    }

    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw.trim().to_uppercase().as_str() {
            "ADMINISTRADOR" | "ADMIN" => Ok(Role::Administrador),
            "DENTISTA" => Ok(Role::Dentista),
            "RECEPCAO" | "RECEPÇÃO" => Ok(Role::Recepcao),
            "TECNICO" | "TÉCNICO" | "TECNICO_QA" | "QA" => Ok(Role::Tecnico),
            other => Err(AppError::validation(format!("Perfil de acesso inválido: {other}"))),
        }
    }

    pub fn permissions(self) -> Vec<Permission> {
        use Permission::*;
        match self {
            Role::Administrador => Permission::all().to_vec(),
            Role::Dentista => vec![
                DashboardView,
                AgendaView,
                AgendaManage,
                PatientsViewAdmin,
                PatientsViewClinical,
                PatientsManage,
                PatientsViewAlertsBasic,
                AnamnesisView,
                AnamnesisManage,
                OdontogramView,
                OdontogramManage,
                EvolutionsView,
                EvolutionsManage,
                BudgetsView,
                BudgetsManage,
                BudgetsApprove,
                FinancialView,
                CommissionsViewOwn,
                InventoryView,
                PriceTablesView,
                DocumentsView,
                DocumentsIssue,
                DocumentArtManage,
                WhatsappUse,
                AuditViewOwnPatients,
                MedicationsView,
            ],
            Role::Recepcao => vec![
                DashboardView,
                AgendaView,
                AgendaManage,
                PatientsViewAdmin,
                PatientsManage,
                PatientsViewAlertsBasic,
                BudgetsView,
                FinancialView,
                FinancialManagePayments,
                FinancialDiscount,
                FinancialCashOperator,
                DocumentsView,
                WhatsappUse,
            ],
            Role::Tecnico => vec![
                AuditView,
                SettingsBackupManage,
                SystemDiagnosticsView,
            ],
        }
    }

    pub fn can(self, permission: Permission) -> bool {
        self.permissions().contains(&permission)
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for Role {
    type Err = AppError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Permission {
    DashboardView,
    AgendaView,
    AgendaManage,
    PatientsViewAdmin,
    PatientsViewClinical,
    PatientsManage,
    PatientsArchive,
    PatientsViewAlertsBasic,
    AnamnesisView,
    AnamnesisManage,
    OdontogramView,
    OdontogramManage,
    EvolutionsView,
    EvolutionsManage,
    BudgetsView,
    BudgetsManage,
    BudgetsApprove,
    FinancialView,
    FinancialManagePayments,
    FinancialManageExpenses,
    FinancialManageCash,
    FinancialReverse,
    FinancialCancelReceivable,
    FinancialCashOperator,
    FinancialDiscount,
    CommissionsViewOwn,
    CommissionsManage,
    InventoryView,
    InventoryManage,
    PriceTablesView,
    PriceTablesManage,
    DocumentsView,
    DocumentsIssue,
    DocumentTemplatesManage,
    DocumentArtManage,
    WhatsappUse,
    WhatsappTemplatesManage,
    MedicationsView,
    MedicationsManage,
    AuditView,
    AuditViewOwnPatients,
    SystemDiagnosticsView,
    SettingsClinicManage,
    SettingsUsersManage,
    SettingsBackupManage,
}

impl Permission {
    pub const fn all() -> &'static [Permission] {
        use Permission::*;
        &[
            DashboardView,
            AgendaView,
            AgendaManage,
            PatientsViewAdmin,
            PatientsViewClinical,
            PatientsManage,
            PatientsArchive,
            PatientsViewAlertsBasic,
            AnamnesisView,
            AnamnesisManage,
            OdontogramView,
            OdontogramManage,
            EvolutionsView,
            EvolutionsManage,
            BudgetsView,
            BudgetsManage,
            BudgetsApprove,
            FinancialView,
            FinancialManagePayments,
            FinancialManageExpenses,
            FinancialManageCash,
            FinancialReverse,
            FinancialCancelReceivable,
            FinancialCashOperator,
            FinancialDiscount,
            CommissionsViewOwn,
            CommissionsManage,
            InventoryView,
            InventoryManage,
            PriceTablesView,
            PriceTablesManage,
            DocumentsView,
            DocumentsIssue,
            DocumentTemplatesManage,
            DocumentArtManage,
            WhatsappUse,
            WhatsappTemplatesManage,
            MedicationsView,
            MedicationsManage,
            AuditView,
            AuditViewOwnPatients,
            SystemDiagnosticsView,
            SettingsClinicManage,
            SettingsUsersManage,
            SettingsBackupManage,
        ]
    }

    pub const fn as_str(self) -> &'static str {
        use Permission::*;
        match self {
            DashboardView => "dashboard.view",
            AgendaView => "agenda.view",
            AgendaManage => "agenda.manage",
            PatientsViewAdmin => "patients.view_admin",
            PatientsViewClinical => "patients.view_clinical",
            PatientsManage => "patients.manage",
            PatientsArchive => "patients.archive",
            PatientsViewAlertsBasic => "patients.view_alerts_basic",
            AnamnesisView => "anamnesis.view",
            AnamnesisManage => "anamnesis.manage",
            OdontogramView => "odontogram.view",
            OdontogramManage => "odontogram.manage",
            EvolutionsView => "evolutions.view",
            EvolutionsManage => "evolutions.manage",
            BudgetsView => "budgets.view",
            BudgetsManage => "budgets.manage",
            BudgetsApprove => "budgets.approve",
            FinancialView => "financial.view",
            FinancialManagePayments => "financial.manage_payments",
            FinancialManageExpenses => "financial.manage_expenses",
            FinancialManageCash => "financial.manage_cash",
            FinancialReverse => "financial.reverse",
            FinancialCancelReceivable => "financial.cancel_receivable",
            FinancialCashOperator => "financial.cash_operator",
            FinancialDiscount => "financial.discount",
            CommissionsViewOwn => "commissions.view_own",
            CommissionsManage => "commissions.manage",
            InventoryView => "inventory.view",
            InventoryManage => "inventory.manage",
            PriceTablesView => "price_tables.view",
            PriceTablesManage => "price_tables.manage",
            DocumentsView => "documents.view",
            DocumentsIssue => "documents.issue",
            DocumentTemplatesManage => "document_templates.manage",
            DocumentArtManage => "document_art.manage",
            WhatsappUse => "whatsapp.use",
            WhatsappTemplatesManage => "whatsapp_templates.manage",
            MedicationsView => "medications.view",
            MedicationsManage => "medications.manage",
            AuditView => "audit.view",
            AuditViewOwnPatients => "audit.view_own_patients",
            SystemDiagnosticsView => "system.diagnostics_view",
            SettingsClinicManage => "settings.clinic_manage",
            SettingsUsersManage => "settings.users_manage",
            SettingsBackupManage => "settings.backup_manage",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_has_all_permissions() {
        for p in Permission::all() {
            assert!(Role::Administrador.can(*p), "admin deve ter {p:?}");
        }
    }

    #[test]
    fn reception_is_blocked_from_sensitive_operations() {
        let blocked = [
            Permission::AnamnesisView,
            Permission::AnamnesisManage,
            Permission::OdontogramView,
            Permission::OdontogramManage,
            Permission::EvolutionsView,
            Permission::EvolutionsManage,
            Permission::BudgetsManage,
            Permission::BudgetsApprove,
            Permission::PriceTablesView,
            Permission::PriceTablesManage,
            Permission::CommissionsViewOwn,
            Permission::CommissionsManage,
            Permission::AuditView,
            Permission::DocumentsIssue,
            Permission::DocumentTemplatesManage,
            Permission::DocumentArtManage,
            Permission::SettingsClinicManage,
            Permission::SettingsUsersManage,
            Permission::SettingsBackupManage,
            Permission::PatientsArchive,
            Permission::PatientsViewClinical,
            Permission::FinancialManageExpenses,
            Permission::FinancialManageCash,
            Permission::FinancialReverse,
            Permission::FinancialCancelReceivable,
            Permission::InventoryManage,
            Permission::MedicationsManage,
        ];
        for p in blocked {
            assert!(!Role::Recepcao.can(p), "recepção NÃO deve ter {p:?}");
        }
        assert!(Role::Recepcao.can(Permission::AgendaManage));
        assert!(Role::Recepcao.can(Permission::PatientsManage));
        assert!(Role::Recepcao.can(Permission::FinancialManagePayments));
        assert!(Role::Recepcao.can(Permission::FinancialCashOperator));
        assert!(Role::Recepcao.can(Permission::FinancialDiscount));
        assert!(Role::Recepcao.can(Permission::WhatsappUse));
    }

    #[test]
    fn technician_has_audit_and_diagnostics_without_clinical_data() {
        assert!(Role::Tecnico.can(Permission::AuditView));
        assert!(Role::Tecnico.can(Permission::SystemDiagnosticsView));
        assert!(Role::Tecnico.can(Permission::SettingsBackupManage));
        let blocked = [
            Permission::PatientsViewClinical,
            Permission::PatientsViewAdmin,
            Permission::PatientsManage,
            Permission::AnamnesisView,
            Permission::OdontogramView,
            Permission::EvolutionsView,
            Permission::BudgetsView,
            Permission::FinancialView,
            Permission::DocumentsView,
            Permission::DocumentsIssue,
            Permission::SettingsUsersManage,
            Permission::SettingsClinicManage,
        ];
        for p in blocked {
            assert!(!Role::Tecnico.can(p), "técnico NÃO deve ter {p:?}");
        }
    }

    #[test]
    fn dentist_cannot_manage_global_settings_audit_or_prices() {
        let blocked = [
            Permission::AuditView,
            Permission::PriceTablesManage,
            Permission::SettingsClinicManage,
            Permission::SettingsUsersManage,
            Permission::SettingsBackupManage,
            Permission::CommissionsManage,
            Permission::PatientsArchive,
            Permission::FinancialManageExpenses,
            Permission::FinancialManageCash,
            Permission::FinancialReverse,
            Permission::FinancialCancelReceivable,
            Permission::MedicationsManage,
        ];
        for p in blocked {
            assert!(!Role::Dentista.can(p), "dentista NÃO deve ter {p:?}");
        }
        assert!(Role::Dentista.can(Permission::AuditViewOwnPatients));
        assert!(Role::Dentista.can(Permission::MedicationsView));
        assert!(Role::Dentista.can(Permission::AnamnesisManage));
        assert!(Role::Dentista.can(Permission::EvolutionsManage));
        assert!(Role::Dentista.can(Permission::BudgetsManage));
        assert!(Role::Dentista.can(Permission::DocumentsIssue));
        assert!(Role::Dentista.can(Permission::CommissionsViewOwn));
    }

    #[test]
    fn permission_strings_are_unique() {
        let mut names: Vec<&str> = Permission::all().iter().map(|p| p.as_str()).collect();
        names.sort_unstable();
        let len = names.len();
        names.dedup();
        assert_eq!(names.len(), len);
    }

    #[test]
    fn role_parsing_roundtrip() {
        for role in [Role::Administrador, Role::Dentista, Role::Recepcao, Role::Tecnico] {
            assert_eq!(Role::parse(role.as_str()).unwrap(), role);
        }
        assert!(Role::parse("GERENTE").is_err());
    }
}
