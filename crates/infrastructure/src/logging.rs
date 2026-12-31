//! Logs técnicos rotativos diários em `logs/app-YYYY-MM-DD.log`.
//! Regra LGPD: nunca registrar senhas, chaves, tokens ou dados de saúde/pacientes.

use chrono::Utc;
use odontoclinic_shared::error::{AppError, AppResult};
use parking_lot::Mutex;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
pub struct DailyFileWriter {
    inner: Arc<Inner>,
}

struct Inner {
    dir: PathBuf,
    state: Mutex<State>,
}

struct State {
    date: String,
    file: Option<File>,
}

impl DailyFileWriter {
    pub fn new(dir: &Path) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        Ok(Self {
            inner: Arc::new(Inner {
                dir: dir.to_path_buf(),
                state: Mutex::new(State { date: String::new(), file: None }),
            }),
        })
    }

    fn write_line(&self, buf: &[u8]) -> io::Result<()> {
        let date = Utc::now().format("%Y-%m-%d").to_string();
        let mut st = self.inner.state.lock();
        if st.date != date || st.file.is_none() {
            let path = self.inner.dir.join(format!("app-{date}.log"));
            let file = OpenOptions::new().create(true).append(true).open(&path)?;
            st.date = date;
            st.file = Some(file);
        }
        if let Some(file) = st.file.as_mut() {
            file.write_all(buf)?;
            file.flush()?;
        }
        Ok(())
    }
}

impl Write for DailyFileWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.write_line(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut st = self.inner.state.lock();
        if let Some(file) = st.file.as_mut() {
            file.flush()?;
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for DailyFileWriter {
    type Writer = DailyFileWriter;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Inicializa o tracing global gravando em arquivo diário. Idempotente.
pub fn init_logging(logs_dir: &Path) -> AppResult<()> {
    let writer = DailyFileWriter::new(logs_dir).map_err(|e| AppError::io(format!("Falha ao abrir diretório de logs: {e}")))?;
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("info,tauri=warn,tauri_runtime=warn,wry=warn,hyper=warn,reqwest=warn,tungstenite=warn")
    });
    let result = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .with_target(true)
        .with_level(true)
        .try_init();
    // Se já houver um subscriber global (ex.: testes), apenas seguimos.
    let _ = result;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_daily_log_file() {
        let tmp = tempfile::tempdir().unwrap();
        let mut w = DailyFileWriter::new(tmp.path()).unwrap();
        w.write_all(b"linha de teste\n").unwrap();
        let date = Utc::now().format("%Y-%m-%d").to_string();
        let file = tmp.path().join(format!("app-{date}.log"));
        assert!(file.is_file());
        let content = fs::read_to_string(&file).unwrap();
        assert!(content.contains("linha de teste"));
    }
}
