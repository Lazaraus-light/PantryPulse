use std::collections::BTreeMap;

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::{hash_password, AuthenticatedUser, UserPrivateData},
    api::auth::generate_temporary_password,
    error::{AppError, ErrorResponse},
    health::providers::provider_descriptors,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/settings", get(get_settings).patch(patch_settings))
        .route("/provider-status", get(provider_status))
        .route("/users", get(list_users))
        .route("/users/{user_id}/temporary-password", post(generate_user_temporary_password))
}

#[derive(Serialize, ToSchema)]
pub struct AdminSettingsResponse {
    pub app_mode: String,
    pub registration_mode: String,
    pub allow_public_registration: bool,
    pub feature_defaults: Value,
    pub runtime_settings: BTreeMap<String, Value>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminProviderStatusResponse {
    pub providers: Vec<AdminProviderStatusDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AdminProviderStatusDto {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub enabled: bool,
    pub configured: bool,
    pub available: bool,
    pub status: String,
    pub last_checked_at: Option<DateTime<Utc>>,
    pub admin_notes: Vec<String>,
}

#[derive(Deserialize, IntoParams, ToSchema)]
pub struct AdminUsersQuery {
    pub q: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Serialize, ToSchema)]
pub struct AdminUserDto {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub is_admin: bool,
    pub is_active: bool,
    pub must_change_password: bool,
    pub temporary_password_used_at: Option<DateTime<Utc>>,
    pub password_changed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct AdminUsersResponse {
    pub users: Vec<AdminUserDto>,
}

#[derive(Serialize, ToSchema)]
pub struct AdminTemporaryPasswordResponse {
    pub temporary_password: String,
    pub user: AdminUserDto,
}

#[derive(Deserialize, ToSchema)]
pub struct PatchSettingsRequest {
    pub settings: BTreeMap<String, Value>,
}

#[derive(sqlx::FromRow)]
struct AdminEncryptedUserRecord {
    id: Uuid,
    profile_ciphertext: Vec<u8>,
    role: String,
    is_active: bool,
    must_change_password: bool,
    temporary_password_used_at: Option<DateTime<Utc>>,
    password_changed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl AdminEncryptedUserRecord {
    fn decrypt(self, state: &AppState) -> Result<AdminUserDto, AppError> {
        let private: UserPrivateData =
            state.crypto.decrypt_json("users.profile.v1", &self.profile_ciphertext)?;
        Ok(AdminUserDto {
            id: self.id,
            email: private.email,
            display_name: private.display_name,
            is_admin: self.role == "admin",
            is_active: self.is_active,
            must_change_password: self.must_change_password,
            temporary_password_used_at: self.temporary_password_used_at,
            password_changed_at: self.password_changed_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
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

#[utoipa::path(
    get,
    path = "/api/admin/provider-status",
    tag = "admin",
    responses((status = 200, body = AdminProviderStatusResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn provider_status(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<AdminProviderStatusResponse>, AppError> {
    auth.require_admin()?;

    let mut providers = vec![
        provider_status_item(
            "food_provider_open_food_facts",
            "Open Food Facts",
            "food",
            true,
            true,
            true,
            vec!["Public barcode lookup provider; no local credential is required.".to_string()],
        ),
        provider_status_item(
            "food_providers",
            "Food providers",
            "food",
            true,
            true,
            true,
            vec!["Encrypted local foods are checked before Open Food Facts imports.".to_string()],
        ),
        provider_status_item(
            "ocr",
            "OCR provider",
            "ocr",
            state.config.features.ocr_enabled,
            true,
            state.config.features.ocr_enabled,
            if state.config.features.ocr_enabled {
                vec!["Browser Tesseract OCR and backend review drafts are enabled.".to_string()]
            } else {
                vec!["OCR_ENABLED is false.".to_string()]
            },
        ),
        provider_status_item(
            "ai_provider",
            "AI provider",
            "ai",
            state.config.features.ai_assist_enabled,
            ai_configured(&state),
            state.config.features.ai_assist_enabled && ai_configured(&state),
            ai_notes(&state),
        ),
        provider_status_item(
            "recipe_providers",
            "Recipe providers",
            "recipe",
            state.config.features.recipe_providers_enabled,
            true,
            state.config.features.recipe_providers_enabled,
            if state.config.features.recipe_providers_enabled {
                vec!["External recipe search/import is enabled.".to_string()]
            } else {
                vec!["RECIPE_PROVIDERS_ENABLED is false.".to_string()]
            },
        ),
        provider_status_item(
            "themealdb",
            "TheMealDB",
            "recipe",
            state.config.features.recipe_providers_enabled,
            !state.config.themealdb_api_key.trim().is_empty(),
            state.config.features.recipe_providers_enabled
                && !state.config.themealdb_api_key.trim().is_empty(),
            themealdb_notes(&state),
        ),
    ];

    providers.extend(provider_descriptors(&state.config).into_iter().map(|provider| {
        let configured = provider.configured || provider.supports_sync;
        let available = provider.enabled && configured;
        let mut notes = Vec::new();
        if !provider.enabled {
            notes.push(format!(
                "{} is disabled by runtime configuration.",
                provider.display_name
            ));
        }
        if !provider.configured && !provider.supports_sync {
            notes.push("Provider requires a bridge/export flow that is not configured.".to_string());
        }
        if provider.id == "garmin" {
            notes.push("Garmin OAuth/token storage is not implemented yet.".to_string());
        }
        if provider.id == "health_connect" {
            notes.push("Synced by the PantryPulse Android app (mobile/android).".to_string());
        }
        if provider.id == "samsung_health" {
            notes.push(
                "Developer-only samsung flavor of the Android app (mobile/android); released builds use Health Connect."
                    .to_string(),
            );
        }
        if provider.id == "apple_health" {
            notes.push(
                "iOS bridge scaffold is available under mobile/ios-apple-health-bridge."
                    .to_string(),
            );
        }
        if provider.id == "mock" {
            notes.push("Local validation provider; no external network access is used.".to_string());
        }
        if notes.is_empty() {
            notes.push(provider.privacy_note.to_string());
        }

        AdminProviderStatusDto {
            id: provider.id.to_string(),
            name: provider.display_name.to_string(),
            kind: "health".to_string(),
            enabled: provider.enabled,
            configured,
            available,
            status: status_label(provider.enabled, configured, available),
            last_checked_at: None,
            admin_notes: notes,
        }
    }));

    Ok(Json(AdminProviderStatusResponse { providers }))
}

#[utoipa::path(
    get,
    path = "/api/admin/users",
    tag = "admin",
    params(AdminUsersQuery),
    responses((status = 200, body = AdminUsersResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_users(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<AdminUsersQuery>,
) -> Result<Json<AdminUsersResponse>, AppError> {
    auth.require_admin()?;

    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let rows = sqlx::query_as::<_, AdminEncryptedUserRecord>(
        r#"
        SELECT id, profile_ciphertext, role, is_active, must_change_password,
               temporary_password_used_at, password_changed_at, created_at, updated_at
        FROM users
        ORDER BY created_at DESC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(&state.pool)
    .await?;

    let query_text = query.q.as_deref().map(str::trim).filter(|value| !value.is_empty());
    let mut users = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;

    if let Some(query_text) = query_text {
        let query_text = query_text.to_lowercase();
        users.retain(|user| {
            user.email.to_lowercase().contains(&query_text)
                || user.display_name.to_lowercase().contains(&query_text)
                || user.id.to_string().eq_ignore_ascii_case(&query_text)
        });
    }

    Ok(Json(AdminUsersResponse { users }))
}

#[utoipa::path(
    post,
    path = "/api/admin/users/{user_id}/temporary-password",
    tag = "admin",
    params(("user_id" = Uuid, Path)),
    responses((status = 200, body = AdminTemporaryPasswordResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn generate_user_temporary_password(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(user_id): Path<Uuid>,
) -> Result<Json<AdminTemporaryPasswordResponse>, AppError> {
    auth.require_admin()?;

    let temporary_password = generate_temporary_password();
    let password_hash = hash_password(&temporary_password)?;
    let mut tx = state.pool.begin().await?;
    let updated = sqlx::query_as::<_, AdminEncryptedUserRecord>(
        r#"
        UPDATE users
        SET password_hash = $1,
            must_change_password = true,
            temporary_password_used_at = NULL,
            password_changed_at = NULL,
            sessions_valid_after = now(),
            updated_at = now()
        WHERE id = $2
          AND is_active = true
        RETURNING id, profile_ciphertext, role, is_active, must_change_password,
                  temporary_password_used_at, password_changed_at, created_at, updated_at
        "#,
    )
    .bind(password_hash)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("user was not found"))?;

    sqlx::query(
        r#"
        INSERT INTO audit_logs (actor_user_id, action, metadata)
        VALUES ($1, 'admin.users.temporary_password', jsonb_build_object('user_id', $2::text))
        "#,
    )
    .bind(auth.user.id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(AdminTemporaryPasswordResponse {
        temporary_password,
        user: updated.decrypt(&state)?,
    }))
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

fn provider_status_item(
    id: &str,
    name: &str,
    kind: &str,
    enabled: bool,
    configured: bool,
    available: bool,
    admin_notes: Vec<String>,
) -> AdminProviderStatusDto {
    AdminProviderStatusDto {
        id: id.to_string(),
        name: name.to_string(),
        kind: kind.to_string(),
        enabled,
        configured,
        available,
        status: status_label(enabled, configured, available),
        last_checked_at: None,
        admin_notes,
    }
}

fn status_label(enabled: bool, configured: bool, available: bool) -> String {
    if !enabled {
        "disabled"
    } else if !configured {
        "not configured"
    } else if available {
        "available"
    } else {
        "unavailable"
    }
    .to_string()
}

fn ai_configured(state: &AppState) -> bool {
    match state.config.ai_provider_mode.as_str() {
        "local" => true,
        "custom" => state.config.ai_provider_endpoint.is_some(),
        _ => false,
    }
}

fn ai_notes(state: &AppState) -> Vec<String> {
    if !state.config.features.ai_assist_enabled {
        return vec!["AI_ASSIST_ENABLED is false.".to_string()];
    }
    match state.config.ai_provider_mode.as_str() {
        "local" => vec!["Local AI provider mode is selected.".to_string()],
        "custom" if state.config.ai_provider_endpoint.is_some() => {
            vec!["Custom AI provider endpoint is configured.".to_string()]
        }
        "custom" => vec!["AI_PROVIDER_ENDPOINT is not configured.".to_string()],
        "disabled" => vec!["AI_PROVIDER_MODE is disabled.".to_string()],
        other => vec![format!("AI_PROVIDER_MODE '{other}' is not implemented.")],
    }
}

fn themealdb_notes(state: &AppState) -> Vec<String> {
    if !state.config.features.recipe_providers_enabled {
        return vec!["RECIPE_PROVIDERS_ENABLED is false.".to_string()];
    }
    if state.config.themealdb_api_key.trim().is_empty() {
        return vec!["THEMEALDB_API_KEY is not configured.".to_string()];
    }
    if state.config.themealdb_api_key == "1" {
        return vec!["Using TheMealDB public test key.".to_string()];
    }
    vec!["THEMEALDB_API_KEY is configured.".to_string()]
}

#[cfg(test)]
mod tests {
    use axum::{extract::State, http::StatusCode};
    use sqlx::postgres::PgPoolOptions;
    use uuid::Uuid;

    use super::*;
    use crate::{
        auth::UserDto,
        config::{Config, FeatureFlags, DEFAULT_DEV_DATA_ENCRYPTION_KEY},
    };

    #[tokio::test]
    async fn provider_status_rejects_non_admin_users() {
        let state = test_state();
        let auth = AuthenticatedUser {
            user: UserDto {
                id: Uuid::new_v4(),
                email: "member@example.com".to_string(),
                display_name: "Member".to_string(),
                weight_kg: None,
                height_cm: None,
                body_fat_percent: None,
                birth_year: None,
                sex_for_bmr: None,
                is_admin: false,
                must_change_password: false,
                password_changed_at: None,
                role: None,
            },
        };

        let error = provider_status(State(state), auth)
            .await
            .expect_err("provider status should require admin access");

        assert_eq!(error.status, StatusCode::FORBIDDEN);
        assert_eq!(error.message, "admin access required");
    }

    #[tokio::test]
    async fn provider_status_reports_expected_admin_providers() {
        let state = test_state();
        let auth = AuthenticatedUser {
            user: UserDto {
                id: Uuid::new_v4(),
                email: "admin@example.com".to_string(),
                display_name: "Admin".to_string(),
                weight_kg: None,
                height_cm: None,
                body_fat_percent: None,
                birth_year: None,
                sex_for_bmr: None,
                is_admin: true,
                must_change_password: false,
                password_changed_at: None,
                role: Some("admin".to_string()),
            },
        };

        let response = provider_status(State(state), auth)
            .await
            .expect("admin provider status should succeed")
            .0;
        let provider_ids = response
            .providers
            .iter()
            .map(|provider| provider.id.as_str())
            .collect::<Vec<_>>();

        assert!(provider_ids.contains(&"food_provider_open_food_facts"));
        assert!(provider_ids.contains(&"themealdb"));
        assert!(provider_ids.contains(&"ocr"));
        assert!(provider_ids.contains(&"ai_provider"));
        assert!(provider_ids.contains(&"mock"));
        assert!(provider_ids.contains(&"apple_health"));
        assert!(provider_ids.contains(&"garmin"));
    }

    fn test_state() -> AppState {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://pantrypulse:pantrypulse@localhost:5432/pantrypulse")
            .expect("test pool should be created lazily");
        AppState::new(test_config(), pool).expect("test app state should be valid")
    }

    fn test_config() -> Config {
        Config {
            app_mode: "local".to_string(),
            backend_host: "127.0.0.1".to_string(),
            backend_port: 8080,
            database_url: "postgres://pantrypulse:pantrypulse@localhost:5432/pantrypulse"
                .to_string(),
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
            registration_mode: "first_user_then_invite".to_string(),
            allow_public_registration: false,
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
