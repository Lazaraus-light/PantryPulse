use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts, HeaderMap},
};
use chrono::{DateTime, Duration, TimeZone, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use tokio::time::{interval, Duration as TokioDuration};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{crypto::Crypto, error::AppError, state::AppState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: String,
    pub exp: usize,
    pub jti: String,
    /// Issued-at (seconds), the standard JWT claim.
    #[serde(default)]
    pub iat: i64,
    /// Issued-at in milliseconds, compared with `users.sessions_valid_after`.
    /// Tokens created before this field existed decode as 0.
    #[serde(default)]
    pub iat_ms: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserDto {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_cm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_fat_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub birth_year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sex_for_bmr: Option<String>,
    pub is_admin: bool,
    pub must_change_password: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_changed_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub weight_kg: Option<f64>,
    pub height_cm: Option<f64>,
    pub body_fat_percent: Option<f64>,
    pub birth_year: Option<i32>,
    pub sex_for_bmr: Option<String>,
    pub password_hash: String,
    pub role: String,
    pub is_active: bool,
    pub must_change_password: bool,
    pub temporary_password_used_at: Option<DateTime<Utc>>,
    pub password_changed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UserPrivateData {
    pub email: String,
    pub display_name: String,
    #[serde(default)]
    pub weight_kg: Option<f64>,
    #[serde(default)]
    pub height_cm: Option<f64>,
    #[serde(default)]
    pub body_fat_percent: Option<f64>,
    #[serde(default)]
    pub birth_year: Option<i32>,
    #[serde(default)]
    pub sex_for_bmr: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EncryptedUserRecord {
    pub id: Uuid,
    pub profile_ciphertext: Vec<u8>,
    pub password_hash: String,
    pub role: String,
    pub is_active: bool,
    #[sqlx(default)]
    pub must_change_password: bool,
    #[sqlx(default)]
    pub temporary_password_used_at: Option<DateTime<Utc>>,
    #[sqlx(default)]
    pub password_changed_at: Option<DateTime<Utc>>,
}

impl EncryptedUserRecord {
    pub fn decrypt(self, crypto: &Crypto) -> Result<UserRecord, AppError> {
        let private: UserPrivateData =
            crypto.decrypt_json("users.profile.v1", &self.profile_ciphertext)?;

        Ok(UserRecord {
            id: self.id,
            email: private.email,
            display_name: private.display_name,
            weight_kg: private.weight_kg,
            height_cm: private.height_cm,
            body_fat_percent: private.body_fat_percent,
            birth_year: private.birth_year,
            sex_for_bmr: private.sex_for_bmr,
            password_hash: self.password_hash,
            role: self.role,
            is_active: self.is_active,
            must_change_password: self.must_change_password,
            temporary_password_used_at: self.temporary_password_used_at,
            password_changed_at: self.password_changed_at,
        })
    }
}

impl From<UserRecord> for UserDto {
    fn from(value: UserRecord) -> Self {
        let is_admin = value.role == "admin";
        Self {
            id: value.id,
            email: value.email,
            display_name: value.display_name,
            weight_kg: value.weight_kg,
            height_cm: value.height_cm,
            body_fat_percent: value.body_fat_percent,
            birth_year: value.birth_year,
            sex_for_bmr: value.sex_for_bmr,
            is_admin,
            must_change_password: value.must_change_password,
            password_changed_at: value.password_changed_at,
            role: is_admin.then_some(value.role),
        }
    }
}

#[derive(Clone)]
pub struct AuthenticatedUser {
    pub user: UserDto,
}

impl AuthenticatedUser {
    pub fn require_admin(&self) -> Result<(), AppError> {
        if self.user.is_admin {
            Ok(())
        } else {
            Err(AppError::forbidden("admin access required"))
        }
    }
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token_from_headers(&parts.headers)?;
        let user = authenticate_session(state, token).await?;
        Ok(Self { user: user.into() })
    }
}

/// Validates a session token and returns its active user. Rejects revoked
/// tokens, inactive users, and tokens issued before the user's sessions were
/// invalidated (password change, reset, or admin-issued temporary password).
pub(crate) async fn authenticate_session(state: &AppState, token: &str) -> Result<UserRecord, AppError> {
    let claims = validate_token(token, state).await?;
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::unauthorized("invalid session subject"))?;
    let session = sqlx::query_as::<_, SessionUserRecord>(
        r#"
        SELECT id, profile_ciphertext, password_hash, role, is_active,
               must_change_password, temporary_password_used_at, password_changed_at,
               sessions_valid_after
        FROM users
        WHERE id = $1 AND erased_at IS NULL
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::unauthorized("user not found"))?;

    if !session_is_current(claims.iat_ms, session.sessions_valid_after) {
        return Err(AppError::unauthorized("session ended because the password was changed"));
    }
    let user = session.user.decrypt(&state.crypto)?;
    if !user.is_active {
        return Err(AppError::unauthorized("user is not active"));
    }
    Ok(user)
}

#[derive(sqlx::FromRow)]
struct SessionUserRecord {
    #[sqlx(flatten)]
    user: EncryptedUserRecord,
    sessions_valid_after: Option<DateTime<Utc>>,
}

fn session_is_current(issued_at_ms: i64, sessions_valid_after: Option<DateTime<Utc>>) -> bool {
    sessions_valid_after.is_none_or(|cutoff| issued_at_ms >= cutoff.timestamp_millis())
}

const MAX_PASSWORD_BYTES: usize = 1024;

pub fn hash_password(password: &str) -> Result<String, AppError> {
    if password.len() < 10 {
        return Err(AppError::bad_request(
            "password must be at least 10 characters long",
        ));
    }
    if password.len() > MAX_PASSWORD_BYTES {
        return Err(AppError::bad_request("password must be at most 1024 bytes long"));
    }

    // Generates a random 16-byte salt from the OS RNG and returns a PHC string,
    // the same format as hashes created by earlier versions.
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|_| AppError::internal("failed to hash password"))
}

/// Spends the same Argon2 work as a real check, for login attempts with an
/// unknown or inactive account, so response timing doesn't reveal which emails exist.
pub fn verify_password_dummy(password: &str) {
    static DUMMY_HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let hash = DUMMY_HASH.get_or_init(|| {
        hash_password("pantrypulse-timing-equalizer").unwrap_or_default()
    });
    let _ = verify_password(password, hash);
}

pub fn verify_password(password: &str, hash: &str) -> Result<bool, AppError> {
    let parsed_hash =
        PasswordHash::new(hash).map_err(|_| AppError::internal("stored password hash is invalid"))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

pub fn create_token(user: &UserDto, state: &AppState) -> Result<String, AppError> {
    let issued_at = Utc::now();
    let expires_at = issued_at + Duration::seconds(state.config.jwt_expiration_seconds);
    let claims = Claims {
        sub: user.id.to_string(),
        role: if user.is_admin { "admin" } else { "member" }.to_string(),
        exp: expires_at.timestamp() as usize,
        jti: Uuid::new_v4().to_string(),
        iat: issued_at.timestamp(),
        iat_ms: issued_at.timestamp_millis(),
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes())?,
    )
    .map_err(AppError::from)
}

pub(crate) fn decode_token(token: &str, state: &AppState) -> Result<Claims, AppError> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes())?,
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(AppError::from)
}

