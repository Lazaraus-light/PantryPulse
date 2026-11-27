use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post},
    Json, Router,
};
use altcha::{
    create_challenge, verify_solution, CreateChallengeOptions, Payload, VerifySolutionOptions,
};
use base64::{
    engine::general_purpose::{STANDARD as BASE64, URL_SAFE_NO_PAD},
    Engine as _,
};
use chrono::{DateTime, Datelike, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Row};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    audit::write_audit_log,
    auth::{
        bearer_token_from_headers, create_token, decode_token, hash_password, revoke_token,
        verify_password, verify_password_dummy, AuthenticatedUser, EncryptedUserRecord, UserDto, UserPrivateData,
    },
    error::{AppError, ErrorResponse},
    rate_limit::{client_rate_limit_identifier, enforce_rate_limit},
    state::AppState,
};
use serde_json::json;

const ALTCHA_TTL_SECONDS: u64 = 600;
const ALTCHA_COST: u32 = 5_000;
const ALTCHA_COUNTER_MIN: u32 = 5_000;
const ALTCHA_COUNTER_SPREAD: u32 = 5_001;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/altcha", get(altcha_challenge))
        .route("/invitations", get(list_invitations).post(create_invitation))
        .route("/invitations/{invitation_id}", delete(revoke_invitation))
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/password/change", post(change_password))
        .route("/password/reset/request", post(request_password_reset))
        .route("/password/reset/confirm", post(confirm_password_reset))
        .route("/me", get(me).patch(update_profile))
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
    pub altcha: Option<String>,
    pub invite_token: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Deserialize, ToSchema)]
pub struct PasswordResetRequest {
    pub email: String,
}

#[derive(Serialize, ToSchema)]
pub struct PasswordResetRequestResponse {
    pub message: String,
    pub delivery: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub reset_token: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct PasswordResetConfirmRequest {
    pub reset_token: String,
    pub new_password: String,
}

#[derive(Serialize, ToSchema)]
pub struct PasswordUpdateResponse {
    pub user: UserDto,
    /// New session token. Returned after a password change, because the change
    /// ends every existing session, including the one that made the request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateProfileRequest {
    pub display_name: String,
    pub weight_kg: Option<f64>,
    pub height_cm: Option<f64>,
    pub body_fat_percent: Option<f64>,
    pub birth_year: Option<i32>,
    pub sex_for_bmr: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserDto,
}

#[derive(Serialize, ToSchema)]
pub struct AltchaChallengeResponse {
    #[schema(value_type = Object)]
    pub parameters: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false)]
    pub signature: Option<String>,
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

