use base64::{engine::general_purpose::STANDARD, Engine as _};
use chacha20poly1305::{
    aead::{Aead, Generate, Payload},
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
            <HmacSha256 as KeyInit>::new_from_slice(&self.key).map_err(|_| CryptoError::InvalidKey)?;
        mac.update(b"pantrypulse-blind-index-v1");
        mac.update(context.as_bytes());
        mac.update(&[0]);
        mac.update(normalized.as_bytes());
        Ok(hex::encode(mac.finalize().into_bytes()))
    }

    fn encrypt_bytes(&self, context: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let cipher =
            XChaCha20Poly1305::new_from_slice(&self.key).map_err(|_| CryptoError::InvalidKey)?;
        // 24 random bytes from the OS RNG, as before.
        let nonce = XNonce::generate();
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
        let nonce = XNonce::try_from(nonce_bytes).map_err(|_| CryptoError::InvalidCiphertext)?;
        let cipher =
            XChaCha20Poly1305::new_from_slice(&self.key).map_err(|_| CryptoError::InvalidKey)?;
        cipher
            .decrypt(
                &nonce,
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

#[cfg(test)]
mod tests {
    use super::*;

    // Produced by the pre-upgrade crates (chacha20poly1305 0.10, hmac 0.12) with
    // key [7; 32]. Existing databases hold values in exactly this format.
    const LEGACY_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
    const LEGACY_CIPHERTEXT_HEX: &str = "5050454e4331146169c297dae510fe5f53932cf4133cb00bb0bf1a49d5c92f9ea26fadd9c6a6cac474a986226de3af053269830d6696121a960c4c2166362dfe35cd7a766c3c2486873e5a39";
    const LEGACY_BLIND_INDEX: &str = "b7355dddd5957ef19fead8ae2e315b8d0d836299c00c1c37ac4de15d4e1d2254";

    #[test]
    fn decrypts_ciphertext_written_before_the_crypto_upgrade() {
        let crypto = Crypto::from_base64_key(LEGACY_KEY).unwrap();
        let ciphertext = hex::decode(LEGACY_CIPHERTEXT_HEX).unwrap();
        let value: serde_json::Value = crypto.decrypt_json("users.profile.v1", &ciphertext).unwrap();
        assert_eq!(value["email"], "legacy@example.com");
        assert!(crypto.decrypt_json::<serde_json::Value>("other.context", &ciphertext).is_err());
    }

    #[test]
    fn blind_index_matches_values_written_before_the_crypto_upgrade() {
        let crypto = Crypto::from_base64_key(LEGACY_KEY).unwrap();
        assert_eq!(crypto.blind_index("users.email.v1", " Legacy@Example.com ").unwrap(), LEGACY_BLIND_INDEX);
    }

    #[test]
    fn round_trips_with_unique_nonces() {
        let crypto = Crypto::from_base64_key(LEGACY_KEY).unwrap();
        let first = crypto.encrypt_json("ctx", &"value").unwrap();
        let second = crypto.encrypt_json("ctx", &"value").unwrap();
        assert_ne!(first, second);
        assert_eq!(&first[..CIPHERTEXT_PREFIX.len()], CIPHERTEXT_PREFIX);
        assert_eq!(first.len(), CIPHERTEXT_PREFIX.len() + XCHACHA20_NONCE_LEN + "\"value\"".len() + 16);
        assert_eq!(crypto.decrypt_json::<String>("ctx", &first).unwrap(), "value");
    }
}
