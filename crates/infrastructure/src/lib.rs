//! Infraestrutura: SQLCipher, sistema de arquivos portátil, lock de instância,
//! backup/restauração, logs rotativos e integração com o Windows.

pub mod backup;
pub mod db;
pub mod lock;
pub mod logging;
pub mod paths;
pub mod storage;
pub mod storage_agenda;
pub mod storage_branding;
pub mod storage_cadastros;
pub mod storage_cfo;
pub mod storage_clinico;
pub mod storage_documents;
pub mod storage_finance;
pub mod storage_inventory;
pub mod storage_medications;
pub mod system;

pub use paths::PortablePaths;
pub use storage::SqliteStorage;