#[derive(sqlx::FromRow)]
struct PasswordResetTokenRecord {
    user_id: Uuid,
    expires_at: DateTime<Utc>,
    used_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    get,
    path = "/api/auth/altcha",
    tag = "auth",
    responses((status = 200, body = AltchaChallengeResponse), (status = 429, body = ErrorResponse))
)]
pub async fn altcha_challenge(
    headers: HeaderMap,
    State(state): State<AppState>,
) -> Result<Json<altcha::Challenge>, AppError> {
    enforce_rate_limit(
        &state,
        "auth.altcha.issue.ip",
        &client_rate_limit_identifier(&headers),
        state.config.auth_altcha_rate_limit_attempts,
    )
    .await?;

    let expires_at = Utc::now() + Duration::seconds(ALTCHA_TTL_SECONDS as i64);
    let seed = Uuid::new_v4().as_u128() as u32;
    let challenge = create_challenge(CreateChallengeOptions {
        algorithm: "PBKDF2/SHA-256".to_string(),
        cost: ALTCHA_COST,
        counter: Some(ALTCHA_COUNTER_MIN + (seed % ALTCHA_COUNTER_SPREAD)),
        expires_at: Some(expires_at.timestamp()),
        hmac_signature_secret: Some(state.config.altcha_hmac_secret.clone()),
        hmac_key_signature_secret: Some(state.config.altcha_hmac_key_secret.clone()),
        ..Default::default()
    })
    .map_err(|_| AppError::internal("failed to create altcha challenge"))?;
    let challenge_token = altcha_challenge_token(&challenge)?;
    store_altcha_challenge(&state, &challenge_token, expires_at).await?;

    Ok(Json(challenge))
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
        validate_email_address(email, "invited email address")?;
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
    let invitation = row.decrypt(&state)?;
    write_audit_log(
        &state.pool,
        Some(auth.user.id),
        "auth.invitation.created",
        json!({
            "created_by": auth.user.id,
            "invitation_id": invitation.id,
            "expires_at": invitation.expires_at,
            "email_scoped": invitation.invited_email.is_some()
        }),
    )
    .await?;

    Ok(Json(CreateInvitationResponse {
        token: raw_token,
        invitation,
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

    write_audit_log(
        &state.pool,
        Some(auth.user.id),
        "auth.invitation.revoked",
        json!({
            "created_by": auth.user.id,
            "invitation_id": invitation_id
        }),
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/auth/register",
    tag = "auth",
    request_body = RegisterRequest,
    responses((status = 200, body = AuthResponse), (status = 400, body = ErrorResponse), (status = 409, body = ErrorResponse), (status = 429, body = ErrorResponse))
)]
pub async fn register(
    headers: HeaderMap,
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    enforce_rate_limit(
        &state,
        "auth.register.ip",
        &client_rate_limit_identifier(&headers),
        state.config.auth_register_rate_limit_attempts,
    )
    .await?;

    let email = payload.email.trim().to_lowercase();
    let display_name = payload.display_name.trim().to_string();

    validate_email_address(&email, "email address")?;
    if display_name.is_empty() {
        return Err(AppError::bad_request("display name is required"));
    }

    let email_blind_index = state.crypto.blind_index("users.email.v1", &email)?;
    let invite_token = payload
        .invite_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    enforce_rate_limit(
        &state,
        "auth.register.email",
        &email_blind_index,
        state.config.auth_register_rate_limit_attempts,
    )
    .await?;
    if let Some(invite_token) = invite_token.as_deref() {
        enforce_rate_limit(
            &state,
            "auth.invitation.token",
            invite_token,
            state.config.auth_invitation_rate_limit_attempts,
        )
        .await?;
    }
    verify_altcha_payload(&state, payload.altcha.as_deref()).await?;

    let password_hash = hash_password(&payload.password)?;
    let profile_ciphertext = state.crypto.encrypt_json(
        "users.profile.v1",
        &UserPrivateData {
            email: email.clone(),
            display_name,
            weight_kg: None,
            height_cm: None,
            body_fat_percent: None,
            birth_year: None,
            sex_for_bmr: None,
        },
    )?;
    let mut tx = state.pool.begin().await?;

    sqlx::query("SELECT pg_advisory_xact_lock(7182026)")
        .execute(&mut *tx)
        .await?;

    let active_count: i64 =
        sqlx::query("SELECT COUNT(*) AS count FROM users WHERE is_active = true")
            .fetch_one(&mut *tx)
            .await?
            .try_get("count")?;

    if registration_requires_invitation(
        &state.config.registration_mode,
        state.config.allow_public_registration,
        active_count,
    ) && invite_token.is_none()
    {
        return Err(AppError::bad_request("invitation code is required"));
    }

    let invitation_id = match invite_token.as_deref() {
        Some(invite_token) => {
            Some(validate_registration_invitation(&state, &mut tx, invite_token, &email_blind_index).await?)
        }
        None => None,
    };

    // Checked only after the invitation, so an invite-only instance doesn't
    // reveal to strangers which email addresses have accounts.
    let existing = sqlx::query("SELECT id FROM users WHERE email_blind_index = $1")
        .bind(&email_blind_index)
        .fetch_optional(&mut *tx)
        .await?;
    if existing.is_some() {
        return Err(AppError::conflict("email is already registered"));
    }

    let role = if active_count == 0 {
        "admin"
    } else {
        "member"
    };

    let user = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        INSERT INTO users (id, email_blind_index, profile_ciphertext, password_hash, role, is_active)
        VALUES ($1, $2, $3, $4, $5, true)
        RETURNING id, profile_ciphertext, password_hash, role, is_active,
                  must_change_password, temporary_password_used_at, password_changed_at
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

    write_audit_log(
        &mut *tx,
        Some(user.id),
        "auth.register",
        json!({
            "user_id": user.id,
            "role": role
        }),
    )
    .await?;

    tx.commit().await?;

    let user: UserDto = user.decrypt(&state.crypto)?.into();
    let token = create_token(&user, &state)?;
    Ok(Json(AuthResponse { token, user }))
}

fn registration_requires_invitation(
    registration_mode: &str,
    allow_public_registration: bool,
    active_count: i64,
) -> bool {
    active_count > 0
        && !(allow_public_registration && registration_mode.trim().eq_ignore_ascii_case("open"))
}

async fn verify_altcha_payload(
    state: &AppState,
    altcha_payload: Option<&str>,
) -> Result<(), AppError> {
    let challenge_token = verify_altcha_payload_with_secrets(
        altcha_payload,
        &state.config.altcha_hmac_secret,
        &state.config.altcha_hmac_key_secret,
    )?;
    claim_altcha_challenge(state, &challenge_token).await
}

fn verify_altcha_payload_with_secrets(
    altcha_payload: Option<&str>,
    hmac_secret: &str,
    hmac_key_secret: &str,
) -> Result<String, AppError> {
    let altcha_payload = altcha_payload
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::bad_request("altcha verification is required"))?;

    let decoded = BASE64
        .decode(altcha_payload)
        .map_err(|_| AppError::bad_request("altcha verification is invalid"))?;
    let payload: Payload = serde_json::from_slice(&decoded)
        .map_err(|_| AppError::bad_request("altcha verification is invalid"))?;
    let result = verify_solution(VerifySolutionOptions {
        hmac_key_signature_secret: Some(hmac_key_secret.to_string()),
        ..VerifySolutionOptions::new(&payload.challenge, &payload.solution, hmac_secret)
    })
    .map_err(|_| AppError::bad_request("altcha verification is invalid"))?;

    if !result.verified {
        let reason = if result.expired {
            "altcha challenge expired"
        } else if result.invalid_signature == Some(true) {
            "altcha challenge signature is invalid"
        } else {
            "altcha solution is invalid"
        };
        return Err(AppError::bad_request(reason));
    }

    altcha_challenge_token(&payload.challenge)
}

fn altcha_challenge_token(challenge: &altcha::Challenge) -> Result<String, AppError> {
    let token = challenge.parameters.nonce.trim();
    if token.is_empty() {
        return Err(AppError::bad_request("altcha verification is invalid"));
    }

    Ok(token.to_string())
}

async fn store_altcha_challenge(
    state: &AppState,
    challenge_token: &str,
    expires_at: DateTime<Utc>,
) -> Result<(), AppError> {
    let challenge_blind_index = state
        .crypto
        .blind_index("auth.altcha_challenge.v1", challenge_token)?;

    sqlx::query(
        r#"
        INSERT INTO auth_altcha_challenges (challenge_blind_index, expires_at)
        VALUES ($1, $2)
        ON CONFLICT (challenge_blind_index) DO NOTHING
        "#,
    )
    .bind(challenge_blind_index)
    .bind(expires_at)
    .execute(&state.pool)
    .await?;

    Ok(())
}

async fn claim_altcha_challenge(state: &AppState, challenge_token: &str) -> Result<(), AppError> {
    let challenge_blind_index = state
        .crypto
        .blind_index("auth.altcha_challenge.v1", challenge_token)?;
    let result = sqlx::query(
        r#"
        UPDATE auth_altcha_challenges
        SET used_at = now()
        WHERE challenge_blind_index = $1
          AND used_at IS NULL
          AND expires_at > now()
        "#,
    )
    .bind(challenge_blind_index)
    .execute(&state.pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::bad_request(
            "altcha challenge was already used or expired",
        ));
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
    format!("pp_inv_{}", URL_SAFE_NO_PAD.encode(random_bytes::<32>()))
}

fn generate_password_reset_token() -> String {
    format!("pp_rst_{}", URL_SAFE_NO_PAD.encode(random_bytes::<32>()))
}

pub(crate) fn generate_temporary_password() -> String {
    format!("pp_tmp_{}", URL_SAFE_NO_PAD.encode(random_bytes::<18>()))
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("operating system RNG is unavailable");
    bytes
}

fn password_reset_request_message() -> String {
    "If an active account matches that email, password reset instructions are available."
        .to_string()
}

fn password_reset_delivery(state: &AppState) -> String {
    if state.config.app_mode.eq_ignore_ascii_case("production") {
        "admin".to_string()
    } else {
        "local_response".to_string()
    }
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

#[utoipa::path(
    post,
    path = "/api/auth/login",
    tag = "auth",
    request_body = LoginRequest,
    responses((status = 200, body = AuthResponse), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse))
)]
pub async fn login(
    headers: HeaderMap,
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    enforce_rate_limit(
        &state,
        "auth.login.ip",
        &client_rate_limit_identifier(&headers),
        state.config.auth_login_rate_limit_attempts,
    )
    .await?;

    let email = payload.email.trim().to_lowercase();
    let email_blind_index = state.crypto.blind_index("users.email.v1", &email)?;
    enforce_rate_limit(
        &state,
        "auth.login.email",
        &email_blind_index,
        state.config.auth_login_rate_limit_attempts,
    )
    .await?;

    let user = match sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        SELECT id, profile_ciphertext, password_hash, role, is_active,
               must_change_password, temporary_password_used_at, password_changed_at
        FROM users
        WHERE email_blind_index = $1
        "#,
    )
    .bind(&email_blind_index)
    .fetch_optional(&state.pool)
    .await?
    {
        Some(user) => user,
        None => {
            verify_password_dummy(&payload.password);
            write_audit_log(
                &state.pool,
                None,
                "auth.login.failure",
                json!({
                    "email_blind_index": email_blind_index,
                    "reason": "not_found"
                }),
            )
            .await?;
            return Err(AppError::unauthorized("invalid email or password"));
        }
    };

    let user = user.decrypt(&state.crypto)?;
    if !user.is_active {
        verify_password_dummy(&payload.password);
        write_audit_log(
            &state.pool,
            Some(user.id),
            "auth.login.failure",
            json!({
                "email_blind_index": email_blind_index,
                "reason": "inactive"
            }),
        )
        .await?;
        return Err(AppError::unauthorized("invalid email or password"));
    }
    if !verify_password(&payload.password, &user.password_hash)? {
        write_audit_log(
            &state.pool,
            Some(user.id),
            "auth.login.failure",
            json!({
                "email_blind_index": email_blind_index,
                "reason": "invalid_password"
            }),
        )
        .await?;
        return Err(AppError::unauthorized("invalid email or password"));
    }
    if user.must_change_password {
        if user.temporary_password_used_at.is_some() {
            write_audit_log(
                &state.pool,
                Some(user.id),
                "auth.login.failure",
                json!({
                    "email_blind_index": email_blind_index,
                    "reason": "temporary_password_already_used"
                }),
            )
            .await?;
            return Err(AppError::unauthorized(
                "temporary password was already used; request a new password reset",
            ));
        }
        mark_temporary_password_used(&state, user.id).await?;
    }

    let user: UserDto = user.into();
    write_audit_log(
        &state.pool,
        Some(user.id),
        "auth.login.success",
        json!({ "user_id": user.id }),
    )
    .await?;
    let token = create_token(&user, &state)?;
    Ok(Json(AuthResponse { token, user }))
}

