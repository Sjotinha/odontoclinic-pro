//! Resolução de caminhos portáteis. Tudo fica ao lado do executável:
//! `OdontoClinicPro.exe`, `data/`, `logs/` e `runtime/` na mesma pasta raiz.

use odontoclinic_shared::error::{AppError, AppResult};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct PortablePaths {
    root: PathBuf,
    pub data_dir: PathBuf,
    pub assets_dir: PathBuf,
    /// Logos e artes de marca (`data/assets/branding/`), incluídos no backup v2.
    pub branding_dir: PathBuf,
    pub documents_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub db_file: PathBuf,
    pub vault_file: PathBuf,
    pub settings_file: PathBuf,
    pub lock_file: PathBuf,
    pub fixed_runtime_dir: PathBuf,
}

impl PortablePaths {
    /// Monta a estrutura a partir do diretório raiz (pai do executável em produção).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let data_dir = root.join("data");
        let logs_dir = root.join("logs");
        let assets_dir = data_dir.join("assets");
        let branding_dir = assets_dir.join("branding");
        Self {
            data_dir: data_dir.clone(),
            branding_dir,
            assets_dir,
            documents_dir: data_dir.join("documents"),
            backups_dir: data_dir.join("backups"),
            db_file: data_dir.join("odontoclinic.db"),
            vault_file: data_dir.join("vault.json"),
            settings_file: data_dir.join("settings.json"),
            lock_file: data_dir.join(".instance.lock"),
            logs_dir,
            fixed_runtime_dir: root.join("runtime"),
            root,
        }
    }

    /// Resolve dinamicamente pelo executável atual (`std::env::current_exe().parent()`).
    /// Suporta caminhos com espaços/acentos e troca de letra do pendrive.
    pub fn from_current_exe() -> AppResult<Self> {
        let exe = std::env::current_exe().map_err(|e| AppError::io(format!("Não foi possível localizar o executável: {e}")))?;
        let dir = exe
            .parent()
            .ok_or_else(|| AppError::io("Executável sem diretório pai"))?
            .to_path_buf();
        let mut paths = Self::new(dir);
        // Em builds de desenvolvimento/teste é possível redirecionar os dados;
        // nunca é necessário no uso portátil normal.
        if let Some(override_dir) = std::env::var_os("ODONTOCLINIC_HOME") {
            if !override_dir.is_empty() {
                paths = Self::new(PathBuf::from(override_dir));
            }
        }
        Ok(paths)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Cria as pastas necessárias. Nunca falha por pasta já existente.
    pub fn ensure_dirs(&self) -> AppResult<()> {
        for dir in [
            &self.root,
            &self.data_dir,
            &self.assets_dir,
            &self.branding_dir,
            &self.documents_dir,
            &self.backups_dir,
            &self.logs_dir,
        ] {
            fs::create_dir_all(dir).map_err(|e| AppError::io(format!("Falha ao criar pasta '{}': {e}", dir.display())))?;
        }
        Ok(())
    }

    /// Mensagem legível sem o prefixo `\\?\` do Windows.
    pub fn display(&self, path: &Path) -> String {
        let raw = path.to_string_lossy();
        raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
    }

    pub fn root_display(&self) -> String {
        self.display(&self.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structure_is_relative_to_root() {
        let root = PathBuf::from(r"E:\Pendrive Clínica\OdontoClinicPro");
        let p = PortablePaths::new(&root);
        assert_eq!(p.db_file, root.join("data").join("odontoclinic.db"));
        assert_eq!(p.vault_file, root.join("data").join("vault.json"));
        assert_eq!(p.settings_file, root.join("data").join("settings.json"));
        assert_eq!(p.lock_file, root.join("data").join(".instance.lock"));
        assert_eq!(p.backups_dir, root.join("data").join("backups"));
        assert_eq!(p.logs_dir, root.join("logs"));
        assert_eq!(p.fixed_runtime_dir, root.join("runtime"));
    }

    #[test]
    fn ensure_dirs_creates_everything() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Pendrive Ação");
        let p = PortablePaths::new(&root);
        p.ensure_dirs().unwrap();
        assert!(p.data_dir.is_dir());
        assert!(p.assets_dir.is_dir());
        assert!(p.branding_dir.is_dir());
        assert_eq!(p.branding_dir, root.join("data").join("assets").join("branding"));
        assert!(p.documents_dir.is_dir());
        assert!(p.backups_dir.is_dir());
        assert!(p.logs_dir.is_dir());
    }
}
