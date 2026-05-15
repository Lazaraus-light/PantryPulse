use std::collections::BTreeMap;

use axum::{extract::State, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;

use crate::{
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/settings", get(get_settings).patch(patch_settings))
}

#[derive(Serialize, ToSchema)]
pub struct AdminSettingsResponse {
    pub app_mode: String,
    pub registration_mode: String,
    pub allow_public_registration: bool,
    pub feature_defaults: Value,
    pub runtime_settings: BTreeMap<String, Value>,
}

#[derive(Deserialize, ToSchema)]
pub struct PatchSettingsRequest {
    pub settings: BTreeMap<String, Value>,
}

#[utoipa::path(
    get,
    path = "/api/admin/settings",
    tag = "admin",
    responses((status = 200, body = AdminSettingsResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_settings(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<AdminSettingsResponse>, AppError> {
    auth.require_admin()?;

    let rows: Vec<(String, Value)> = sqlx::query_as("SELECT key, value FROM admin_settings ORDER BY key")
        .fetch_all(&state.pool)
        .await?;
    let runtime_settings = rows.into_iter().collect();

    Ok(Json(AdminSettingsResponse {
        app_mode: state.config.app_mode,
        registration_mode: state.config.registration_mode,
        allow_public_registration: state.config.allow_public_registration,
        feature_defaults: json!(state.config.features),
        runtime_settings,
    }))
}

#[utoipa::path(
    patch,
    path = "/api/admin/settings",
    tag = "admin",
    request_body = PatchSettingsRequest,
    responses((status = 200, body = AdminSettingsResponse), (status = 400, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn patch_settings(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<PatchSettingsRequest>,
) -> Result<Json<AdminSettingsResponse>, AppError> {
    auth.require_admin()?;

    if payload.settings.is_empty() {
        return Err(AppError::bad_request("at least one setting is required"));
    }

    let mut tx = state.pool.begin().await?;
    for (key, value) in payload.settings {
        validate_setting_key(&key)?;
        sqlx::query(
            r#"
            INSERT INTO admin_settings (key, value, updated_by)
            VALUES ($1, $2, $3)
            ON CONFLICT (key) DO UPDATE SET
                value = EXCLUDED.value,
                updated_by = EXCLUDED.updated_by,
                updated_at = now()
            "#,
        )
        .bind(&key)
        .bind(value)
        .bind(auth.user.id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO audit_logs (actor_user_id, action, metadata)
        VALUES ($1, 'admin.settings.patch', '{}'::jsonb)
        "#,
    )
    .bind(auth.user.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    get_settings(State(state), auth).await
}

fn validate_setting_key(key: &str) -> Result<(), AppError> {
    let allowed = [
        "allow_public_registration",
        "registration_mode",
        "ocr_enabled",
        "ai_assist_enabled",
        "ai_provider_mode",
        "federation_enabled",
        "health_connect_enabled",
        "samsung_health_enabled",
        "garmin_enabled",
        "recipe_providers_enabled",
    ];

    if allowed.contains(&key) {
        Ok(())
    } else {
        Err(AppError::bad_request(format!(
            "{key} is not a supported runtime setting"
        )))
    }
}
