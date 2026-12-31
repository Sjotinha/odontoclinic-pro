//! Formato de container de backup `.ocbackup`:
//!
//! ```text
//! v1: [0..8) magic "OCBKP1\0\0" | header_len u32 | header JSON | bytes do banco SQLCipher
//! v2: [0..8) magic "OCBKP2\0\0" | header_len u32 | header JSON | bytes do banco |
//!     bytes dos assets de `data/assets/branding/` na ordem de `manifest.assets`
//! ```
//!
//! O header JSON (UTF-8) contém `BackupManifest`. No formato v2 os logos/artes de marca
//! são embutidos com tamanho e SHA-256 por arquivo; a leitura de backups v1 continua
//! suportada. O container nunca contém a DEK em texto claro.

use odontoclinic_shared::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const BACKUP_MAGIC: &[u8; 8] = b"OCBKP1\0\0";
pub const BACKUP_MAGIC_V2: &[u8; 8] = b"OCBKP2\0\0";
pub const BACKUP_FORMAT: u32 = 1;
pub const BACKUP_FORMAT_V2: u32 = 2;
pub const BACKUP_EXTENSION: &str = "ocbackup";
const MAX_HEADER_LEN: u32 = 4 * 1024 * 1024;
const MAX_ASSET_SIZE: u64 = 8 * 1024 * 1024;
const MAX_ASSETS: usize = 512;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupAssetEntry {
    pub relative_path: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupManifest {
    pub format: u32,
    pub created_at: String,
    pub reason: String,
    pub app_version: String,
    pub db_sha256: String,
    pub db_size_bytes: u64,
    pub clinic_name: Option<String>,
    /// Assets de branding incluídos no backup v2 (vazio em backups v1).
    #[serde(default)]
    pub assets: Vec<BackupAssetEntry>,
}

pub struct BackupAsset<'a> {
    pub relative_path: &'a str,
    pub mime_type: &'a str,
    pub bytes: &'a [u8],
}

