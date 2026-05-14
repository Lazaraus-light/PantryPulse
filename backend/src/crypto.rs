use base64::{engine::general_purpose::STANDARD, Engine as _};
use chacha20poly1305::{
    aead::{Aead, AeadCore, OsRng, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use hmac::{Hmac, Mac};
use serde::{de::DeserializeOwned, Serialize};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

const CIPHERTEXT_PREFIX: &[u8] = b"PPENC1";
const XCHACHA20_NONCE_LEN: usize = 24;

#[derive(Clone)]
pub struct Crypto {
    key: [u8; 32],
}

impl Crypto {
    pub fn from_base64_key(encoded: &str) -> Result<Self, CryptoError> {
        let key = STANDARD
            .decode(encoded.trim())
            .map_err(|_| CryptoError::InvalidKey)?;
        let key: [u8; 32] = key.try_into().map_err(|_| CryptoError::InvalidKey)?;
        Ok(Self { key })
    }

    pub fn encrypt_json<T>(&self, context: &str, value: &T) -> Result<Vec<u8>, CryptoError>
    where
        T: Serialize,
    {
        let plaintext = serde_json::to_vec(value).map_err(|_| CryptoError::Serialization)?;
        self.encrypt_bytes(context, &plaintext)
    }

    pub fn decrypt_json<T>(&self, context: &str, ciphertext: &[u8]) -> Result<T, CryptoError>
    where
        T: DeserializeOwned,
    {
        let plaintext = self.decrypt_bytes(context, ciphertext)?;
        serde_json::from_slice(&plaintext).map_err(|_| CryptoError::Serialization)
    }

    pub fn blind_index(&self, context: &str, value: &str) -> Result<String, CryptoError> {
        let normalized = normalize_index_value(value);
        let mut mac =
            <HmacSha256 as Mac>::new_from_slice(&self.key).map_err(|_| CryptoError::InvalidKey)?;
        mac.update(b"pantrypulse-blind-index-v1");
        mac.update(context.as_bytes());
        mac.update(&[0]);
        mac.update(normalized.as_bytes());
        Ok(hex::encode(mac.finalize().into_bytes()))
    }

    fn encrypt_bytes(&self, context: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let cipher =
            XChaCha20Poly1305::new_from_slice(&self.key).map_err(|_| CryptoError::InvalidKey)?;
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let encrypted = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad: context.as_bytes(),
                },
            )
            .map_err(|_| CryptoError::Encrypt)?;

        let mut output =
            Vec::with_capacity(CIPHERTEXT_PREFIX.len() + XCHACHA20_NONCE_LEN + encrypted.len());
        output.extend_from_slice(CIPHERTEXT_PREFIX);
        output.extend_from_slice(&nonce);
        output.extend_from_slice(&encrypted);
        Ok(output)
    }

    fn decrypt_bytes(&self, context: &str, ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if ciphertext.len() <= CIPHERTEXT_PREFIX.len() + XCHACHA20_NONCE_LEN {
            return Err(CryptoError::InvalidCiphertext);
        }

        let (prefix, rest) = ciphertext.split_at(CIPHERTEXT_PREFIX.len());
        if prefix != CIPHERTEXT_PREFIX {
            return Err(CryptoError::InvalidCiphertext);
        }

        let (nonce_bytes, encrypted) = rest.split_at(XCHACHA20_NONCE_LEN);
        let nonce = XNonce::from_slice(nonce_bytes);
        let cipher =
            XChaCha20Poly1305::new_from_slice(&self.key).map_err(|_| CryptoError::InvalidKey)?;
        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: encrypted,
                    aad: context.as_bytes(),
                },
            )
            .map_err(|_| CryptoError::Decrypt)
    }
}

fn normalize_index_value(value: &str) -> String {
    value.trim().to_lowercase()
}

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("DATA_ENCRYPTION_KEY must be base64-encoded 32 bytes")]
    InvalidKey,
    #[error("failed to serialize encrypted payload")]
    Serialization,
    #[error("failed to encrypt payload")]
    Encrypt,
    #[error("stored ciphertext is invalid")]
    InvalidCiphertext,
    #[error("failed to decrypt payload")]
    Decrypt,
}
