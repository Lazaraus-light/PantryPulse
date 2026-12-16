//! Wrapping of data keys with the server's root key (`DATA_ENCRYPTION_KEY`).
//!
//! Everything here is derived from the root key with HKDF-SHA256, so there is
//! one secret to back up. A data key is wrapped with a key that combines three
//! independent inputs: an ML-KEM-1024 shared secret, an X25519 shared secret,
//! and a secret derived directly from the root key. The last one also
//! authenticates the wrapping, because the first two use public keys.
//!
//! The 256-bit root key and XChaCha20-Poly1305 are on their own considered safe
//! against quantum computers. ML-KEM-1024 (FIPS 203) is added on top.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use chacha20poly1305::{
    aead::{Aead, Generate, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use hkdf::Hkdf;
use ml_kem::{
    kem::{Decapsulate, Encapsulate},
    ml_kem_1024, Seed,
};
use sha2::Sha256;
use uuid::Uuid;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use crate::crypto::CryptoError;

/// 32 bytes of key material, wiped from memory when dropped.
pub type KeyBytes = Zeroizing<[u8; 32]>;

const WRAP_VERSION: u8 = 1;
const KEM_CIPHERTEXT_LEN: usize = 1568;
const X25519_LEN: usize = 32;
const NONCE_LEN: usize = 24;
const SEALED_KEY_LEN: usize = 32 + 16;
const WRAPPED_LEN: usize = 1 + KEM_CIPHERTEXT_LEN + X25519_LEN + NONCE_LEN + SEALED_KEY_LEN;

/// What a data key protects. Part of the authenticated data of the wrapped
/// key, so a key row can't be moved to another owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyScope {
    User(Uuid),
    Household(Uuid),
    /// Data that belongs to the server: foods shared with everyone, invitations.
    Instance,
    /// Key for the lookup values in `*_blind_index` columns.
    Index,
    /// A root key that encrypted data directly, before data keys existed.
    Legacy,
}

impl KeyScope {
    /// Household data uses the household's key; everything else in a table
    /// with a `visibility` column uses its owner's key.
    pub fn shared(owner: Uuid, visibility: &str, household_id: Option<Uuid>) -> Self {
        match household_id {
            Some(household_id) if visibility == "household" => Self::Household(household_id),
            _ => Self::User(owner),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::User(_) => "user",
            Self::Household(_) => "household",
            Self::Instance => "instance",
            Self::Index => "index",
            Self::Legacy => "legacy",
        }
    }

    pub fn user_id(&self) -> Option<Uuid> {
        match self {
            Self::User(id) => Some(*id),
            _ => None,
        }
    }

    pub fn household_id(&self) -> Option<Uuid> {
        match self {
            Self::Household(id) => Some(*id),
            _ => None,
        }
    }

    fn authenticated_data(&self, key_id: Uuid) -> Vec<u8> {
        let owner = self.user_id().or(self.household_id()).unwrap_or(Uuid::nil());
        let mut data = b"pantrypulse/data-key/v1/".to_vec();
        data.extend_from_slice(self.name().as_bytes());
        data.push(0);
        data.extend_from_slice(owner.as_bytes());
        data.extend_from_slice(key_id.as_bytes());
        data
    }
}

pub struct RootKey {
    bytes: KeyBytes,
    id: String,
    authenticator: KeyBytes,
    x25519: StaticSecret,
    ml_kem: ml_kem_1024::DecapsulationKey,
}

