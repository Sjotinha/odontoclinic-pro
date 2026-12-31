//! Trilha de auditoria: ações padronizadas e entidade de evento.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AuditAction {
    Setup,
    Login,
    Logout,
    LoginFail,
    Lock,
    Unlock,
    ChangePassword,
    RecoverAccess,
    Backup,
    Restore,
    SafeRemove,
    Create,
    Update,
    Delete,
    Archive,
    Approve,
    Cancel,
    Payment,
    Refund,
    ExportPdf,
    Print,
    View,
}

impl AuditAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            AuditAction::Setup => "SETUP",
            AuditAction::Login => "LOGIN",
            AuditAction::Logout => "LOGOUT",
            AuditAction::LoginFail => "LOGIN_FAIL",
            AuditAction::Lock => "LOCK",
            AuditAction::Unlock => "UNLOCK",
            AuditAction::ChangePassword => "CHANGE_PASSWORD",
            AuditAction::RecoverAccess => "RECOVER_ACCESS",
            AuditAction::Backup => "BACKUP",
            AuditAction::Restore => "RESTORE",
            AuditAction::SafeRemove => "SAFE_REMOVE",
            AuditAction::Create => "CREATE",
            AuditAction::Update => "UPDATE",
            AuditAction::Delete => "DELETE",
            AuditAction::Archive => "ARCHIVE",
            AuditAction::Approve => "APPROVE",
            AuditAction::Cancel => "CANCEL",
            AuditAction::Payment => "PAYMENT",
            AuditAction::Refund => "REFUND",
            AuditAction::ExportPdf => "EXPORT_PDF",
            AuditAction::Print => "PRINT",
            AuditAction::View => "VIEW",
        }
    }
}

/// Evento de auditoria pronto para persistência (append-only).
#[derive(Debug, Clone)]
pub struct AuditEvent {
    pub id: Uuid,
    pub timestamp_utc: DateTime<Utc>,
    pub user_id: Option<Uuid>,
    pub user_role: Option<String>,
    pub action: AuditAction,
    pub entity: String,
    pub entity_id: Option<String>,
    pub summary: String,
    pub before_json: Option<String>,
    pub after_json: Option<String>,
}