#[utoipa::path(
    post,
    path = "/api/auth/logout",
    tag = "auth",
    responses((status = 204), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn logout(
    headers: HeaderMap,
    State(state): State<AppState>,
) -> Result<StatusCode, AppError> {
    let token = bearer_token_from_headers(&headers)?;
    let claims = decode_token(token, &state)?;
    revoke_token(&state, &claims).await?;
    let user_id = Uuid::parse_str(&claims.sub).ok();
    write_audit_log(
        &state.pool,
        user_id,
        "auth.logout",
        json!({
            "user_id": claims.sub,
            "jti": claims.jti
        }),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/auth/password/change",
    tag = "auth",
    request_body = ChangePasswordRequest,
    responses((status = 200, body = PasswordUpdateResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn change_password(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<ChangePasswordRequest>,
) -> Result<Json<PasswordUpdateResponse>, AppError> {
    let current = crate::auth::find_user_by_id(&state, auth.user.id).await?;
    if !verify_password(&payload.current_password, &current.password_hash)? {
        return Err(AppError::unauthorized("current password did not match"));
    }
    if verify_password(&payload.new_password, &current.password_hash)? {
        return Err(AppError::bad_request(
            "new password must be different from the current password",
        ));
    }

    let password_hash = hash_password(&payload.new_password)?;
    let updated = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        UPDATE users
        SET password_hash = $1,
            must_change_password = false,
            temporary_password_used_at = NULL,
            password_changed_at = now(),
            sessions_valid_after = now(),
            updated_at = now()
        WHERE id = $2
        RETURNING id, profile_ciphertext, password_hash, role, is_active,
                  must_change_password, temporary_password_used_at, password_changed_at
        "#,
    )
    .bind(password_hash)
    .bind(auth.user.id)
    .fetch_one(&state.pool)
    .await?;
    write_audit_log(
        &state.pool,
        Some(auth.user.id),
        "account.password_changed",
        json!({ "user_id": auth.user.id }),
    )
    .await?;

    let user: UserDto = updated.decrypt(&state.crypto)?.into();
    let token = create_token(&user, &state)?;
    Ok(Json(PasswordUpdateResponse {
        user,
        token: Some(token),
    }))
}

#[utoipa::path(
    post,
    path = "/api/auth/password/reset/request",
    tag = "auth",
    request_body = PasswordResetRequest,
    responses((status = 200, body = PasswordResetRequestResponse), (status = 429, body = ErrorResponse))
)]
pub async fn request_password_reset(
    headers: HeaderMap,
    State(state): State<AppState>,
    Json(payload): Json<PasswordResetRequest>,
) -> Result<Json<PasswordResetRequestResponse>, AppError> {
    enforce_rate_limit(
        &state,
        "auth.password_reset.ip",
        &client_rate_limit_identifier(&headers),
        state.config.auth_login_rate_limit_attempts,
    )
    .await?;

    let email = payload.email.trim().to_lowercase();
    if let Ok(email_blind_index) = state.crypto.blind_index("users.email.v1", &email) {
        enforce_rate_limit(
            &state,
            "auth.password_reset.email",
            &email_blind_index,
            state.config.auth_login_rate_limit_attempts,
        )
        .await?;

        if let Some(user_id) = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM users WHERE email_blind_index = $1 AND is_active = true",
        )
        .bind(email_blind_index)
        .fetch_optional(&state.pool)
        .await?
        {
            let reset_token = generate_password_reset_token();
            let token_blind_index = state
                .crypto
                .blind_index("auth.password_reset_token.v1", &reset_token)?;
            let expires_at = Utc::now() + Duration::minutes(30);
            sqlx::query(
                r#"
                INSERT INTO password_reset_tokens (id, user_id, token_blind_index, purpose, expires_at)
                VALUES ($1, $2, $3, 'self_service', $4)
                "#,
            )
            .bind(Uuid::new_v4())
            .bind(user_id)
            .bind(token_blind_index)
            .bind(expires_at)
            .execute(&state.pool)
            .await?;

            return Ok(Json(PasswordResetRequestResponse {
                message: password_reset_request_message(),
                delivery: password_reset_delivery(&state),
                reset_token: (!state.config.app_mode.eq_ignore_ascii_case("production"))
                    .then_some(reset_token),
            }));
        }
    }

    Ok(Json(PasswordResetRequestResponse {
        message: password_reset_request_message(),
        delivery: password_reset_delivery(&state),
        reset_token: None,
    }))
}

#[utoipa::path(
    post,
    path = "/api/auth/password/reset/confirm",
    tag = "auth",
    request_body = PasswordResetConfirmRequest,
    responses((status = 200, body = PasswordUpdateResponse), (status = 400, body = ErrorResponse))
)]
pub async fn confirm_password_reset(
    State(state): State<AppState>,
    Json(payload): Json<PasswordResetConfirmRequest>,
) -> Result<Json<PasswordUpdateResponse>, AppError> {
    let reset_token = payload.reset_token.trim();
    if reset_token.is_empty() {
        return Err(AppError::bad_request("reset token is required"));
    }

    let password_hash = hash_password(&payload.new_password)?;
    let token_blind_index = state
        .crypto
        .blind_index("auth.password_reset_token.v1", reset_token)?;
    let mut tx = state.pool.begin().await?;
    let token = sqlx::query_as::<_, PasswordResetTokenRecord>(
        r#"
        SELECT user_id, expires_at, used_at
        FROM password_reset_tokens
        WHERE token_blind_index = $1
        FOR UPDATE
        "#,
    )
    .bind(token_blind_index)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::bad_request("reset token is invalid"))?;

    if token.used_at.is_some() {
        return Err(AppError::bad_request("reset token was already used"));
    }
    if token.expires_at <= Utc::now() {
        return Err(AppError::bad_request("reset token expired"));
    }

    let updated = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        UPDATE users
        SET password_hash = $1,
            must_change_password = false,
            temporary_password_used_at = NULL,
            password_changed_at = now(),
            sessions_valid_after = now(),
            updated_at = now()
        WHERE id = $2
          AND is_active = true
        RETURNING id, profile_ciphertext, password_hash, role, is_active,
                  must_change_password, temporary_password_used_at, password_changed_at
        "#,
    )
    .bind(password_hash)
    .bind(token.user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::bad_request("reset token is invalid"))?;

    sqlx::query(
        r#"
        UPDATE password_reset_tokens
        SET used_at = now()
        WHERE user_id = $1
          AND used_at IS NULL
        "#,
    )
    .bind(token.user_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    write_audit_log(
        &state.pool,
        Some(token.user_id),
        "account.password_changed",
        json!({
            "user_id": token.user_id,
            "source": "password_reset"
        }),
    )
    .await?;

    Ok(Json(PasswordUpdateResponse {
        user: updated.decrypt(&state.crypto)?.into(),
        token: None,
    }))
}