impl RootKey {
    pub fn from_base64(encoded: &str) -> Result<Self, CryptoError> {
        let decoded = Zeroizing::new(
            STANDARD
                .decode(encoded.trim())
                .map_err(|_| CryptoError::InvalidKey)?,
        );
        let bytes: [u8; 32] = decoded
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::InvalidKey)?;
        Self::from_bytes(Zeroizing::new(bytes))
    }

    fn from_bytes(bytes: KeyBytes) -> Result<Self, CryptoError> {
        let hkdf = Hkdf::<Sha256>::new(Some(b"pantrypulse/root-key/v1"), bytes.as_slice());
        let mut id = [0u8; 8];
        expand(&hkdf, b"id", &mut id)?;
        let mut authenticator = Zeroizing::new([0u8; 32]);
        expand(&hkdf, b"wrap/authenticator", authenticator.as_mut_slice())?;
        let mut x25519 = Zeroizing::new([0u8; 32]);
        expand(&hkdf, b"wrap/x25519", x25519.as_mut_slice())?;
        let mut seed = Zeroizing::new([0u8; 64]);
        expand(&hkdf, b"wrap/ml-kem-1024", seed.as_mut_slice())?;

        Ok(Self {
            id: hex::encode(id),
            authenticator,
            x25519: StaticSecret::from(*x25519),
            ml_kem: ml_kem_1024::DecapsulationKey::from_seed(Seed::from(*seed)),
            bytes,
        })
    }

    /// Fingerprint stored next to wrapped keys. It does not reveal the key.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn bytes(&self) -> &KeyBytes {
        &self.bytes
    }

    pub fn wrap(&self, key_id: Uuid, scope: KeyScope, key: &KeyBytes) -> Result<Vec<u8>, CryptoError> {
        let (kem_ciphertext, kem_secret) = self.ml_kem.encapsulation_key().encapsulate();
        let ephemeral = StaticSecret::random();
        let ephemeral_public = PublicKey::from(&ephemeral);
        let x25519_secret = ephemeral.diffie_hellman(&PublicKey::from(&self.x25519));

        let aad = scope.authenticated_data(key_id);
        let wrapping_key = self.wrapping_key(
            kem_secret.as_slice(),
            x25519_secret.as_bytes(),
            kem_ciphertext.as_slice(),
            ephemeral_public.as_bytes(),
        )?;
        let nonce = XNonce::generate();
        let sealed = XChaCha20Poly1305::new_from_slice(wrapping_key.as_slice())
            .map_err(|_| CryptoError::InvalidKey)?
            .encrypt(&nonce, Payload { msg: key.as_slice(), aad: &aad })
            .map_err(|_| CryptoError::Encrypt)?;

        let mut wrapped = Vec::with_capacity(WRAPPED_LEN);
        wrapped.push(WRAP_VERSION);
        wrapped.extend_from_slice(kem_ciphertext.as_slice());
        wrapped.extend_from_slice(ephemeral_public.as_bytes());
        wrapped.extend_from_slice(&nonce);
        wrapped.extend_from_slice(&sealed);
        Ok(wrapped)
    }

    pub fn unwrap(&self, key_id: Uuid, scope: KeyScope, wrapped: &[u8]) -> Result<KeyBytes, CryptoError> {
        if wrapped.len() != WRAPPED_LEN || wrapped[0] != WRAP_VERSION {
            return Err(CryptoError::InvalidCiphertext);
        }
        let (kem_ciphertext, rest) = wrapped[1..].split_at(KEM_CIPHERTEXT_LEN);
        let (ephemeral_public, rest) = rest.split_at(X25519_LEN);
        let (nonce, sealed) = rest.split_at(NONCE_LEN);

        let kem_secret = self
            .ml_kem
            .decapsulate_slice(kem_ciphertext)
            .map_err(|_| CryptoError::InvalidCiphertext)?;
        let ephemeral_public: [u8; 32] = ephemeral_public
            .try_into()
            .map_err(|_| CryptoError::InvalidCiphertext)?;
        let x25519_secret = self.x25519.diffie_hellman(&PublicKey::from(ephemeral_public));

        let aad = scope.authenticated_data(key_id);
        let wrapping_key = self.wrapping_key(
            kem_secret.as_slice(),
            x25519_secret.as_bytes(),
            kem_ciphertext,
            &ephemeral_public,
        )?;
        let nonce = XNonce::try_from(nonce).map_err(|_| CryptoError::InvalidCiphertext)?;
        let key = Zeroizing::new(
            XChaCha20Poly1305::new_from_slice(wrapping_key.as_slice())
                .map_err(|_| CryptoError::InvalidKey)?
                .decrypt(&nonce, Payload { msg: sealed, aad: &aad })
                .map_err(|_| CryptoError::Decrypt)?,
        );
        let key: [u8; 32] = key
            .as_slice()
            .try_into()
            .map_err(|_| CryptoError::InvalidCiphertext)?;
        Ok(Zeroizing::new(key))
    }

    fn wrapping_key(
        &self,
        kem_secret: &[u8],
        x25519_secret: &[u8; 32],
        kem_ciphertext: &[u8],
        ephemeral_public: &[u8; 32],
    ) -> Result<KeyBytes, CryptoError> {
        let mut secrets = Zeroizing::new([0u8; 64]);
        secrets[..32].copy_from_slice(kem_secret);
        secrets[32..].copy_from_slice(x25519_secret);
        let hkdf = Hkdf::<Sha256>::new(Some(self.authenticator.as_slice()), secrets.as_slice());

        let recipient = PublicKey::from(&self.x25519);
        let mut key = Zeroizing::new([0u8; 32]);
        hkdf.expand_multi_info(
            &[
                b"pantrypulse/key-wrap/v1",
                kem_ciphertext,
                ephemeral_public,
                recipient.as_bytes(),
            ],
            key.as_mut_slice(),
        )
        .map_err(|_| CryptoError::InvalidKey)?;
        Ok(key)
    }
}