pub(crate) async fn validate_token(token: &str, state: &AppState) -> Result<Claims, AppError> {
    let claims = decode_token(token, state)?;
    if is_token_revoked(state, &claims.jti).await? {
        return Err(AppError::unauthorized("session has been revoked"));
    }
    Ok(claims)
}

pub(crate) fn bearer_token_from_headers(headers: &HeaderMap) -> Result<&str, AppError> {
    let header = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("missing authorization header"))?;

    header
        .strip_prefix("Bearer ")
        .ok_or_else(|| AppError::unauthorized("authorization header must use Bearer token"))
}

pub(crate) async fn revoke_token(state: &AppState, claims: &Claims) -> Result<(), AppError> {
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::unauthorized("invalid session subject"))?;
    let expires_at = Utc
        .timestamp_opt(claims.exp as i64, 0)
        .single()
        .ok_or_else(|| AppError::unauthorized("invalid session expiry"))?;

    sqlx::query(
        r#"
        INSERT INTO revoked_tokens (jti, user_id, expires_at)
        VALUES ($1, $2, $3)
        ON CONFLICT (jti) DO NOTHING
        "#,
    )
    .bind(&claims.jti)
    .bind(user_id)
    .bind(expires_at)
    .execute(&state.pool)
    .await?;

    Ok(())
}

