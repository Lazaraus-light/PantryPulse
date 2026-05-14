use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;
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

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/me", get(me))
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub display_name: String,
    pub password: String,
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

    let active_count: i64 =
        sqlx::query("SELECT COUNT(*) AS count FROM users WHERE is_active = true")
            .fetch_one(&mut *tx)
            .await?
            .try_get("count")?;

    let role = if active_count == 0 {
        "admin"
    } else if state.config.allow_public_registration {
        "member"
    } else if state.config.registration_mode == "first_user_then_invite" {
        return Err(AppError::forbidden(
            "registration is invite-only after the first active user",
        ));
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

    tx.commit().await?;

    let user: UserDto = user.decrypt(&state.crypto)?.into();
    let token = create_token(&user, &state)?;
    Ok(Json(AuthResponse { token, user }))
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