fn expand(hkdf: &Hkdf<Sha256>, info: &[u8], output: &mut [u8]) -> Result<(), CryptoError> {
    hkdf.expand(info, output).map_err(|_| CryptoError::InvalidKey)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(byte: u8) -> RootKey {
        RootKey::from_bytes(Zeroizing::new([byte; 32])).unwrap()
    }

    #[test]
    fn wraps_and_unwraps_a_key() {
        let key = Zeroizing::new([9u8; 32]);
        let (id, scope) = (Uuid::new_v4(), KeyScope::User(Uuid::new_v4()));
        let wrapped = root(1).wrap(id, scope, &key).unwrap();
        assert_eq!(wrapped.len(), WRAPPED_LEN);
        assert_eq!(*root(1).unwrap(id, scope, &wrapped).unwrap(), *key);
        assert_ne!(wrapped, root(1).wrap(id, scope, &key).unwrap());
    }

    #[test]
    fn rejects_wrong_root_owner_id_and_changed_bytes() {
        let key = Zeroizing::new([9u8; 32]);
        let (id, scope) = (Uuid::new_v4(), KeyScope::User(Uuid::new_v4()));
        let wrapped = root(1).wrap(id, scope, &key).unwrap();

        assert!(root(2).unwrap(id, scope, &wrapped).is_err());
        assert!(root(1).unwrap(Uuid::new_v4(), scope, &wrapped).is_err());
        assert!(root(1).unwrap(id, KeyScope::User(Uuid::new_v4()), &wrapped).is_err());
        assert!(root(1).unwrap(id, KeyScope::Instance, &wrapped).is_err());
        assert!(root(1).unwrap(id, scope, &wrapped[..wrapped.len() - 1]).is_err());
        // One byte in each part: version, ML-KEM, X25519, nonce, sealed key.
        for position in [0, 100, 1 + KEM_CIPHERTEXT_LEN, 1 + KEM_CIPHERTEXT_LEN + 33, WRAPPED_LEN - 1] {
            let mut changed = wrapped.clone();
            changed[position] ^= 1;
            assert!(root(1).unwrap(id, scope, &changed).is_err(), "byte {position}");
        }
    }

    // Derivation must never change: stored keys could no longer be opened.
    #[test]
    fn root_key_derivation_is_stable() {
        assert_eq!(root(7).id(), "d572325a971d2657");
        let wrapped = hex::decode(include_str!("../tests/fixtures/wrapped_key_v1.hex").trim()).unwrap();
        let scope = KeyScope::User(Uuid::from_u128(2));
        assert_eq!(*root(7).unwrap(Uuid::from_u128(1), scope, &wrapped).unwrap(), [9u8; 32]);
    }
}
