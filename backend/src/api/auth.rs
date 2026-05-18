use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use sqlx::{Postgres, Row};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::{
        create_token, hash_password, verify_password, AuthenticatedUser, EncryptedUserRecord,
        UserDto, UserPrivateData,
    },
    error::{AppError, ErrorResponse},
    state::AppState,
};

type HmacSha256 = Hmac<Sha256>;
const CAPTCHA_TTL_SECONDS: i64 = 600;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/captcha", get(captcha))
        .route("/invitations", get(list_invitations).post(create_invitation))
        .route("/invitations/:invitation_id", delete(revoke_invitation))
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/me", get(me))
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
    pub captcha_token: Option<String>,
    pub captcha_answer: Option<String>,
    pub invite_token: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserDto,
}

#[derive(Serialize, ToSchema)]
pub struct CaptchaChallengeResponse {
    pub question: String,
    pub token: String,
    pub expires_at: chrono::DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateInvitationRequest {
    pub invited_email: Option<String>,
    pub note: Option<String>,
    pub expires_in_days: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct InvitationDto {
    pub id: Uuid,
    pub invited_email: Option<String>,
    pub note: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub accepted_by: Option<Uuid>,
    pub accepted_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub status: String,
}

#[derive(Serialize, ToSchema)]
pub struct CreateInvitationResponse {
    pub token: String,
    pub invitation: InvitationDto,
}

#[derive(Deserialize, Serialize)]
struct CaptchaTokenClaims {
    answer: i64,
    exp: i64,
    nonce: String,
}

#[derive(Deserialize, Serialize)]
struct InvitationPrivateData {
    invited_email: Option<String>,
    note: Option<String>,
}

#[derive(sqlx::FromRow)]
struct EncryptedInvitationRecord {
    id: Uuid,
    invite_ciphertext: Vec<u8>,
    expires_at: DateTime<Utc>,
    accepted_by: Option<Uuid>,
    accepted_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl EncryptedInvitationRecord {
    fn decrypt(self, state: &AppState) -> Result<InvitationDto, AppError> {
        let private: InvitationPrivateData = state
            .crypto
            .decrypt_json("auth.invitations.v1", &self.invite_ciphertext)?;
        let status = invitation_status(self.expires_at, self.accepted_at, self.revoked_at);

        Ok(InvitationDto {
            id: self.id,
            invited_email: private.invited_email,
            note: private.note,
            expires_at: self.expires_at,
            accepted_by: self.accepted_by,
            accepted_at: self.accepted_at,
            revoked_at: self.revoked_at,
            created_at: self.created_at,
            status,
        })
    }
}

#[derive(sqlx::FromRow)]
struct RegistrationInvitationRecord {
    id: Uuid,
    invited_email_blind_index: Option<String>,
    expires_at: DateTime<Utc>,
    accepted_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    get,
    path = "/api/auth/captcha",
    tag = "auth",
    responses((status = 200, body = CaptchaChallengeResponse))
)]
pub async fn captcha(State(state): State<AppState>) -> Result<Json<CaptchaChallengeResponse>, AppError> {
    let seed = Uuid::new_v4().as_u128();
    let left = ((seed % 9) + 1) as i64;
    let right = (((seed / 9) % 9) + 1) as i64;
    let expires_at = Utc::now() + Duration::seconds(CAPTCHA_TTL_SECONDS);
    let claims = CaptchaTokenClaims {
        answer: left + right,
        exp: expires_at.timestamp(),
        nonce: Uuid::new_v4().to_string(),
    };
    let payload = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&claims).map_err(|_| AppError::internal("failed to create captcha"))?,
    );
    let signature = captcha_signature(&state, &payload)?;

    Ok(Json(CaptchaChallengeResponse {
        question: format!("{left} + {right} ="),
        token: format!("{payload}.{signature}"),
        expires_at,
    }))
}

