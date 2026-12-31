use serde::{Deserialize, Serialize};
use std::fmt;

/// Códigos de erro estáveis usados pelo frontend (nunca traduzir por mensagem).
pub mod codes {
    pub const VALIDATION: &str = "VALIDATION";
    pub const NOT_INITIALIZED: &str = "NOT_INITIALIZED";
    pub const ALREADY_INITIALIZED: &str = "ALREADY_INITIALIZED";
    pub const INVALID_CREDENTIALS: &str = "INVALID_CREDENTIALS";
    pub const ACCOUNT_INACTIVE: &str = "ACCOUNT_INACTIVE";
    pub const SESSION_REQUIRED: &str = "SESSION_REQUIRED";
    pub const FORBIDDEN: &str = "FORBIDDEN";
    pub const NOT_FOUND: &str = "NOT_FOUND";
    pub const CONFLICT: &str = "CONFLICT";
    pub const CRYPTO: &str = "CRYPTO";
    pub const VAULT_CORRUPT: &str = "VAULT_CORRUPT";
    pub const VAULT_NOT_FOUND: &str = "VAULT_NOT_FOUND";
    pub const DB: &str = "DB";
    pub const DB_LOCKED: &str = "DB_LOCKED";
    pub const DB_CORRUPT: &str = "DB_CORRUPT";
    pub const BACKUP_INVALID: &str = "BACKUP_INVALID";
    pub const INSTANCE_LOCKED: &str = "INSTANCE_LOCKED";
    pub const IO: &str = "IO";
    pub const INTERNAL: &str = "INTERNAL";
}

/// Erro estruturado que atravessa IPC, casos de uso e repositórios.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into(), details: None }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(codes::VALIDATION, message)
    }
    pub fn not_initialized(message: impl Into<String>) -> Self {
        Self::new(codes::NOT_INITIALIZED, message)
    }
    pub fn already_initialized(message: impl Into<String>) -> Self {
        Self::new(codes::ALREADY_INITIALIZED, message)
    }
    pub fn invalid_credentials(message: impl Into<String>) -> Self {
        Self::new(codes::INVALID_CREDENTIALS, message)
    }
    pub fn session_required(message: impl Into<String>) -> Self {
        Self::new(codes::SESSION_REQUIRED, message)
    }
    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(codes::FORBIDDEN, message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(codes::NOT_FOUND, message)
    }
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(codes::CONFLICT, message)
    }
    pub fn crypto(message: impl Into<String>) -> Self {
        Self::new(codes::CRYPTO, message)
    }
    pub fn vault_corrupt(message: impl Into<String>) -> Self {
        Self::new(codes::VAULT_CORRUPT, message)
    }
    pub fn db(message: impl Into<String>) -> Self {
        Self::new(codes::DB, message)
    }
    pub fn backup_invalid(message: impl Into<String>) -> Self {
        Self::new(codes::BACKUP_INVALID, message)
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::new(codes::IO, message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(codes::INTERNAL, message)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)?;
        if let Some(d) = &self.details {
            write!(f, " ({d})")?;
        }
        Ok(())
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        // Mensagem amigável em PT-BR para a UI; o texto técnico fica em `details`.
        AppError::io("Falha de entrada/saída ao acessar arquivos. Verifique permissões e espaço em disco.")
            .with_details(value.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(value: serde_json::Error) -> Self {
        AppError::internal("Não foi possível processar os dados. Verifique as informações e tente novamente.")
            .with_details(value.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