pub fn build_container(manifest: &BackupManifest, db_bytes: &[u8]) -> AppResult<Vec<u8>> {
    let header = serde_json::to_vec(manifest).map_err(|e| AppError::internal(format!("Falha ao serializar manifesto: {e}")))?;
    if header.len() as u32 > MAX_HEADER_LEN {
        return Err(AppError::internal("Manifesto de backup grande demais"));
    }
    let mut out = Vec::with_capacity(12 + header.len() + db_bytes.len());
    out.extend_from_slice(BACKUP_MAGIC);
    out.extend_from_slice(&(header.len() as u32).to_le_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(db_bytes);
    Ok(out)
}

/// Container v2: banco + arquivos de `data/assets/branding/` com checksums no manifesto.
pub fn build_container_v2(
    manifest: &BackupManifest,
    db_bytes: &[u8],
    assets: &[BackupAsset<'_>],
) -> AppResult<Vec<u8>> {
    if manifest.format != BACKUP_FORMAT_V2 {
        return Err(AppError::internal("Manifesto v2 deve usar format = 2"));
    }
    let header = serde_json::to_vec(manifest).map_err(|e| AppError::internal(format!("Falha ao serializar manifesto: {e}")))?;
    if header.len() as u32 > MAX_HEADER_LEN {
        return Err(AppError::internal("Manifesto de backup grande demais"));
    }
    let mut out = Vec::with_capacity(12 + header.len() + db_bytes.len());
    out.extend_from_slice(BACKUP_MAGIC_V2);
    out.extend_from_slice(&(header.len() as u32).to_le_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(db_bytes);
    for asset in assets {
        out.extend_from_slice(asset.bytes);
    }
    Ok(out)
}

struct ParsedContainer<'a> {
    manifest: BackupManifest,
    db_bytes: &'a [u8],
    assets: Vec<(String, &'a [u8])>,
}

fn parse_internal(bytes: &[u8]) -> AppResult<ParsedContainer<'_>> {
    if bytes.len() < 12 || (&bytes[0..8] != BACKUP_MAGIC && &bytes[0..8] != BACKUP_MAGIC_V2) {
        return Err(AppError::backup_invalid("Arquivo não é um backup válido do OdontoClinic Pro"));
    }
    let is_v2 = &bytes[0..8] == BACKUP_MAGIC_V2;
    let header_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    if header_len == 0 || header_len > MAX_HEADER_LEN as usize || bytes.len() < 12 + header_len {
        return Err(AppError::backup_invalid("Cabeçalho de backup inválido"));
    }
    let manifest: BackupManifest = serde_json::from_slice(&bytes[12..12 + header_len])
        .map_err(|_| AppError::backup_invalid("Manifesto de backup inválido"))?;
    if is_v2 {
        if manifest.format != BACKUP_FORMAT_V2 {
            return Err(AppError::backup_invalid("Versão de backup não suportada"));
        }
    } else if manifest.format != BACKUP_FORMAT {
        return Err(AppError::backup_invalid("Versão de backup não suportada"));
    }
    let db_start = 12 + header_len;
    let db_end = db_start
        .checked_add(manifest.db_size_bytes as usize)
        .ok_or_else(|| AppError::backup_invalid("Tamanho do banco no backup inválido"))?;
    if bytes.len() < db_end {
        return Err(AppError::backup_invalid("Tamanho do banco no backup não confere com o manifesto"));
    }
    let db_bytes = &bytes[db_start..db_end];
    if sha256_hex(db_bytes) != manifest.db_sha256 {
        return Err(AppError::backup_invalid("Backup corrompido: checksum SHA-256 não confere"));
    }
    let mut assets: Vec<(String, &[u8])> = Vec::new();
    if is_v2 {
        if manifest.assets.len() > MAX_ASSETS {
            return Err(AppError::backup_invalid("Backup com quantidade excessiva de assets"));
        }
        let mut cursor = db_end;
        for entry in &manifest.assets {
            validate_asset_entry(entry)?;
            let end = cursor
                .checked_add(entry.size_bytes as usize)
                .ok_or_else(|| AppError::backup_invalid("Asset de backup inválido"))?;
            if bytes.len() < end {
                return Err(AppError::backup_invalid("Backup truncado: asset de branding ausente"));
            }
            let content = &bytes[cursor..end];
            if sha256_hex(content) != entry.sha256 {
                return Err(AppError::backup_invalid(
                    "Backup corrompido: checksum de asset de branding não confere",
                ));
            }
            assets.push((entry.relative_path.clone(), content));
            cursor = end;
        }
        if cursor != bytes.len() {
            return Err(AppError::backup_invalid("Backup contém dados excedentes não declarados"));
        }
    } else if db_end != bytes.len() {
        return Err(AppError::backup_invalid("Backup contém dados excedentes não declarados"));
    }
    Ok(ParsedContainer {
        manifest,
        db_bytes,
        assets,
    })
}

fn validate_asset_entry(entry: &BackupAssetEntry) -> AppResult<()> {
    if entry.relative_path.is_empty()
        || entry.relative_path.len() > 120
        || entry.relative_path.contains('/')
        || entry.relative_path.contains('\\')
        || entry.relative_path.contains(':')
        || entry.relative_path.contains("..")
        || !entry
            .relative_path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(AppError::backup_invalid("Caminho de asset de branding inválido no backup"));
    }
    if entry.size_bytes == 0 || entry.size_bytes > MAX_ASSET_SIZE {
        return Err(AppError::backup_invalid("Tamanho de asset de branding inválido no backup"));
    }
    if !matches!(
        entry.mime_type.as_str(),
        "image/png" | "image/jpeg" | "image/webp" | "image/svg+xml"
    ) {
        return Err(AppError::backup_invalid("Tipo de asset de branding inválido no backup"));
    }
    Ok(())
}

/// Lê o manifesto e os bytes do banco (v1 ou v2). Assets são ignorados aqui; use
/// `parse_container_with_assets` para restaurá-los.
pub fn parse_container(bytes: &[u8]) -> AppResult<(BackupManifest, &[u8])> {
    let parsed = parse_internal(bytes)?;
    Ok((parsed.manifest, parsed.db_bytes))
}

/// Conteúdo decodificado de um backup: manifesto, banco e assets `(caminho, bytes)`.
pub type ParsedBackupWithAssets<'a> = (BackupManifest, &'a [u8], Vec<(String, Vec<u8>)>);

/// Lê o manifesto, o banco e os assets de branding (vazio em backups v1).
pub fn parse_container_with_assets(bytes: &[u8]) -> AppResult<ParsedBackupWithAssets<'_>> {
    let parsed = parse_internal(bytes)?;
    let assets = parsed
        .assets
        .into_iter()
        .map(|(path, content)| (path, content.to_vec()))
        .collect();
    Ok((parsed.manifest, parsed.db_bytes, assets))
}

