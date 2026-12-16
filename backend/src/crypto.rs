//! Encryption of stored payloads and keyed lookup values.
//!
//! A payload is stored as `PPENC2`, the id of its data key, a nonce, and the
//! XChaCha20-Poly1305 ciphertext. Because the key id is stored with it, only
//! writing needs to say whose key to use. Payloads from before data keys
//! existed start with `PPENC1` and were encrypted with the root key itself;
//! they are still readable, and are re-encrypted at startup (`data_keys.rs`).

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard},
    time::{Duration, Instant},
};

use chacha20poly1305::{
    aead::{Aead, Generate, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use hmac::{Hmac, Mac};
use serde::{de::DeserializeOwned, Serialize};
use sha2::Sha256;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::key_wrap::{KeyBytes, RootKey};
pub use crate::key_wrap::KeyScope;

type HmacSha256 = Hmac<Sha256>;

pub const LEGACY_PREFIX: &[u8] = b"PPENC1";
const CIPHERTEXT_PREFIX: &[u8] = b"PPENC2";
/// Lookup values made with the index key start with this; older ones don't.
pub const INDEX_PREFIX: &str = "v2:";
const KEY_ID_LEN: usize = 16;
const XCHACHA20_NONCE_LEN: usize = 24;
/// Keys newer than this are never dropped from memory by `retain`, because the
/// transaction that stores them may not have been committed yet.
const UNCOMMITTED_GRACE: Duration = Duration::from_secs(15 * 60);

#[derive(Clone)]
pub struct Crypto {
    root: Arc<RootKey>,
    previous: Option<Arc<RootKey>>,
    ring: Arc<RwLock<KeyRing>>,
}

#[derive(Default)]
struct KeyRing {
    by_id: HashMap<Uuid, RingKey>,
    by_scope: HashMap<KeyScope, Uuid>,
    legacy: Vec<(Uuid, Arc<KeyBytes>)>,
}

struct RingKey {
    scope: KeyScope,
    key: Arc<KeyBytes>,
    added: Instant,
}

impl Crypto {
    /// `previous` is the root key that `root` replaces, if it was rotated.
    pub fn new(root: &str, previous: Option<&str>) -> Result<Self, CryptoError> {
        let root = RootKey::from_base64(root)?;
        let previous = previous
            .map(|value| RootKey::from_base64(value).map_err(|_| CryptoError::InvalidPreviousKey))
            .transpose()?
            .filter(|previous| previous.id() != root.id());
        Ok(Self {
            root: Arc::new(root),
            previous: previous.map(Arc::new),
            ring: Arc::default(),
        })
    }

    pub fn root(&self) -> &RootKey {
        &self.root
    }

    pub fn previous_root(&self) -> Option<&RootKey> {
        self.previous.as_deref()
    }

    pub fn generate_key() -> Result<KeyBytes, CryptoError> {
        let mut key = Zeroizing::new([0u8; 32]);
        getrandom::fill(key.as_mut_slice()).map_err(|_| CryptoError::Encrypt)?;
        Ok(key)
    }

    pub fn add_key(&self, id: Uuid, scope: KeyScope, key: KeyBytes) {
        let key = Arc::new(key);
        let mut ring = self.ring_mut();
        if scope == KeyScope::Legacy {
            if !ring.legacy.iter().any(|(_, known)| **known == *key) {
                ring.legacy.push((id, key));
            }
            return;
        }
        ring.by_scope.insert(scope, id);
        ring.by_id.insert(id, RingKey { scope, key, added: Instant::now() });
    }

    pub fn has_key(&self, scope: KeyScope) -> bool {
        self.ring().by_scope.contains_key(&scope)
    }

    pub fn key_ids(&self) -> HashSet<Uuid> {
        let ring = self.ring();
        ring.by_id.keys().copied().chain(ring.legacy.iter().map(|(id, _)| *id)).collect()
    }

    /// Forgets a key right away, after its owner was deleted.
    pub fn forget(&self, scope: KeyScope) {
        let mut ring = self.ring_mut();
        if let Some(id) = ring.by_scope.remove(&scope) {
            ring.by_id.remove(&id);
        }
    }

    /// Forgets keys that are no longer stored in the database.
    pub fn retain(&self, stored: &HashSet<Uuid>) {
        let mut ring = self.ring_mut();
        ring.by_id
            .retain(|id, key| stored.contains(id) || key.added.elapsed() < UNCOMMITTED_GRACE);
        let KeyRing { by_id, by_scope, .. } = &mut *ring;
        by_scope.retain(|_, id| by_id.contains_key(id));
    }

    /// Whether data written before data keys existed may still be around.
    pub fn has_legacy_keys(&self) -> bool {
        !self.ring().legacy.is_empty()
    }

    pub fn is_legacy_key(&self, key: &KeyBytes) -> bool {
        self.ring().legacy.iter().any(|(_, known)| **known == *key)
    }

    pub fn encrypt_json<T>(&self, scope: KeyScope, context: &str, value: &T) -> Result<Vec<u8>, CryptoError>
    where
        T: Serialize,
    {
        let plaintext = Zeroizing::new(serde_json::to_vec(value).map_err(|_| CryptoError::Serialization)?);
        self.encrypt_bytes(scope, context, &plaintext)
    }

    pub fn decrypt_json<T>(&self, context: &str, ciphertext: &[u8]) -> Result<T, CryptoError>
    where
        T: DeserializeOwned,
    {
        let plaintext = self.decrypt_bytes(context, ciphertext)?;
        serde_json::from_slice(&plaintext).map_err(|_| CryptoError::Serialization)
    }

    /// Encrypts a stored payload again for `scope`, for example when a private
    /// item is shared with a household.
    pub fn reencrypt(&self, scope: KeyScope, context: &str, ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let plaintext = self.decrypt_bytes(context, ciphertext)?;
        self.encrypt_bytes(scope, context, &plaintext)
    }

    /// Keyed hash that lets an encrypted value be looked up by equality.
    pub fn blind_index(&self, context: &str, value: &str) -> Result<String, CryptoError> {
        let key = self.scope_key(KeyScope::Index)?.1;
        let hash = index_hash(&key, b"pantrypulse-blind-index-v2", context, value)?;
        Ok(format!("{INDEX_PREFIX}{hash}"))
    }

    /// The lookup values older versions stored for the same value.
    pub fn legacy_blind_indexes(&self, context: &str, value: &str) -> Result<Vec<String>, CryptoError> {
        self.ring()
            .legacy
            .iter()
            .map(|(_, key)| index_hash(key, b"pantrypulse-blind-index-v1", context, value))
            .collect()
    }

    /// All lookup values a stored token can have. Tokens are only stored as
    /// lookup values, so unlike email addresses they can't be recomputed when
    /// the server is upgraded.
    pub fn token_indexes(&self, context: &str, token: &str) -> Result<Vec<String>, CryptoError> {
        let mut indexes = self.legacy_blind_indexes(context, token)?;
        indexes.push(self.blind_index(context, token)?);
        Ok(indexes)
    }

    fn encrypt_bytes(&self, scope: KeyScope, context: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (key_id, key) = self.scope_key(scope)?;
        // 24 random bytes from the OS RNG.
        let nonce = XNonce::generate();
        let encrypted = cipher(&key)?
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad: &payload_aad(key_id, context),
                },
            )
            .map_err(|_| CryptoError::Encrypt)?;

        let mut output = Vec::with_capacity(
            CIPHERTEXT_PREFIX.len() + KEY_ID_LEN + XCHACHA20_NONCE_LEN + encrypted.len(),
        );
        output.extend_from_slice(CIPHERTEXT_PREFIX);
        output.extend_from_slice(key_id.as_bytes());
        output.extend_from_slice(&nonce);
        output.extend_from_slice(&encrypted);
        Ok(output)
    }

    fn decrypt_bytes(&self, context: &str, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        if let Some(body) = ciphertext.strip_prefix(LEGACY_PREFIX) {
            let keys: Vec<_> = self.ring().legacy.iter().map(|(_, key)| key.clone()).collect();
            return keys
                .iter()
                .find_map(|key| open(key, body, context.as_bytes()).ok())
                .ok_or(CryptoError::Decrypt);
        }

        let body = ciphertext
            .strip_prefix(CIPHERTEXT_PREFIX)
            .filter(|body| body.len() > KEY_ID_LEN)
            .ok_or(CryptoError::InvalidCiphertext)?;
        let (key_id, body) = body.split_at(KEY_ID_LEN);
        let key_id = Uuid::from_slice(key_id).map_err(|_| CryptoError::InvalidCiphertext)?;
        let key = self
            .ring()
            .by_id
            .get(&key_id)
            .map(|entry| entry.key.clone())
            .ok_or(CryptoError::MissingKey)?;
        open(&key, body, &payload_aad(key_id, context))
    }

    fn scope_key(&self, scope: KeyScope) -> Result<(Uuid, Arc<KeyBytes>), CryptoError> {
        let ring = self.ring();
        let id = ring.by_scope.get(&scope).ok_or(CryptoError::MissingKey)?;
        let entry = ring.by_id.get(id).ok_or(CryptoError::MissingKey)?;
        debug_assert_eq!(entry.scope, scope);
        Ok((*id, entry.key.clone()))
    }

    fn ring(&self) -> RwLockReadGuard<'_, KeyRing> {
        self.ring.read().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn ring_mut(&self) -> RwLockWriteGuard<'_, KeyRing> {
        self.ring.write().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Whether `key` opens a `PPENC1` payload.
pub fn opens_legacy_payload(key: &KeyBytes, context: &str, ciphertext: &[u8]) -> bool {
    ciphertext
        .strip_prefix(LEGACY_PREFIX)
        .is_some_and(|body| open(key, body, context.as_bytes()).is_ok())
}

fn cipher(key: &KeyBytes) -> Result<XChaCha20Poly1305, CryptoError> {
    XChaCha20Poly1305::new_from_slice(key.as_slice()).map_err(|_| CryptoError::InvalidKey)
}

/// Opens nonce + ciphertext.
fn open(key: &KeyBytes, body: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if body.len() <= XCHACHA20_NONCE_LEN {
        return Err(CryptoError::InvalidCiphertext);
    }
    let (nonce, encrypted) = body.split_at(XCHACHA20_NONCE_LEN);
    let nonce = XNonce::try_from(nonce).map_err(|_| CryptoError::InvalidCiphertext)?;
    cipher(key)?
        .decrypt(&nonce, Payload { msg: encrypted, aad })
        .map(Zeroizing::new)
        .map_err(|_| CryptoError::Decrypt)
}

fn payload_aad(key_id: Uuid, context: &str) -> Vec<u8> {
    let mut aad = CIPHERTEXT_PREFIX.to_vec();
    aad.extend_from_slice(key_id.as_bytes());
    aad.extend_from_slice(context.as_bytes());
    aad
}

fn index_hash(key: &KeyBytes, label: &[u8], context: &str, value: &str) -> Result<String, CryptoError> {
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(key.as_slice())
        .map_err(|_| CryptoError::InvalidKey)?;
    mac.update(label);
    mac.update(context.as_bytes());
    mac.update(&[0]);
    mac.update(value.trim().to_lowercase().as_bytes());
    Ok(hex::encode(mac.finalize().into_bytes()))
}

#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("DATA_ENCRYPTION_KEY must be base64-encoded 32 bytes")]
    InvalidKey,
    #[error("DATA_ENCRYPTION_KEY_PREVIOUS must be base64-encoded 32 bytes")]
    InvalidPreviousKey,
    #[error("no key is available for this data")]
    MissingKey,
    #[error("failed to serialize encrypted payload")]
    Serialization,
    #[error("failed to encrypt payload")]
    Encrypt,
    #[error("stored ciphertext is invalid")]
    InvalidCiphertext,
    #[error("failed to decrypt payload")]
    Decrypt,
}

