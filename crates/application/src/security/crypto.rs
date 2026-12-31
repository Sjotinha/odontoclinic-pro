//! Criptografia de envelope: Argon2id (KEK) + XChaCha20-Poly1305 (wrap da DEK) + SHA-256.
//! Nenhuma senha, chave ou dado de saúde deve ser registrado em log.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use odontoclinic_shared::error::{AppError, AppResult};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 24;
pub const MIN_KDF_MEMORY_KIB: u32 = 8;
pub const MAX_KDF_MEMORY_KIB: u32 = 1_048_576;

/// Chave simétrica de 256 bits; zerada da memória ao ser descartada.
pub type SecretKey = Zeroizing<[u8; KEY_LEN]>;

/// Parâmetros do Argon2id gravados por slot no cofre (permitem calibrar sem quebrar slots antigos).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl KdfParams {
    /// Parâmetros de produção (64 MiB, 3 iterações, 1 lane) — acima do mínimo OWASP para Argon2id.
    pub const PRODUCTION: KdfParams = KdfParams { memory_kib: 65_536, iterations: 3, parallelism: 1 };

    /// Parâmetros leves usados APENAS em testes automatizados.
    pub const TESTING: KdfParams = KdfParams { memory_kib: 1_024, iterations: 1, parallelism: 1 };

    /// Valida limites para impedir DoS por cofre adulterado (memória/iterações absurdas).
    pub fn validate(&self) -> AppResult<()> {
        if self.memory_kib < MIN_KDF_MEMORY_KIB || self.memory_kib > MAX_KDF_MEMORY_KIB {
            return Err(AppError::vault_corrupt("Parâmetros de KDF fora dos limites permitidos"));
        }
        if self.iterations == 0 || self.iterations > 32 {
            return Err(AppError::vault_corrupt("Iterações de KDF fora dos limites permitidos"));
        }
        if self.parallelism == 0 || self.parallelism > 8 {
            return Err(AppError::vault_corrupt("Paralelismo de KDF fora dos limites permitidos"));
        }
        Ok(())
    }
}

/// Gera bytes aleatórios com CSPRNG do sistema operacional.
pub fn random_bytes<const N: usize>() -> AppResult<[u8; N]> {
    let mut out = [0u8; N];
    OsRng
        .try_fill_bytes(&mut out)
        .map_err(|_| AppError::crypto("Falha ao obter aleatoriedade segura do sistema"))?;
    Ok(out)
}

/// Gera uma DEK aleatória de 256 bits.
pub fn generate_dek() -> AppResult<SecretKey> {
    Ok(Zeroizing::new(random_bytes::<KEY_LEN>()?))
}

fn build_argon2(params: &KdfParams) -> AppResult<Argon2<'static>> {
    params.validate()?;
    let p = Params::new(params.memory_kib, params.iterations, params.parallelism, Some(KEY_LEN))
        .map_err(|_| AppError::crypto("Parâmetros Argon2id inválidos"))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, p))
}

/// Deriva a KEK a partir da senha (ou código de recuperação normalizado) e salt do slot.
pub fn derive_kek(secret: &str, salt: &[u8], params: &KdfParams) -> AppResult<SecretKey> {
    if salt.len() != SALT_LEN {
        return Err(AppError::vault_corrupt("Salt do cofre com tamanho inválido"));
    }
    let argon2 = build_argon2(params)?;
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    argon2
        .hash_password_into(secret.as_bytes(), salt, out.as_mut())
        .map_err(|_| AppError::crypto("Falha ao derivar chave"))?;
    Ok(out)
}

/// Resultado do embrulho (wrap) de uma chave: nonce + ciphertext com tag de autenticação.
#[derive(Debug, Clone)]
pub struct WrappedKey {
    pub nonce: [u8; NONCE_LEN],
    pub ciphertext: Vec<u8>,
}

/// Embrulha a DEK com a KEK usando XChaCha20-Poly1305.
pub fn wrap_key(dek: &[u8; KEY_LEN], kek: &[u8; KEY_LEN]) -> AppResult<WrappedKey> {
    let cipher = XChaCha20Poly1305::new_from_slice(kek)
        .map_err(|_| AppError::crypto("Chave de embrulho inválida"))?;
    let nonce = random_bytes::<NONCE_LEN>()?;
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce), dek.as_ref())
        .map_err(|_| AppError::crypto("Falha ao embrulhar a chave"))?;
    Ok(WrappedKey { nonce, ciphertext })
}

/// Desembrulha a DEK. Falha (erro de autenticação) se a KEK estiver errada ou o cofre adulterado.
pub fn unwrap_key(wrapped: &[u8], nonce: &[u8; NONCE_LEN], kek: &[u8; KEY_LEN]) -> AppResult<SecretKey> {
    let cipher = XChaCha20Poly1305::new_from_slice(kek)
        .map_err(|_| AppError::crypto("Chave de embrulho inválida"))?;
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(XNonce::from_slice(nonce), wrapped)
            .map_err(|_| AppError::invalid_credentials("Credenciais inválidas"))?,
    );
    if plaintext.len() != KEY_LEN {
        return Err(AppError::vault_corrupt("Chave mestra com tamanho inválido"));
    }
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    key.copy_from_slice(&plaintext);
    Ok(key)
}