#[utoipa::path(
    get,
    path = "/api/auth/invitations",
    tag = "auth",
    responses((status = 200, body = [InvitationDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_invitations(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<InvitationDto>>, AppError> {
    let rows = sqlx::query_as::<_, EncryptedInvitationRecord>(
        r#"
        SELECT id, invite_ciphertext, expires_at, accepted_by, accepted_at, revoked_at, created_at
        FROM account_invitations
        WHERE created_by = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()
        .map(Json)
}

#[utoipa::path(
    post,
    path = "/api/auth/invitations",
    tag = "auth",
    request_body = CreateInvitationRequest,
    responses((status = 200, body = CreateInvitationResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_invitation(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateInvitationRequest>,
) -> Result<Json<CreateInvitationResponse>, AppError> {
    let invited_email = payload
        .invited_email
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);
    if let Some(email) = invited_email.as_deref() {
        if !email.contains('@') {
            return Err(AppError::bad_request("invited email address is invalid"));
        }
    }

    let expires_in_days = payload.expires_in_days.unwrap_or(14).clamp(1, 90);
    let expires_at = Utc::now() + Duration::days(expires_in_days);
    let raw_token = generate_invite_token();
    let token_blind_index = state
        .crypto
        .blind_index("auth.invitation_token.v1", &raw_token)?;
    let invited_email_blind_index = invited_email
        .as_deref()
        .map(|email| state.crypto.blind_index("users.email.v1", email))
        .transpose()?;
    let private = InvitationPrivateData {
        invited_email,
        note: payload
            .note
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned),
    };
    let invite_ciphertext = state
        .crypto
        .encrypt_json("auth.invitations.v1", &private)?;

    let row = sqlx::query_as::<_, EncryptedInvitationRecord>(
        r#"
        INSERT INTO account_invitations (
          id, created_by, invited_email_blind_index, invite_ciphertext, token_blind_index, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, invite_ciphertext, expires_at, accepted_by, accepted_at, revoked_at, created_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(auth.user.id)
    .bind(invited_email_blind_index)
    .bind(invite_ciphertext)
    .bind(token_blind_index)
    .bind(expires_at)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(CreateInvitationResponse {
        token: raw_token,
        invitation: row.decrypt(&state)?,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/auth/invitations/{invitation_id}",
    tag = "auth",
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn revoke_invitation(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(invitation_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let result = sqlx::query(
        r#"
        UPDATE account_invitations
        SET revoked_at = now()
        WHERE id = $1
          AND created_by = $2
          AND accepted_at IS NULL
          AND revoked_at IS NULL
        "#,
    )
    .bind(invitation_id)
    .bind(auth.user.id)
    .execute(&state.pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::not_found("invitation was not found"));
    }

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/auth/register",
    tag = "auth",
    request_body = RegisterRequest,
    responses((status = 200, body = AuthResponse), (status = 400, body = ErrorResponse), (status = 409, body = ErrorResponse))
)]
pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    verify_captcha(
        &state,
        payload.captcha_token.as_deref(),
        payload.captcha_answer.as_deref(),
    )?;

    let email = payload.email.trim().to_lowercase();
    let display_name = payload.display_name.trim().to_string();

    if !email.contains('@') {
        return Err(AppError::bad_request("email address is invalid"));
    }
    if display_name.is_empty() {
        return Err(AppError::bad_request("display name is required"));
    }

    let password_hash = hash_password(&payload.password)?;
    let email_blind_index = state.crypto.blind_index("users.email.v1", &email)?;
    let profile_ciphertext = state.crypto.encrypt_json(
        "users.profile.v1",
        &UserPrivateData {
            email: email.clone(),
            display_name,
        },
    )?;
    let mut tx = state.pool.begin().await?;

    sqlx::query("SELECT pg_advisory_xact_lock(7182026)")
        .execute(&mut *tx)
        .await?;

    let existing = sqlx::query("SELECT id FROM users WHERE email_blind_index = $1")
        .bind(&email_blind_index)
        .fetch_optional(&mut *tx)
        .await?;
    if existing.is_some() {
        return Err(AppError::conflict("email is already registered"));
    }

    let invitation_id = match payload
        .invite_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(invite_token) => {
            Some(validate_registration_invitation(&state, &mut tx, invite_token, &email_blind_index).await?)
        }
        None => None,
    };

    let active_count: i64 =
        sqlx::query("SELECT COUNT(*) AS count FROM users WHERE is_active = true")
            .fetch_one(&mut *tx)
            .await?
            .try_get("count")?;

    let role = if active_count == 0 {
        "admin"
    } else {
        "member"
    };

    let user = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        INSERT INTO users (id, email_blind_index, profile_ciphertext, password_hash, role, is_active)
        VALUES ($1, $2, $3, $4, $5, true)
        RETURNING id, profile_ciphertext, password_hash, role, is_active
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(email_blind_index)
    .bind(profile_ciphertext)
    .bind(password_hash)
    .bind(role)
    .fetch_one(&mut *tx)
    .await?;

    if let Some(invitation_id) = invitation_id {
        let result = sqlx::query(
            r#"
            UPDATE account_invitations
            SET accepted_by = $1,
                accepted_at = now()
            WHERE id = $2
              AND accepted_at IS NULL
              AND revoked_at IS NULL
              AND expires_at > now()
            "#,
        )
        .bind(user.id)
        .bind(invitation_id)
        .execute(&mut *tx)
        .await?;

        if result.rows_affected() == 0 {
            return Err(AppError::conflict("invitation was already used"));
        }
    }

    tx.commit().await?;

    let user: UserDto = user.decrypt(&state.crypto)?.into();
    let token = create_token(&user, &state)?;
    Ok(Json(AuthResponse { token, user }))
}

fn verify_captcha(
    state: &AppState,
    token: Option<&str>,
    answer: Option<&str>,
) -> Result<(), AppError> {
    let token = token
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::bad_request("captcha challenge is required"))?;
    let answer = answer
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::bad_request("captcha answer is required"))?
        .parse::<i64>()
        .map_err(|_| AppError::bad_request("captcha answer is invalid"))?;

    let (payload, signature) = token
        .split_once('.')
        .ok_or_else(|| AppError::bad_request("captcha challenge is invalid"))?;
    let expected = captcha_signature(state, payload)?;
    if !constant_time_eq(signature.as_bytes(), expected.as_bytes()) {
        return Err(AppError::bad_request("captcha challenge is invalid"));
    }

    let claims: CaptchaTokenClaims = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|_| AppError::bad_request("captcha challenge is invalid"))?,
    )
    .map_err(|_| AppError::bad_request("captcha challenge is invalid"))?;

    if claims.exp < Utc::now().timestamp() {
        return Err(AppError::bad_request("captcha challenge expired"));
    }
    if claims.answer != answer {
        return Err(AppError::bad_request("captcha answer is incorrect"));
    }

    Ok(())
}

async fn validate_registration_invitation(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, Postgres>,
    invite_token: &str,
    email_blind_index: &str,
) -> Result<Uuid, AppError> {
    let token_blind_index = state
        .crypto
        .blind_index("auth.invitation_token.v1", invite_token)?;
    let invitation = sqlx::query_as::<_, RegistrationInvitationRecord>(
        r#"
        SELECT id, invited_email_blind_index, expires_at, accepted_at, revoked_at
        FROM account_invitations
        WHERE token_blind_index = $1
        FOR UPDATE
        "#,
    )
    .bind(token_blind_index)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::bad_request("invitation code is invalid"))?;

    if invitation.revoked_at.is_some() {
        return Err(AppError::bad_request("invitation code was revoked"));
    }
    if invitation.accepted_at.is_some() {
        return Err(AppError::bad_request("invitation code was already used"));
    }
    if invitation.expires_at <= Utc::now() {
        return Err(AppError::bad_request("invitation code expired"));
    }
    if let Some(invited_email_blind_index) = invitation.invited_email_blind_index {
        if invited_email_blind_index != email_blind_index {
            return Err(AppError::bad_request(
                "invitation code is for another email address",
            ));
        }
    }

    Ok(invitation.id)
}

fn generate_invite_token() -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    format!("pp_inv_{}", URL_SAFE_NO_PAD.encode(bytes))
}

fn invitation_status(
    expires_at: DateTime<Utc>,
    accepted_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
) -> String {
    if accepted_at.is_some() {
        "accepted".to_string()
    } else if revoked_at.is_some() {
        "revoked".to_string()
    } else if expires_at <= Utc::now() {
        "expired".to_string()
    } else {
        "active".to_string()
    }
}

fn captcha_signature(state: &AppState, payload: &str) -> Result<String, AppError> {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(state.config.jwt_secret.as_bytes())
        .map_err(|_| AppError::internal("failed to sign captcha"))?;
    mac.update(b"pantrypulse-captcha-v1");
    mac.update(payload.as_bytes());
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .fold(0u8, |diff, (left, right)| diff | (left ^ right))
        == 0
}

#[utoipa::path(
    post,
    path = "/api/auth/login",
    tag = "auth",
    request_body = LoginRequest,
    responses((status = 200, body = AuthResponse), (status = 401, body = ErrorResponse))
)]
pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let email = payload.email.trim().to_lowercase();
    let email_blind_index = state.crypto.blind_index("users.email.v1", &email)?;
    let user = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        SELECT id, profile_ciphertext, password_hash, role, is_active
        FROM users
        WHERE email_blind_index = $1
        "#,
    )
    .bind(email_blind_index)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::unauthorized("invalid email or password"))?;

    let user = user.decrypt(&state.crypto)?;
    if !user.is_active || !verify_password(&payload.password, &user.password_hash)? {
        return Err(AppError::unauthorized("invalid email or password"));
    }

    let user: UserDto = user.into();
    let token = create_token(&user, &state)?;
    Ok(Json(AuthResponse { token, user }))
}

#[utoipa::path(
    get,
    path = "/api/auth/me",
    tag = "auth",
    responses((status = 200, body = UserDto), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn me(auth: AuthenticatedUser) -> Json<UserDto> {
    Json(auth.user)
}