/// Writes the format used before data keys existed, to test upgrades.
#[cfg(test)]
pub mod legacy {
    use super::*;

    pub fn encrypt_json<T: Serialize>(root: &str, context: &str, value: &T) -> Vec<u8> {
        let root = RootKey::from_base64(root).unwrap();
        let nonce = XNonce::generate();
        let plaintext = serde_json::to_vec(value).unwrap();
        let encrypted = cipher(root.bytes())
            .unwrap()
            .encrypt(&nonce, Payload { msg: &plaintext, aad: context.as_bytes() })
            .unwrap();
        [LEGACY_PREFIX, nonce.as_slice(), &encrypted].concat()
    }

    pub fn blind_index(root: &str, context: &str, value: &str) -> String {
        let root = RootKey::from_base64(root).unwrap();
        index_hash(root.bytes(), b"pantrypulse-blind-index-v1", context, value).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Produced by the pre-upgrade crates (chacha20poly1305 0.10, hmac 0.12) with
    // key [7; 32]. Existing databases hold values in exactly this format.
    const LEGACY_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
    const LEGACY_CIPHERTEXT_HEX: &str = "5050454e4331146169c297dae510fe5f53932cf4133cb00bb0bf1a49d5c92f9ea26fadd9c6a6cac474a986226de3af053269830d6696121a960c4c2166362dfe35cd7a766c3c2486873e5a39";
    const LEGACY_BLIND_INDEX: &str = "b7355dddd5957ef19fead8ae2e315b8d0d836299c00c1c37ac4de15d4e1d2254";

    fn crypto_with(scopes: &[KeyScope]) -> Crypto {
        let crypto = Crypto::new(LEGACY_KEY, None).unwrap();
        for scope in scopes {
            crypto.add_key(Uuid::new_v4(), *scope, Crypto::generate_key().unwrap());
        }
        crypto
    }

    fn crypto_with_legacy() -> Crypto {
        let crypto = crypto_with(&[KeyScope::Index]);
        crypto.add_key(Uuid::new_v4(), KeyScope::Legacy, crypto.root().bytes().clone());
        crypto
    }

    #[test]
    fn decrypts_ciphertext_written_before_data_keys() {
        let crypto = crypto_with_legacy();
        let ciphertext = hex::decode(LEGACY_CIPHERTEXT_HEX).unwrap();
        let value: serde_json::Value = crypto.decrypt_json("users.profile.v1", &ciphertext).unwrap();
        assert_eq!(value["email"], "legacy@example.com");
        assert!(crypto.decrypt_json::<serde_json::Value>("other.context", &ciphertext).is_err());
        assert!(opens_legacy_payload(crypto.root().bytes(), "users.profile.v1", &ciphertext));
        // Without a legacy key, as on a new server, the old format is refused.
        assert!(crypto_with(&[]).decrypt_json::<serde_json::Value>("users.profile.v1", &ciphertext).is_err());
    }

    #[test]
    fn legacy_blind_index_matches_stored_values() {
        let crypto = crypto_with_legacy();
        assert_eq!(
            crypto.legacy_blind_indexes("users.email.v1", " Legacy@Example.com ").unwrap(),
            vec![LEGACY_BLIND_INDEX]
        );
        assert_eq!(legacy::blind_index(LEGACY_KEY, "users.email.v1", "legacy@example.com"), LEGACY_BLIND_INDEX);
        assert_eq!(crypto.token_indexes("ctx", "token").unwrap().len(), 2);
    }

    #[test]
    fn blind_index_ignores_case_and_depends_on_context_and_key() {
        let crypto = crypto_with(&[KeyScope::Index]);
        let index = crypto.blind_index("users.email.v1", "a@example.com").unwrap();
        assert!(index.starts_with(INDEX_PREFIX));
        assert_eq!(index, crypto.blind_index("users.email.v1", " A@Example.com ").unwrap());
        assert_ne!(index, crypto.blind_index("other", "a@example.com").unwrap());
        assert_ne!(index, crypto_with(&[KeyScope::Index]).blind_index("users.email.v1", "a@example.com").unwrap());
    }

    #[test]
    fn round_trips_with_unique_nonces() {
        let user = KeyScope::User(Uuid::new_v4());
        let crypto = crypto_with(&[user]);
        let first = crypto.encrypt_json(user, "ctx", &"value").unwrap();
        let second = crypto.encrypt_json(user, "ctx", &"value").unwrap();
        assert_ne!(first, second);
        assert!(first.starts_with(CIPHERTEXT_PREFIX));
        assert_eq!(crypto.decrypt_json::<String>("ctx", &first).unwrap(), "value");
        assert!(crypto.decrypt_json::<String>("other", &first).is_err());
    }

    #[test]
    fn one_users_key_does_not_open_another_users_data() {
        let (a, b) = (KeyScope::User(Uuid::new_v4()), KeyScope::User(Uuid::new_v4()));
        let crypto = crypto_with(&[a, b]);
        let mut ciphertext = crypto.encrypt_json(a, "ctx", &"value").unwrap();
        // Point the payload at user b's key.
        let b_id = crypto.scope_key(b).unwrap().0;
        ciphertext[CIPHERTEXT_PREFIX.len()..][..KEY_ID_LEN].copy_from_slice(b_id.as_bytes());
        assert!(matches!(crypto.decrypt_json::<String>("ctx", &ciphertext), Err(CryptoError::Decrypt)));
    }

    #[test]
    fn rejects_changed_and_truncated_ciphertext() {
        let user = KeyScope::User(Uuid::new_v4());
        let crypto = crypto_with(&[user]);
        let ciphertext = crypto.encrypt_json(user, "ctx", &"value").unwrap();
        for position in 0..ciphertext.len() {
            let mut changed = ciphertext.clone();
            changed[position] ^= 1;
            assert!(crypto.decrypt_json::<String>("ctx", &changed).is_err(), "byte {position}");
            assert!(crypto.decrypt_json::<String>("ctx", &ciphertext[..position]).is_err(), "length {position}");
        }
    }

    #[test]
    fn data_is_unreadable_once_its_key_is_forgotten() {
        let user = KeyScope::User(Uuid::new_v4());
        let crypto = crypto_with(&[user]);
        let ciphertext = crypto.encrypt_json(user, "ctx", &"value").unwrap();
        crypto.forget(user);
        assert!(matches!(crypto.decrypt_json::<String>("ctx", &ciphertext), Err(CryptoError::MissingKey)));
        assert!(matches!(crypto.encrypt_json(user, "ctx", &"value"), Err(CryptoError::MissingKey)));
    }
}
