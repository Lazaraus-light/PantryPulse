use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use async_trait::async_trait;
use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{crypto::Crypto, error::AppError, state::AppState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: String,
    pub exp: usize,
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

#[async_trait]
impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| AppError::unauthorized("missing authorization header"))?;

        let token = header
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::unauthorized("authorization header must use Bearer token"))?;

        let claims = decode_token(token, state)?;
        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::unauthorized("invalid session subject"))?;
        let user = find_user_by_id(state, user_id).await?;

        if !user.is_active {
            return Err(AppError::unauthorized("user is not active"));
        }

        Ok(Self { user: user.into() })
    }
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    if password.len() < 10 {
        return Err(AppError::bad_request(
            "password must be at least 10 characters long",
        ));
    }

    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| AppError::internal("failed to hash password"))
}

pub fn verify_password(password: &str, hash: &str) -> Result<bool, AppError> {
    let parsed_hash =
        PasswordHash::new(hash).map_err(|_| AppError::internal("stored password hash is invalid"))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

pub fn create_token(user: &UserDto, state: &AppState) -> Result<String, AppError> {
    let expires_at = Utc::now() + Duration::seconds(state.config.jwt_expiration_seconds);
    let claims = Claims {
        sub: user.id.to_string(),
        role: if user.is_admin { "admin" } else { "member" }.to_string(),
        exp: expires_at.timestamp() as usize,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()),
    )
    .map_err(AppError::from)
}

pub(crate) fn decode_token(token: &str, state: &AppState) -> Result<Claims, AppError> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(AppError::from)
}

pub async fn find_user_by_id(state: &AppState, user_id: Uuid) -> Result<UserRecord, AppError> {
    let user = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        SELECT id, profile_ciphertext, password_hash, role, is_active
        FROM users
        WHERE id = $1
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
        }
    }
}
