//! Arquivo `vault.json`: metadados públicos + slots que embrulham a DEK.
//! O cofre nunca contém a DEK em texto claro, senhas ou código de recuperação.

use super::crypto::{
    derive_kek, normalize_recovery_code, wrap_key, unwrap_key, KdfParams, SecretKey, NONCE_LEN, SALT_LEN,
};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::{DateTime, Utc};
use odontoclinic_domain::role::Role;
use odontoclinic_shared::dto::VaultUserDto;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::time::to_iso_utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VAULT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SlotKind {
    Password,
    Recovery,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultSlot {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub kind: SlotKind,
    pub kdf: KdfParams,
    pub salt_b64: String,
    pub nonce_b64: String,
    pub wrapped_dek_b64: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultFile {
    pub version: u32,
    #[serde(default)]
    pub clinic_name: Option<String>,
    pub slots: Vec<VaultSlot>,
}

impl VaultFile {
    pub fn parse(json: &str) -> AppResult<Self> {
        let vault: VaultFile = serde_json::from_str(json)
            .map_err(|_| AppError::vault_corrupt("Arquivo de cofre corrompido ou em formato inválido"))?;
        if vault.version != VAULT_VERSION {
            return Err(AppError::vault_corrupt(format!(
                "Versão de cofre não suportada: {}",
                vault.version
            )));
        }
        for slot in &vault.slots {
            slot.kdf.validate()?;
            decode_fixed::<SALT_LEN>(&slot.salt_b64)?;
            decode_fixed::<NONCE_LEN>(&slot.nonce_b64)?;
            B64.decode(&slot.wrapped_dek_b64)
                .map_err(|_| AppError::vault_corrupt("Slot do cofre com conteúdo inválido"))?;
        }
        Ok(vault)
    }

    pub fn to_json_pretty(&self) -> AppResult<String> {
        serde_json::to_string_pretty(self).map_err(|e| AppError::internal(format!("Falha ao serializar cofre: {e}")))
    }

    /// Lista pública de usuários (apenas slots de senha, um por usuário).
    pub fn users(&self) -> Vec<VaultUserDto> {
        let mut users: Vec<VaultUserDto> = Vec::new();
        for slot in self.slots.iter().filter(|s| s.kind == SlotKind::Password) {
            if users.iter().any(|u| u.user_id == slot.user_id.to_string()) {
                continue;
            }
            users.push(VaultUserDto {
                user_id: slot.user_id.to_string(),
                username: slot.username.clone(),
                display_name: slot.display_name.clone(),
                role: slot.role.as_str().to_string(),
            });
        }
        users.sort_by_key(|u| u.display_name.to_lowercase());
        users
    }

    pub fn password_slot_by_username(&self, username: &str) -> Option<&VaultSlot> {
        let target = username.trim().to_lowercase();
        self.slots
            .iter()
            .find(|s| s.kind == SlotKind::Password && s.username.eq_ignore_ascii_case(&target))
    }

    pub fn password_slot_for_user(&self, user_id: Uuid) -> Option<&VaultSlot> {
        self.slots.iter().find(|s| s.kind == SlotKind::Password && s.user_id == user_id)
    }

    /// Recupera o usuário associado ao primeiro slot de recuperação cujo código abre a DEK.
    pub fn find_recovery_user(&self, normalized_code: &str) -> AppResult<Option<(Uuid, SecretKey)>> {
        for slot in self.slots.iter().filter(|s| s.kind == SlotKind::Recovery) {
            if let Ok(dek) = unwrap_slot(slot, normalized_code) {
                return Ok(Some((slot.user_id, dek)));
            }
        }
        Ok(None)
    }

    pub fn upsert_password_slot(&mut self, slot: VaultSlot) {
        self.slots.retain(|s| !(s.kind == SlotKind::Password && s.user_id == slot.user_id));
        self.slots.push(slot);
    }

    pub fn set_recovery_slot(&mut self, slot: VaultSlot) {
        self.slots.retain(|s| !(s.kind == SlotKind::Recovery && s.user_id == slot.user_id));
        self.slots.push(slot);
    }

    /// Remove o slot de senha de um usuário (usado ao desativar a conta: o login deixa de aceitá-lo).
    pub fn remove_password_slot(&mut self, user_id: Uuid) -> bool {
        let before = self.slots.len();
        self.slots.retain(|s| !(s.kind == SlotKind::Password && s.user_id == user_id));
        before != self.slots.len()
    }

    pub fn update_user_metadata(&mut self, user_id: Uuid, username: &str, display_name: &str, role: Role) -> usize {
        let mut changed = 0;
        for slot in self.slots.iter_mut().filter(|s| s.user_id == user_id) {
            slot.username = username.to_string();
            slot.display_name = display_name.to_string();
            slot.role = role;
            changed += 1;
        }
        changed
    }
}

fn decode_fixed<const N: usize>(b64: &str) -> AppResult<[u8; N]> {
    let bytes = B64
        .decode(b64)
        .map_err(|_| AppError::vault_corrupt("Conteúdo binário inválido no cofre"))?;
    if bytes.len() != N {
        return Err(AppError::vault_corrupt("Tamanho inválido de campo binário no cofre"));
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Embrulha a DEK para um segredo (senha ou código de recuperação já normalizado).
// Os metadados do dono do slot são explícitos para deixar clara a origem de cada campo no cofre.
#[allow(clippy::too_many_arguments)]
pub fn create_slot(
    kind: SlotKind,
    user_id: Uuid,
    username: &str,
    display_name: &str,
    role: Role,
    secret: &str,
    dek: &SecretKey,
    kdf: &KdfParams,
    now: DateTime<Utc>,
) -> AppResult<VaultSlot> {
    kdf.validate()?;
    let salt = super::crypto::random_bytes::<SALT_LEN>()?;
    let kek = derive_kek(secret, &salt, kdf)?;
    let wrapped = wrap_key(dek, &kek)?;
    Ok(VaultSlot {
        user_id,
        username: username.to_string(),
        display_name: display_name.to_string(),
        role,
        kind,
        kdf: *kdf,
        salt_b64: B64.encode(salt),
        nonce_b64: B64.encode(wrapped.nonce),
        wrapped_dek_b64: B64.encode(wrapped.ciphertext),
        created_at: to_iso_utc(now),
    })
}

/// Desembrulha a DEK de um slot usando a senha (ou código normalizado).
pub fn unwrap_slot(slot: &VaultSlot, secret: &str) -> AppResult<SecretKey> {
    slot.kdf.validate()?;
    let salt = decode_fixed::<SALT_LEN>(&slot.salt_b64)?;
    let nonce = decode_fixed::<NONCE_LEN>(&slot.nonce_b64)?;
    let wrapped = B64
        .decode(&slot.wrapped_dek_b64)
        .map_err(|_| AppError::vault_corrupt("Slot do cofre com conteúdo inválido"))?;
    let kek = derive_kek(secret, &salt, &slot.kdf)?;
    unwrap_key(&wrapped, &nonce, &kek)
}

#[allow(clippy::too_many_arguments)]
pub fn create_password_slot(
    user_id: Uuid,
    username: &str,
    display_name: &str,
    role: Role,
    password: &str,
    dek: &SecretKey,
    kdf: &KdfParams,
    now: DateTime<Utc>,
) -> AppResult<VaultSlot> {
    create_slot(SlotKind::Password, user_id, username, display_name, role, password, dek, kdf, now)
}

#[allow(clippy::too_many_arguments)]
pub fn create_recovery_slot(
    user_id: Uuid,
    username: &str,
    display_name: &str,
    role: Role,
    recovery_code: &str,
    dek: &SecretKey,
    kdf: &KdfParams,
    now: DateTime<Utc>,
) -> AppResult<VaultSlot> {
    let normalized = normalize_recovery_code(recovery_code)?;
    create_slot(SlotKind::Recovery, user_id, username, display_name, role, &normalized, dek, kdf, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security::crypto::{generate_dek, generate_recovery_code};

    fn sample_vault() -> (VaultFile, SecretKey, String) {
        let now = Utc::now();
        let dek = generate_dek().unwrap();
        let user_id = Uuid::new_v4();
        let code = generate_recovery_code().unwrap();
        let pw = create_password_slot(
            user_id,
            "admin",
            "Administrador",
            Role::Administrador,
            "SenhaForte123",
            &dek,
            &KdfParams::TESTING,
            now,
        )
        .unwrap();
        let rec = create_recovery_slot(
            user_id,
            "admin",
            "Administrador",
            Role::Administrador,
            &code,
            &dek,
            &KdfParams::TESTING,
            now,
        )
        .unwrap();
        (
            VaultFile { version: VAULT_VERSION, clinic_name: Some("Clínica Teste".into()), slots: vec![pw, rec] },
            dek,
            code,
        )
    }

    #[test]
    fn vault_roundtrip_and_lookup() {
        let (vault, dek, _code) = sample_vault();
        let json = vault.to_json_pretty().unwrap();
        assert!(!json.contains(&hex::encode(*dek)));
        let parsed = VaultFile::parse(&json).unwrap();
        assert_eq!(parsed.users().len(), 1);
        let slot = parsed.password_slot_by_username("ADMIN").unwrap();
        let unwrapped = unwrap_slot(slot, "SenhaForte123").unwrap();
        assert_eq!(*unwrapped, *dek);
        assert!(unwrap_slot(slot, "Errada123").is_err());
    }

    #[test]
    fn recovery_slot_finds_user_by_code() {
        let (vault, dek, code) = sample_vault();
        let normalized = normalize_recovery_code(&code).unwrap();
        let (uid, recovered) = vault.find_recovery_user(&normalized).unwrap().unwrap();
        assert_eq!(uid, vault.users()[0].user_id.parse::<Uuid>().unwrap());
        assert_eq!(*recovered, *dek);
        assert!(vault.find_recovery_user(&"0".repeat(40)).unwrap().is_none());
    }

    #[test]
    fn rejects_corrupt_vault() {
        assert!(VaultFile::parse("{}").is_err());
        assert!(VaultFile::parse("not json").is_err());
        let (mut vault, _dek, _code) = sample_vault();
        vault.version = 99;
        assert!(VaultFile::parse(&vault.to_json_pretty().unwrap()).is_err());
        let mut vault = sample_vault().0;
        vault.slots[0].wrapped_dek_b64 = "!!!".into();
        assert!(VaultFile::parse(&vault.to_json_pretty().unwrap()).is_err());
        let mut vault = sample_vault().0;
        vault.slots[0].kdf.memory_kib = 9_999_999;
        assert!(VaultFile::parse(&vault.to_json_pretty().unwrap()).is_err());
    }

    #[test]
    fn upsert_replaces_old_slots() {
        let (mut vault, _dek, _code) = sample_vault();
        let uid = vault.slots[0].user_id;
        let new_slot = create_password_slot(
            uid,
            "admin",
            "Administrador",
            Role::Administrador,
            "NovaSenha123",
            &generate_dek().unwrap(),
            &KdfParams::TESTING,
            Utc::now(),
        )
        .unwrap();
        vault.upsert_password_slot(new_slot);
        assert_eq!(vault.slots.iter().filter(|s| s.kind == SlotKind::Password).count(), 1);
        assert_eq!(vault.slots.iter().filter(|s| s.kind == SlotKind::Recovery).count(), 1);
    }
}