async fn mark_temporary_password_used(state: &AppState, user_id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query(
        r#"
        UPDATE users
        SET temporary_password_used_at = now(),
            updated_at = now()
        WHERE id = $1
          AND must_change_password = true
          AND temporary_password_used_at IS NULL
        "#,
    )
    .bind(user_id)
    .execute(&state.pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::unauthorized(
            "temporary password was already used; request a new password reset",
        ));
    }

    Ok(())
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

#[utoipa::path(
    patch,
    path = "/api/auth/me",
    tag = "auth",
    request_body = UpdateProfileRequest,
    responses((status = 200, body = UserDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_profile(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<UpdateProfileRequest>,
) -> Result<Json<UserDto>, AppError> {
    let current = crate::auth::find_user_by_id(&state, auth.user.id).await?;
    let display_name = payload.display_name.trim().to_string();
    if display_name.is_empty() {
        return Err(AppError::bad_request("display name is required"));
    }

    let weight_kg = validate_profile_measure(payload.weight_kg, "weight", 1.0, 500.0)?;
    let height_cm = validate_profile_measure(payload.height_cm, "height", 30.0, 260.0)?;
    let body_fat_percent =
        validate_profile_measure(payload.body_fat_percent, "body fat percentage", 0.0, 80.0)?;
    let birth_year = validate_birth_year(payload.birth_year)?;
    let sex_for_bmr = validate_sex_for_bmr(payload.sex_for_bmr.as_deref())?;
    // Body measurements are health data: without consent they can't be added or
    // changed (unchanged values, such as ones saved before consent existed, pass).
    let measurements_changed = weight_kg != current.weight_kg
        || height_cm != current.height_cm
        || body_fat_percent != current.body_fat_percent
        || birth_year != current.birth_year
        || sex_for_bmr != current.sex_for_bmr;
    if measurements_changed {
        crate::health_consent::require_health_consent(&state, auth.user.id).await?;
    }
    let profile_ciphertext = state.crypto.encrypt_json(
        "users.profile.v1",
        &UserPrivateData {
            email: current.email,
            display_name,
            weight_kg,
            height_cm,
            body_fat_percent,
            birth_year,
            sex_for_bmr,
        },
    )?;

    let updated = sqlx::query_as::<_, EncryptedUserRecord>(
        r#"
        UPDATE users
        SET profile_ciphertext = $1
        WHERE id = $2
        RETURNING id, profile_ciphertext, password_hash, role, is_active,
                  must_change_password, temporary_password_used_at, password_changed_at
        "#,
    )
    .bind(profile_ciphertext)
    .bind(auth.user.id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(updated.decrypt(&state.crypto)?.into()))
}

fn validate_profile_measure(
    value: Option<f64>,
    label: &str,
    min: f64,
    max: f64,
) -> Result<Option<f64>, AppError> {
    match value {
        Some(value) if !value.is_finite() || value < min || value > max => Err(
            AppError::bad_request(format!("{label} is outside the supported range")),
        ),
        Some(value) => Ok(Some(value)),
        None => Ok(None),
    }
}

fn validate_birth_year(value: Option<i32>) -> Result<Option<i32>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let current_year = Utc::now().year();
    let min_year = current_year - 120;
    let max_year = current_year - 13;
    if value < min_year || value > max_year {
        return Err(AppError::bad_request(
            "birth year must represent an age between 13 and 120",
        ));
    }
    Ok(Some(value))
}

fn validate_sex_for_bmr(value: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let normalized = value.to_lowercase();
    if matches!(normalized.as_str(), "male" | "female") {
        Ok(Some(normalized))
    } else {
        Err(AppError::bad_request("sex for BMR formula is not supported"))
    }
}

fn validate_email_address(email: &str, label: &str) -> Result<(), AppError> {
    if is_valid_email_address(email) {
        Ok(())
    } else {
        Err(AppError::bad_request(format!("{label} is invalid")))
    }
}

fn is_valid_email_address(email: &str) -> bool {
    let email = email.trim();
    if email.is_empty()
        || email.len() > 254
        || email
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return false;
    }

    let mut parts = email.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };
    if parts.next().is_some()
        || local.is_empty()
        || domain.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
    {
        return false;
    }

    let local_allowed = |character: char| {
        character.is_ascii_alphanumeric() || "!#$%&'*+/=?^_`{|}~.-".contains(character)
    };
    if !local.chars().all(local_allowed) {
        return false;
    }

    if domain.len() > 253 || !domain.contains('.') {
        return false;
    }
    domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use altcha::{solve_challenge, SolveChallengeOptions};
    use axum::http::StatusCode;
    use sqlx::postgres::PgPoolOptions;

    use crate::config::{Config, FeatureFlags, DEFAULT_DEV_DATA_ENCRYPTION_KEY};

    #[test]
    fn verifies_valid_altcha_payload() {
        let hmac_secret = "test-altcha-secret";
        let hmac_key_secret = "test-altcha-key-secret";
        let challenge = create_challenge(CreateChallengeOptions {
            algorithm: "PBKDF2/SHA-256".to_string(),
            cost: 100,
            counter: Some(100),
            expires_at: Some(Utc::now().timestamp() + 600),
            hmac_signature_secret: Some(hmac_secret.to_string()),
            hmac_key_signature_secret: Some(hmac_key_secret.to_string()),
            ..Default::default()
        })
        .expect("challenge");
        let solution = solve_challenge(SolveChallengeOptions::new(&challenge))
            .expect("solve")
            .expect("solution");
        let payload = Payload {
            challenge,
            solution,
        };
        let encoded = BASE64.encode(serde_json::to_vec(&payload).expect("payload json"));

        assert!(verify_altcha_payload_with_secrets(
            Some(&encoded),
            hmac_secret,
            hmac_key_secret
        )
        .is_ok());
    }

    #[test]
    fn rejects_missing_altcha_payload() {
        let error = verify_altcha_payload_with_secrets(None, "secret", "key").unwrap_err();

        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert_eq!(error.message, "altcha verification is required");
    }

    #[test]
    fn requires_invitation_after_bootstrap_unless_public_registration_is_open() {
        assert!(!registration_requires_invitation(
            "first_user_then_invite",
            false,
            0
        ));
        assert!(!registration_requires_invitation("open", true, 1));
        assert!(registration_requires_invitation(
            "first_user_then_invite",
            false,
            1
        ));
        assert!(registration_requires_invitation("open", false, 1));
        assert!(registration_requires_invitation(
            "first_user_then_invite",
            true,
            1
        ));
    }

    #[test]
    fn validates_profile_measure_ranges() {
        assert!(validate_profile_measure(Some(82.4), "weight", 1.0, 500.0).is_ok());
        assert!(validate_profile_measure(None, "weight", 1.0, 500.0).is_ok());
        assert!(validate_birth_year(Some(Utc::now().year() - 35)).is_ok());
        assert_eq!(
            validate_sex_for_bmr(Some("Female")).expect("supported BMR sex"),
            Some("female".to_string())
        );

        let error = validate_profile_measure(Some(600.0), "weight", 1.0, 500.0)
            .expect_err("out of range weight should fail");
        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert_eq!(error.message, "weight is outside the supported range");

        let error = validate_sex_for_bmr(Some("other"))
            .expect_err("unsupported BMR sex should fail");
        assert_eq!(error.status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn validates_email_address_shape() {
        assert!(is_valid_email_address("tester@example.com"));
        assert!(is_valid_email_address("first.last+tag@example.co.uk"));

        for value in ["@", "a@", "@example.com", "tester@example", "tester example@example.com", "tester..name@example.com", "tester@-example.com"] {
            assert!(
                !is_valid_email_address(value),
                "{value} should not be accepted as an email address"
            );
        }
    }

    #[tokio::test]
    async fn claims_issued_altcha_payload_only_once() {
        let Some(state) = integration_state().await else {
            return;
        };
        let expires_at = Utc::now() + Duration::seconds(600);
        let challenge = create_challenge(CreateChallengeOptions {
            algorithm: "PBKDF2/SHA-256".to_string(),
            cost: 100,
            counter: Some(100),
            expires_at: Some(expires_at.timestamp()),
            hmac_signature_secret: Some(state.config.altcha_hmac_secret.clone()),
            hmac_key_signature_secret: Some(state.config.altcha_hmac_key_secret.clone()),
            ..Default::default()
        })
        .expect("challenge");
        let challenge_token = altcha_challenge_token(&challenge).expect("challenge token");
        store_altcha_challenge(&state, &challenge_token, expires_at)
            .await
            .expect("challenge should store");

        let solution = solve_challenge(SolveChallengeOptions::new(&challenge))
            .expect("solve")
            .expect("solution");
        let encoded = BASE64.encode(
            serde_json::to_vec(&Payload {
                challenge,
                solution,
            })
            .expect("payload json"),
        );

        assert!(verify_altcha_payload(&state, Some(&encoded)).await.is_ok());
        let error = verify_altcha_payload(&state, Some(&encoded))
            .await
            .unwrap_err();
        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert_eq!(error.message, "altcha challenge was already used or expired");
    }

    #[tokio::test]
    async fn enforces_auth_rate_limit_window() {
        let Some(state) = integration_state().await else {
            return;
        };
        let identifier = Uuid::new_v4().to_string();

        enforce_rate_limit(&state, "test.auth.rate", &identifier, 2)
            .await
            .expect("first attempt allowed");
        enforce_rate_limit(&state, "test.auth.rate", &identifier, 2)
            .await
            .expect("second attempt allowed");
        let error = enforce_rate_limit(&state, "test.auth.rate", &identifier, 2)
            .await
            .unwrap_err();

        assert_eq!(error.status, StatusCode::TOO_MANY_REQUESTS);
    }

    async fn integration_state() -> Option<AppState> {
        let database_url = std::env::var("PANTRYPULSE_TEST_DATABASE_URL").ok()?;
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&database_url)
            .await
            .expect("test database should be reachable");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrations should run for auth tests");
        Some(AppState::new(test_config(database_url), pool).expect("test state should be valid"))
    }

    fn test_config(database_url: String) -> Config {
        Config {
            app_mode: "local".to_string(),
            backend_host: "127.0.0.1".to_string(),
            backend_port: 8080,
            database_url,
            data_encryption_key: DEFAULT_DEV_DATA_ENCRYPTION_KEY.to_string(),
            jwt_secret: "test-secret".to_string(),
            jwt_expiration_seconds: 3600,
            cors_allowed_origins: vec!["http://localhost:5173".to_string()],
            max_request_body_bytes: 5 * 1024 * 1024,
            altcha_hmac_secret: "test-altcha-secret".to_string(),
            altcha_hmac_key_secret: "test-altcha-key-secret".to_string(),
            auth_rate_limit_window_seconds: 300,
            auth_register_rate_limit_attempts: 10,
            auth_login_rate_limit_attempts: 10,
            auth_altcha_rate_limit_attempts: 60,
            auth_invitation_rate_limit_attempts: 10,
            barcode_lookup_rate_limit_attempts: 120,
            ocr_draft_rate_limit_attempts: 30,
            ai_draft_rate_limit_attempts: 20,
            external_recipe_rate_limit_attempts: 60,
            health_sample_rate_limit_attempts: 120,
            health_sync_rate_limit_attempts: 20,
            account_export_rate_limit_attempts: 10,
            account_import_rate_limit_attempts: 5,
            run_migrations: false,
            registration_mode: "open".to_string(),
            allow_public_registration: true,
            features: FeatureFlags {
                federation_enabled: false,
                health_connect_enabled: true,
                samsung_health_enabled: true,
                apple_health_enabled: true,
                garmin_enabled: false,
                ocr_enabled: true,
                ai_assist_enabled: false,
                recipe_providers_enabled: true,
            },
            ai_provider_mode: "disabled".to_string(),
            ai_provider_endpoint: None,
            themealdb_api_key: "1".to_string(),
        }
    }
}
