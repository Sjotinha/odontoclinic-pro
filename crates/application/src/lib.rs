//! Camada de aplicação: casos de uso, RBAC, sessão, auditoria e criptografia de envelope.

pub mod agenda;
pub mod anamnesis;
pub mod budget_pdf;
pub mod budgets;
pub mod cadastros;
pub mod cfo;
pub mod cfo_pdf;
mod clinico_util;
pub mod core;
pub mod document_art;
pub mod documents;
pub mod evolutions;
pub mod finance;
pub mod inventory;
pub mod logo;
pub mod medications;
pub mod odontogram;
pub mod odontogram_art;
pub mod pdf;
pub mod ports;
pub mod security;

pub use core::AppCore;
