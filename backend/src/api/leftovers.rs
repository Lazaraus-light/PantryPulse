use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    api::{
        meals::{create_meal_log_for_user, CreateMealLogEntry, MealLogDto},
        recipes::recipe_planning_data_for_user,
    },
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_leftovers).post(create_leftover))
        .route("/{leftover_id}", axum::routing::patch(update_leftover).delete(delete_leftover))
        .route("/{leftover_id}/log", axum::routing::post(log_leftover))
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateLeftoverRequest {
    pub recipe_id: Uuid,
    pub serving_count: f64,
    pub storage_location: Option<String>,
    pub expires_on: Option<NaiveDate>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct UpdateLeftoverRequest {
    pub remaining_servings: Option<f64>,
    pub storage_location: Option<String>,
    pub expires_on: Option<NaiveDate>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct LogLeftoverRequest {
    pub meal_type: String,
    pub logged_at: Option<DateTime<Utc>>,
    pub servings: f64,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct RecipeLeftoverDto {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub recipe_id: Option<Uuid>,
    pub title: String,
    pub remaining_servings: f64,
    pub original_servings: f64,
    pub storage_location: String,
    pub expires_on: Option<NaiveDate>,
    pub status: String,
    pub notes: Option<String>,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LeftoverLogResponse {
    pub leftover: RecipeLeftoverDto,
    pub meal: MealLogDto,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct LeftoverPrivateData {
    title: String,
    remaining_servings: f64,
    original_servings: f64,
    notes: Option<String>,
    calories_per_serving: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
}

#[derive(sqlx::FromRow)]
struct LeftoverRecord {
    id: Uuid,
    household_id: Option<Uuid>,
    recipe_id: Option<Uuid>,
    storage_location: String,
    status: String,
    expires_on: Option<NaiveDate>,
    leftover_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl LeftoverRecord {
    fn decrypt(self, state: &AppState) -> Result<RecipeLeftoverDto, AppError> {
        let private: LeftoverPrivateData = state
            .crypto
            .decrypt_json("recipe_leftovers.leftover.v1", &self.leftover_ciphertext)?;

        Ok(RecipeLeftoverDto {
            id: self.id,
            household_id: self.household_id,
            recipe_id: self.recipe_id,
            title: private.title,
            remaining_servings: private.remaining_servings,
            original_servings: private.original_servings,
            storage_location: self.storage_location,
            expires_on: self.expires_on,
            status: self.status,
            notes: private.notes,
            calories_per_serving: private.calories_per_serving,
            protein_g: private.protein_g,
            carbs_g: private.carbs_g,
            fat_g: private.fat_g,
            fiber_g: private.fiber_g,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/leftovers",
    tag = "leftovers",
    responses((status = 200, body = [RecipeLeftoverDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_leftovers(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<RecipeLeftoverDto>>, AppError> {
    let records = sqlx::query_as::<_, LeftoverRecord>(
        r#"
        SELECT
          id, household_id, recipe_id, storage_location, status, expires_on,
          leftover_ciphertext, created_at, updated_at
        FROM recipe_leftovers
        WHERE user_id = $1 AND status = 'active'
        ORDER BY expires_on ASC NULLS LAST, updated_at DESC
        "#,
    )
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;

    records
        .into_iter()
        .map(|record| record.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()
        .map(Json)
}

#[utoipa::path(
    post,
    path = "/api/leftovers",
    tag = "leftovers",
    request_body = CreateLeftoverRequest,
    responses((status = 200, body = RecipeLeftoverDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_leftover(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateLeftoverRequest>,
) -> Result<Json<RecipeLeftoverDto>, AppError> {
    let recipe = recipe_planning_data_for_user(&state, auth.user.id, payload.recipe_id).await?;
    let serving_count = valid_positive(payload.serving_count, "leftover servings")?;
    let private = LeftoverPrivateData {
        title: recipe.name,
        remaining_servings: serving_count,
        original_servings: serving_count,
        notes: clean_optional(payload.notes.as_deref()),
        calories_per_serving: recipe.calories_per_serving,
        protein_g: recipe.protein_g,
        carbs_g: recipe.carbs_g,
        fat_g: recipe.fat_g,
        fiber_g: recipe.fiber_g,
    };
    let leftover_ciphertext = state
        .crypto
        .encrypt_json("recipe_leftovers.leftover.v1", &private)?;

    sqlx::query_as::<_, LeftoverRecord>(
        r#"
        INSERT INTO recipe_leftovers (
          id, user_id, household_id, recipe_id, storage_location, status, expires_on, leftover_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5, 'active', $6, $7)
        RETURNING
          id, household_id, recipe_id, storage_location, status, expires_on,
          leftover_ciphertext, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(auth.user.id)
    .bind(recipe.household_id)
    .bind(payload.recipe_id)
    .bind(clean_storage_location(payload.storage_location.as_deref())?)
    .bind(payload.expires_on)
    .bind(leftover_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)
    .map(Json)
}

#[utoipa::path(
    patch,
    path = "/api/leftovers/{leftover_id}",
    tag = "leftovers",
    request_body = UpdateLeftoverRequest,
    responses((status = 200, body = RecipeLeftoverDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_leftover(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(leftover_id): Path<Uuid>,
    Json(payload): Json<UpdateLeftoverRequest>,
) -> Result<Json<RecipeLeftoverDto>, AppError> {
    let current = owned_leftover_record(&state, auth.user.id, leftover_id).await?;
    let mut private: LeftoverPrivateData = state
        .crypto
        .decrypt_json("recipe_leftovers.leftover.v1", &current.leftover_ciphertext)?;

    if let Some(remaining) = payload.remaining_servings {
        private.remaining_servings = valid_nonnegative(remaining, "remaining servings")?;
    }
    if let Some(notes) = payload.notes.as_deref() {
        private.notes = clean_optional(Some(notes));
    }

    let status = payload
        .status
        .as_deref()
        .map(clean_status)
        .transpose()?
        .unwrap_or_else(|| status_for_remaining(private.remaining_servings));
    let leftover_ciphertext = state
        .crypto
        .encrypt_json("recipe_leftovers.leftover.v1", &private)?;

    sqlx::query_as::<_, LeftoverRecord>(
        r#"
        UPDATE recipe_leftovers
        SET storage_location = $1,
            status = $2,
            expires_on = $3,
            leftover_ciphertext = $4,
            updated_at = now()
        WHERE id = $5 AND user_id = $6
        RETURNING
          id, household_id, recipe_id, storage_location, status, expires_on,
          leftover_ciphertext, created_at, updated_at
        "#,
    )
    .bind(
        payload
            .storage_location
            .as_deref()
            .map(|value| clean_storage_location(Some(value)))
            .transpose()?
            .unwrap_or(current.storage_location),
    )
    .bind(status)
    .bind(payload.expires_on.or(current.expires_on))
    .bind(leftover_ciphertext)
    .bind(leftover_id)
    .bind(auth.user.id)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)
    .map(Json)
}

#[utoipa::path(
    delete,
    path = "/api/leftovers/{leftover_id}",
    tag = "leftovers",
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_leftover(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(leftover_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    let result = sqlx::query("DELETE FROM recipe_leftovers WHERE id = $1 AND user_id = $2")
        .bind(leftover_id)
        .bind(auth.user.id)
        .execute(&state.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found("leftover was not found"));
    }
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/leftovers/{leftover_id}/log",
    tag = "leftovers",
    request_body = LogLeftoverRequest,
    responses((status = 200, body = LeftoverLogResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn log_leftover(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(leftover_id): Path<Uuid>,
    Json(payload): Json<LogLeftoverRequest>,
) -> Result<Json<LeftoverLogResponse>, AppError> {
    let current = owned_leftover_record(&state, auth.user.id, leftover_id).await?;
    if current.status != "active" {
        return Err(AppError::bad_request("leftover is not active"));
    }
    let mut private: LeftoverPrivateData = state
        .crypto
        .decrypt_json("recipe_leftovers.leftover.v1", &current.leftover_ciphertext)?;
    let servings = valid_positive(payload.servings, "leftover servings")?;
    if servings > private.remaining_servings + 0.000_001 {
        return Err(AppError::bad_request("leftover servings exceed remaining servings"));
    }

    let meal = create_meal_log_for_user(
        &state,
        auth.user.id,
        CreateMealLogEntry {
            food_id: None,
            meal_type: clean_required(&payload.meal_type, "meal type")?,
            logged_at: payload.logged_at,
            serving_multiplier: servings,
            food_name_snapshot: format!("Leftover: {}", private.title),
            calories: private.calories_per_serving * servings,
            protein_g: private.protein_g * servings,
            carbs_g: private.carbs_g * servings,
            fat_g: private.fat_g * servings,
            fiber_g: private.fiber_g * servings,
        },
    )
    .await?;

    private.remaining_servings = remaining_after_log(private.remaining_servings, servings);
    let status = status_for_remaining(private.remaining_servings);
    let leftover_ciphertext = state
        .crypto
        .encrypt_json("recipe_leftovers.leftover.v1", &private)?;

    let leftover = sqlx::query_as::<_, LeftoverRecord>(
        r#"
        UPDATE recipe_leftovers
        SET status = $1,
            leftover_ciphertext = $2,
            updated_at = now()
        WHERE id = $3 AND user_id = $4
        RETURNING
          id, household_id, recipe_id, storage_location, status, expires_on,
          leftover_ciphertext, created_at, updated_at
        "#,
    )
    .bind(status)
    .bind(leftover_ciphertext)
    .bind(leftover_id)
    .bind(auth.user.id)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)?;

    Ok(Json(LeftoverLogResponse { leftover, meal }))
}

async fn owned_leftover_record(
    state: &AppState,
    user_id: Uuid,
    leftover_id: Uuid,
) -> Result<LeftoverRecord, AppError> {
    sqlx::query_as::<_, LeftoverRecord>(
        r#"
        SELECT
          id, household_id, recipe_id, storage_location, status, expires_on,
          leftover_ciphertext, created_at, updated_at
        FROM recipe_leftovers
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(leftover_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("leftover was not found"))
}

fn clean_required(value: &str, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() {
        Err(AppError::bad_request(format!("{label} is required")))
    } else {
        Ok(value.to_string())
    }
}

fn clean_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn clean_storage_location(value: Option<&str>) -> Result<String, AppError> {
    let value = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("fridge")
        .to_lowercase();
    if matches!(value.as_str(), "fridge" | "freezer" | "pantry" | "other") {
        Ok(value)
    } else {
        Err(AppError::bad_request(
            "storage_location must be fridge, freezer, pantry, or other",
        ))
    }
}

fn clean_status(value: &str) -> Result<String, AppError> {
    let value = value.trim().to_lowercase();
    if matches!(value.as_str(), "active" | "consumed" | "discarded") {
        Ok(value)
    } else {
        Err(AppError::bad_request(
            "status must be active, consumed, or discarded",
        ))
    }
}

fn valid_positive(value: f64, label: &str) -> Result<f64, AppError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(AppError::bad_request(format!("{label} must be greater than zero")))
    }
}

fn valid_nonnegative(value: f64, label: &str) -> Result<f64, AppError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(AppError::bad_request(format!("{label} cannot be negative")))
    }
}

fn remaining_after_log(remaining: f64, logged: f64) -> f64 {
    (remaining - logged).max(0.0)
}

fn status_for_remaining(remaining: f64) -> String {
    if remaining <= 0.000_001 {
        "consumed".to_string()
    } else {
        "active".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{extract::Path, http::StatusCode, Json};
    use sqlx::postgres::PgPoolOptions;

    use crate::{
        auth::{hash_password, AuthenticatedUser, UserDto, UserPrivateData},
        config::{Config, FeatureFlags, DEFAULT_DEV_DATA_ENCRYPTION_KEY},
    };

    #[test]
    fn logging_leftovers_clamps_remaining_at_zero() {
        assert_eq!(remaining_after_log(1.0, 2.0), 0.0);
        assert_eq!(status_for_remaining(0.0), "consumed");
    }

    #[test]
    fn storage_location_accepts_freezer() {
        assert_eq!(clean_storage_location(Some(" freezer ")).unwrap(), "freezer");
        assert!(clean_storage_location(Some("garage")).is_err());
    }

    #[tokio::test]
    async fn leftovers_are_owned_by_the_authenticated_user() {
        let Some(state) = integration_state().await else {
            return;
        };
        let owner = insert_test_user(&state, "leftover-owner").await;
        let other = insert_test_user(&state, "leftover-other").await;
        let recipe_id = insert_test_recipe(&state, owner.id).await;

        let leftover = create_leftover(
            axum::extract::State(state.clone()),
            auth_for(&owner),
            Json(CreateLeftoverRequest {
                recipe_id,
                serving_count: 2.0,
                storage_location: Some("fridge".to_string()),
                expires_on: None,
                notes: None,
            }),
        )
        .await
        .expect("owner should create leftover")
        .0;

        let update_error = match update_leftover(
            axum::extract::State(state.clone()),
            auth_for(&other),
            Path(leftover.id),
            Json(UpdateLeftoverRequest {
                remaining_servings: Some(1.0),
                storage_location: None,
                expires_on: None,
                status: None,
                notes: None,
            }),
        )
        .await
        {
            Ok(_) => panic!("other user should not update owner leftover"),
            Err(error) => error,
        };
        assert_eq!(update_error.status, StatusCode::NOT_FOUND);

        let log_error = match log_leftover(
            axum::extract::State(state.clone()),
            auth_for(&other),
            Path(leftover.id),
            Json(LogLeftoverRequest {
                meal_type: "lunch".to_string(),
                logged_at: None,
                servings: 1.0,
            }),
        )
        .await
        {
            Ok(_) => panic!("other user should not log owner leftover"),
            Err(error) => error,
        };
        assert_eq!(log_error.status, StatusCode::NOT_FOUND);

        let delete_error = match delete_leftover(
            axum::extract::State(state.clone()),
            auth_for(&other),
            Path(leftover.id),
        )
        .await
        {
            Ok(_) => panic!("other user should not delete owner leftover"),
            Err(error) => error,
        };
        assert_eq!(delete_error.status, StatusCode::NOT_FOUND);

        delete_test_user(&state, owner.id).await;
        delete_test_user(&state, other.id).await;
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
            .expect("migrations should run for leftover tests");
        Some(AppState::new(test_config(database_url), pool).expect("test state should be valid"))
    }

    async fn insert_test_user(state: &AppState, label: &str) -> UserDto {
        let id = Uuid::new_v4();
        let email = format!("{label}-{id}@example.com");
        let profile_ciphertext = state
            .crypto
            .encrypt_json(
                "users.profile.v1",
                &UserPrivateData {
                    email: email.clone(),
                    display_name: label.to_string(),
                    weight_kg: None,
                    height_cm: None,
                    body_fat_percent: None,
                    birth_year: None,
                    sex_for_bmr: None,
                },
            )
            .expect("profile should encrypt");
        let email_blind_index = state
            .crypto
            .blind_index("users.email.v1", &email)
            .expect("email should blind-index");

        sqlx::query(
            r#"
            INSERT INTO users (id, email_blind_index, profile_ciphertext, password_hash, role, is_active)
            VALUES ($1, $2, $3, $4, 'member', true)
            "#,
        )
        .bind(id)
        .bind(email_blind_index)
        .bind(profile_ciphertext)
        .bind(hash_password("test-password-123").expect("password should hash"))
        .execute(&state.pool)
        .await
        .expect("test user should insert");

        UserDto {
            id,
            email,
            display_name: label.to_string(),
            weight_kg: None,
            height_cm: None,
            body_fat_percent: None,
            birth_year: None,
            sex_for_bmr: None,
            is_admin: false,
            must_change_password: false,
            password_changed_at: None,
            role: None,
        }
    }

    async fn insert_test_recipe(state: &AppState, user_id: Uuid) -> Uuid {
        let id = Uuid::new_v4();
        let recipe = serde_json::json!({
            "name": "Owner recipe",
            "description": null,
            "servings": 2.0,
            "calories_per_serving": 350.0,
            "protein_g": 24.0,
            "carbs_g": 42.0,
            "fat_g": 10.0,
            "fiber_g": 6.0,
            "ingredients": [],
            "instructions": ["Cook"]
        });
        let ciphertext = state
            .crypto
            .encrypt_json("recipes.recipe.v1", &recipe)
            .expect("recipe should encrypt");
        sqlx::query(
            r#"
            INSERT INTO recipes (id, user_id, visibility, status, recipe_ciphertext)
            VALUES ($1, $2, 'private', 'active', $3)
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(ciphertext)
        .execute(&state.pool)
        .await
        .expect("test recipe should insert");
        id
    }

    async fn delete_test_user(state: &AppState, user_id: Uuid) {
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(user_id)
            .execute(&state.pool)
            .await
            .expect("test user should delete");
    }

    fn auth_for(user: &UserDto) -> AuthenticatedUser {
        AuthenticatedUser { user: user.clone() }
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