pub fn spawn_revoked_token_cleanup(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = interval(TokioDuration::from_secs(300));
        loop {
            ticker.tick().await;
            if let Err(error) = cleanup_expired_revoked_tokens(&state).await {
                tracing::warn!(?error, "failed to clean expired revoked tokens");
            }
        }
    });
}

async fn is_token_revoked(state: &AppState, jti: &str) -> Result<bool, AppError> {
    let revoked = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM revoked_tokens
            WHERE jti = $1
              AND expires_at > now()
        )
        "#,
    )
    .bind(jti)
    .fetch_one(&state.pool)
    .await?;

    Ok(revoked)
}

async fn cleanup_expired_revoked_tokens(state: &AppState) -> Result<(), AppError> {
    sqlx::query("DELETE FROM revoked_tokens WHERE expires_at <= now()")
        .execute(&state.pool)
        .await?;
    Ok(())
}

pub async fn find_user_by_id(state: &AppState, user_id: Uuid) -> Result<UserRecord, AppError> {
    let user = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        SELECT id, profile_ciphertext, password_hash, role, is_active,
               must_change_password, temporary_password_used_at, password_changed_at
        FROM users
        WHERE id = $1 AND erased_at IS NULL
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::unauthorized("user not found"))?;

    user.decrypt(&state.crypto)
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;

    use super::*;

    #[test]
    fn user_dto_omits_raw_role_for_non_admin_users() {
        let dto: UserDto = user_record("member").into();
        let value = serde_json::to_value(&dto).expect("user dto should serialize");

        assert_eq!(value["is_admin"], json!(false));
        assert!(value.get("role").is_none());
    }

    #[test]
    fn user_dto_includes_raw_role_for_admin_users() {
        let dto: UserDto = user_record("admin").into();
        let value = serde_json::to_value(&dto).expect("user dto should serialize");

        assert_eq!(value["is_admin"], json!(true));
        assert_eq!(value["role"], json!("admin"));
    }

    #[test]
    fn require_admin_rejects_non_admin_users() {
        let auth = AuthenticatedUser {
            user: user_record("member").into(),
        };

        let error = auth.require_admin().expect_err("member should be rejected");

        assert_eq!(error.status, StatusCode::FORBIDDEN);
        assert_eq!(error.message, "admin access required");
    }

    fn user_record(role: &str) -> UserRecord {
        UserRecord {
            id: Uuid::new_v4(),
            email: "user@example.com".to_string(),
            display_name: "Test User".to_string(),
            weight_kg: None,
            height_cm: None,
            body_fat_percent: None,
            birth_year: None,
            sex_for_bmr: None,
            password_hash: "hash".to_string(),
            role: role.to_string(),
            is_active: true,
            must_change_password: false,
            temporary_password_used_at: None,
            password_changed_at: None,
        }
    }
}

#[cfg(test)]
mod password_format_tests {
    use super::*;

    // Created by argon2 0.5 before the dependency upgrade.
    const LEGACY_HASH: &str =
        "$argon2id$v=19$m=19456,t=2,p=1$2RwyxAOTLX9o2YxUuK/icg$9Q0xM3+6jdVTvQZZh/QmYOdoGptWOVHMiomkYjFYQ6Q";

    #[test]
    fn verifies_password_hashes_created_before_the_upgrade() {
        assert!(verify_password("correct horse battery", LEGACY_HASH).unwrap());
        assert!(!verify_password("wrong horse battery", LEGACY_HASH).unwrap());
    }

    #[test]
    fn new_hashes_use_the_same_phc_parameters() {
        let hash = hash_password("correct horse battery").unwrap();
        assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{hash}");
        assert!(verify_password("correct horse battery", &hash).unwrap());
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[test]
    fn sessions_issued_before_the_cutoff_are_rejected() {
        let cutoff = Utc.timestamp_millis_opt(1_800_000_000_500).unwrap();
        assert!(session_is_current(0, None));
        assert!(!session_is_current(1_800_000_000_499, Some(cutoff)), "earlier in the same second");
        assert!(!session_is_current(0, Some(cutoff)), "legacy tokens without iat_ms end too");
        assert!(session_is_current(1_800_000_000_500, Some(cutoff)));
        assert!(session_is_current(1_800_000_001_000, Some(cutoff)), "the session issued after the change");
    }
}
