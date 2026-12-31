//! Camada de domínio do OdontoClinic Pro.
//!
//! Zero dependência de Tauri, SQLite ou sistema operacional: apenas regras,
//! value objects, entidades, permissões e portas (traits).

pub mod audit;
pub mod cfo;
pub mod cpf;
pub mod entities;
pub mod money;
pub mod phone;
pub mod ports;
pub mod role;
pub mod tooth;