/// Lê apenas o manifesto (sem carregar o banco inteiro na memória).
pub fn read_manifest_from_file(path: &Path) -> AppResult<BackupManifest> {
    let mut file = File::open(path).map_err(|e| AppError::backup_invalid(format!("Não foi possível abrir o backup: {e}")))?;
    let mut prefix = [0u8; 12];
    file.read_exact(&mut prefix)
        .map_err(|_| AppError::backup_invalid("Arquivo de backup truncado"))?;
    let is_v2 = &prefix[0..8] == BACKUP_MAGIC_V2;
    if &prefix[0..8] != BACKUP_MAGIC && !is_v2 {
        return Err(AppError::backup_invalid("Arquivo não é um backup válido do OdontoClinic Pro"));
    }
    let header_len = u32::from_le_bytes([prefix[8], prefix[9], prefix[10], prefix[11]]) as usize;
    if header_len == 0 || header_len > MAX_HEADER_LEN as usize {
        return Err(AppError::backup_invalid("Cabeçalho de backup inválido"));
    }
    let mut header = vec![0u8; header_len];
    file.read_exact(&mut header)
        .map_err(|_| AppError::backup_invalid("Cabeçalho de backup truncado"))?;
    let manifest: BackupManifest = serde_json::from_slice(&header)
        .map_err(|_| AppError::backup_invalid("Manifesto de backup inválido"))?;
    if is_v2 && manifest.format != BACKUP_FORMAT_V2 {
        return Err(AppError::backup_invalid("Versão de backup não suportada"));
    }
    if !is_v2 && manifest.format != BACKUP_FORMAT {
        return Err(AppError::backup_invalid("Versão de backup não suportada"));
    }
    Ok(manifest)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (BackupManifest, Vec<u8>) {
        let db = b"conteudo criptografado simulado".to_vec();
        let manifest = BackupManifest {
            format: BACKUP_FORMAT,
            created_at: "2026-12-30T12:00:00Z".into(),
            reason: "manual".into(),
            app_version: "0.1.0".into(),
            db_sha256: sha256_hex(&db),
            db_size_bytes: db.len() as u64,
            clinic_name: Some("Clínica Teste".into()),
            assets: Vec::new(),
        };
        (manifest, db)
    }

    #[test]
    fn roundtrip_container() {
        let (manifest, db) = sample();
        let bytes = build_container(&manifest, &db).unwrap();
        let (parsed, parsed_db) = parse_container(&bytes).unwrap();
        assert_eq!(parsed, manifest);
        assert_eq!(parsed_db, &db[..]);
    }

    #[test]
    fn roundtrip_container_v2_with_branding_assets() {
        let (mut manifest, db) = sample();
        let logo = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><circle cx=\"5\" cy=\"5\" r=\"4\"/></svg>";
        manifest.format = BACKUP_FORMAT_V2;
        manifest.assets.push(BackupAssetEntry {
            relative_path: "0f7f3f36-0000-4000-8000-000000000001.svg".into(),
            mime_type: "image/svg+xml".into(),
            size_bytes: logo.len() as u64,
            sha256: sha256_hex(logo),
        });
        let bytes = build_container_v2(
            &manifest,
            &db,
            &[BackupAsset {
                relative_path: "0f7f3f36-0000-4000-8000-000000000001.svg",
                mime_type: "image/svg+xml",
                bytes: logo,
            }],
        )
        .unwrap();
        let (parsed, parsed_db, assets) = parse_container_with_assets(&bytes).unwrap();
        assert_eq!(parsed, manifest);
        assert_eq!(parsed_db, &db[..]);
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].0, manifest.assets[0].relative_path);
        assert_eq!(assets[0].1, logo);
        // Corrupção de asset é rejeitada.
        let mut bad = bytes.clone();
        let last = bad.len() - 1;
        bad[last] ^= 0xFF;
        assert!(parse_container_with_assets(&bad).is_err());
    }

    #[test]
    fn rejects_tampered_or_truncated_container() {
        let (manifest, db) = sample();
        let mut bytes = build_container(&manifest, &db).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        assert_eq!(parse_container(&bytes).unwrap_err().code, odontoclinic_shared::error::codes::BACKUP_INVALID);
        let bytes = build_container(&manifest, &db).unwrap();
        assert!(parse_container(&bytes[..bytes.len() - 1]).is_err());
        assert!(parse_container(b"nao-e-backup").is_err());
        let (mut manifest2, db2) = sample();
        manifest2.format = 99;
        let bytes = build_container(&manifest2, &db2).unwrap();
        assert!(parse_container(&bytes).is_err());
    }

    #[test]
    fn reads_manifest_without_db() {
        let (manifest, db) = sample();
        let bytes = build_container(&manifest, &db).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("b.ocbackup");
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(read_manifest_from_file(&path).unwrap(), manifest);
    }
}
