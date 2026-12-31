use odontoclinic_application::AppCore;
use odontoclinic_infrastructure::lock::InstanceLock;
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::Arc;

/// Estado gerenciado pelo Tauri: núcleo da aplicação + lock de instância única.
pub struct AppState {
    pub core: Arc<AppCore>,
    pub instance_lock: Mutex<Option<InstanceLock>>,
    pub runtime_root: PathBuf,
    pub webview2_fixed: bool,
}

impl AppState {
    /// Encerramento seguro e idempotente: backup opcional, auditoria de logout, fecha banco,
    /// descarta chaves e libera o lock de instância.
    pub fn shutdown(&self) {
        self.core.shutdown();
        let lock = self.instance_lock.lock().take();
        drop(lock);
    }
}
