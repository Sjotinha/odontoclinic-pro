//! Portas (traits) do domínio. Implementações ficam na infraestrutura.

use chrono::{DateTime, Utc};

/// Fonte de tempo injetável (permite testes determinísticos e bloqueio por inatividade).
pub trait Clock: Send + Sync {
    fn now_utc(&self) -> DateTime<Utc>;
}

/// Relógio do sistema.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }
}