/// Gera o hash Argon2id da senha no formato PHC (`$argon2id$...`).
pub fn hash_password(password: &str, params: &KdfParams) -> AppResult<String> {
    let argon2 = build_argon2(params)?;
    let salt = SaltString::generate(&mut OsRng);
    let phc = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|_| AppError::crypto("Falha ao gerar hash da senha"))?;
    Ok(phc.to_string())
}

/// Verifica a senha contra um hash PHC Argon2id. Retorna `false` para senha errada/hash inválido.
pub fn verify_password(password: &str, phc: &str) -> bool {
    match PasswordHash::new(phc) {
        Ok(parsed) => Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}

/// Gera um código de recuperação de 160 bits (20 bytes) em 10 grupos de 4 hexadecimais.
/// Exibido uma única vez ao usuário; nunca armazenado em texto claro.
pub fn generate_recovery_code() -> AppResult<String> {
    let bytes = random_bytes::<20>()?;
    let hex = hex::encode_upper(bytes);
    Ok(hex
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("-"))
}

/// Normaliza o código digitado (remove separadores, valida 40 hex) para a forma usada no KDF.
pub fn normalize_recovery_code(input: &str) -> AppResult<String> {
    let clean: String = input.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    if clean.len() != 40 || !clean.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::invalid_credentials("Código de recuperação inválido"));
    }
    Ok(clean)
}

/// Reagrupa um código normalizado para exibição (XXXX-XXXX-...).
pub fn format_recovery_code(normalized_hex: &str) -> String {
    normalized_hex
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or("").to_ascii_uppercase())
        .collect::<Vec<_>>()
        .join("-")
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_and_unwrap_roundtrip() {
        let dek = generate_dek().unwrap();
        let salt = random_bytes::<SALT_LEN>().unwrap();
        let kek = derive_kek("SenhaForte123", &salt, &KdfParams::TESTING).unwrap();
        let wrapped = wrap_key(&dek, &kek).unwrap();
        let unwrapped = unwrap_key(&wrapped.ciphertext, &wrapped.nonce, &kek).unwrap();
        assert_eq!(*dek, *unwrapped);
    }

    #[test]
    fn wrong_password_cannot_unwrap() {
        let dek = generate_dek().unwrap();
        let salt = random_bytes::<SALT_LEN>().unwrap();
        let kek = derive_kek("SenhaForte123", &salt, &KdfParams::TESTING).unwrap();
        let wrong = derive_kek("SenhaErrada123", &salt, &KdfParams::TESTING).unwrap();
        let wrapped = wrap_key(&dek, &kek).unwrap();
        let err = unwrap_key(&wrapped.ciphertext, &wrapped.nonce, &wrong).unwrap_err();
        assert_eq!(err.code, odontoclinic_shared::error::codes::INVALID_CREDENTIALS);
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let dek = generate_dek().unwrap();
        let kek = generate_dek().unwrap();
        let mut wrapped = wrap_key(&dek, &kek).unwrap();
        wrapped.ciphertext[0] ^= 0x01;
        assert!(unwrap_key(&wrapped.ciphertext, &wrapped.nonce, &kek).is_err());
    }

    #[test]
    fn password_hash_and_verify() {
        let phc = hash_password("Odonto2026", &KdfParams::TESTING).unwrap();
        assert!(phc.starts_with("$argon2id$"));
        assert!(verify_password("Odonto2026", &phc));
        assert!(!verify_password("Odonto2027", &phc));
        assert!(!verify_password("Odonto2026", "não-é-phc"));
    }

    #[test]
    fn recovery_code_format_and_normalization() {
        let code = generate_recovery_code().unwrap();
        assert_eq!(code.len(), 49); // 40 hex + 9 hífens
        let normalized = normalize_recovery_code(&code.replace('-', " ")).unwrap();
        assert_eq!(normalized.len(), 40);
        assert_eq!(format_recovery_code(&normalized), code);
        assert!(normalize_recovery_code("ABC").is_err());
        assert!(normalize_recovery_code(&"z".repeat(40)).is_err());
    }

    #[test]
    fn kdf_param_bounds() {
        assert!(KdfParams { memory_kib: 0, iterations: 1, parallelism: 1 }.validate().is_err());
        assert!(KdfParams { memory_kib: 1024, iterations: 0, parallelism: 1 }.validate().is_err());
        assert!(KdfParams { memory_kib: 1024, iterations: 1, parallelism: 9 }.validate().is_err());
        assert!(KdfParams { memory_kib: 2_000_000, iterations: 1, parallelism: 1 }.validate().is_err());
        assert!(KdfParams::PRODUCTION.validate().is_ok());
    }

    #[test]
    fn sha256_is_stable() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
