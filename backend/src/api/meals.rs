use axum::{
    extract::{Path, Query, State},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    api::{
        foods::accessible_food,
        pantry::{consume_pantry_for_user, PantryNeed},
    },
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/daily", get(list_daily_meals))
        .route("/", post(create_meal_log))
        .route("/:meal_log_id", delete(delete_meal_log))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateMealLogRequest {
    pub food_id: Uuid,
    pub meal_type: String,
    pub logged_at: Option<DateTime<Utc>>,
    pub serving_multiplier: f64,
    pub pull_from_pantry: Option<bool>,
}

pub struct CreateMealLogEntry {
    pub food_id: Option<Uuid>,
    pub meal_type: String,
    pub logged_at: Option<DateTime<Utc>>,
    pub serving_multiplier: f64,
    pub food_name_snapshot: String,
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
}

#[derive(Deserialize, IntoParams)]
pub struct DailyMealsQuery {
    pub date: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MealLogDto {
    pub id: Uuid,
    pub food_id: Option<Uuid>,
    pub meal_type: String,
    pub logged_at: DateTime<Utc>,
    pub serving_multiplier: f64,
    pub food_name_snapshot: String,
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Serialize)]
struct MealPrivateData {
    meal_type: String,
    logged_at: DateTime<Utc>,
    serving_multiplier: f64,
    food_name_snapshot: String,
    calories: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
}

#[derive(sqlx::FromRow)]
struct EncryptedMealLogRecord {
    id: Uuid,
    food_id: Option<Uuid>,
    entry_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

impl EncryptedMealLogRecord {
    fn decrypt(self, state: &AppState) -> Result<MealLogDto, AppError> {
        let private: MealPrivateData =
            state.crypto.decrypt_json("meal_logs.entry.v1", &self.entry_ciphertext)?;

        Ok(MealLogDto {
            id: self.id,
            food_id: self.food_id,
            meal_type: private.meal_type,
            logged_at: private.logged_at,
            serving_multiplier: private.serving_multiplier,
            food_name_snapshot: private.food_name_snapshot,
            calories: private.calories,
            protein_g: private.protein_g,
            carbs_g: private.carbs_g,
            fat_g: private.fat_g,
            fiber_g: private.fiber_g,
            created_at: self.created_at,
        })
    }
}

#[derive(Default, Serialize, ToSchema)]
pub struct MacroTotals {
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
}

#[derive(Serialize, ToSchema)]
pub struct DailyMealsResponse {
    pub date: NaiveDate,
    pub totals: MacroTotals,
    pub meals: Vec<MealLogDto>,
}

#[utoipa::path(
    get,
    path = "/api/meals/daily",
    tag = "meals",
    params(DailyMealsQuery),
    responses((status = 200, body = DailyMealsResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_daily_meals(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<DailyMealsQuery>,
) -> Result<Json<DailyMealsResponse>, AppError> {
    let date = query.date.unwrap_or_else(|| Utc::now().date_naive());

    let rows = sqlx::query_as::<_, EncryptedMealLogRecord>(
        r#"
        SELECT id, food_id, entry_ciphertext, created_at
        FROM meal_logs
        WHERE user_id = $1 AND logged_date = $2
        ORDER BY created_at DESC
        "#,
    )
    .bind(auth.user.id)
    .bind(date)
    .fetch_all(&state.pool)
    .await?;

    let mut meals = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;
    meals.sort_by(|left, right| right.logged_at.cmp(&left.logged_at));

    let totals = meals.iter().fold(MacroTotals::default(), |mut totals, meal| {
        totals.calories += meal.calories;
        totals.protein_g += meal.protein_g;
        totals.carbs_g += meal.carbs_g;
        totals.fat_g += meal.fat_g;
        totals.fiber_g += meal.fiber_g;
        totals
    });

    Ok(Json(DailyMealsResponse {
        date,
        totals,
        meals,
    }))
}

#[utoipa::path(
    post,
    path = "/api/meals",
    tag = "meals",
    request_body = CreateMealLogRequest,
    responses((status = 200, body = MealLogDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_meal_log(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateMealLogRequest>,
) -> Result<Json<MealLogDto>, AppError> {
    if payload.serving_multiplier <= 0.0 {
        return Err(AppError::bad_request(
            "serving multiplier must be greater than zero",
        ));
    }
    if payload.meal_type.trim().is_empty() {
        return Err(AppError::bad_request("meal type is required"));
    }

    let food = accessible_food(&state, auth.user.id, payload.food_id).await?;
    let multiplier = payload.serving_multiplier;
    let meal = create_meal_log_for_user(
        &state,
        auth.user.id,
        CreateMealLogEntry {
            food_id: Some(food.id),
            meal_type: payload.meal_type.trim().to_string(),
            logged_at: payload.logged_at,
            serving_multiplier: multiplier,
            food_name_snapshot: food.name.clone(),
            calories: food.calories_per_serving * multiplier,
            protein_g: food.protein_g * multiplier,
            carbs_g: food.carbs_g * multiplier,
            fat_g: food.fat_g * multiplier,
            fiber_g: food.fiber_g * multiplier,
        },
    )
    .await?;

    if payload.pull_from_pantry.unwrap_or(true) {
        let _updates = consume_pantry_for_user(
            &state,
            auth.user.id,
            &[PantryNeed {
                food_id: Some(food.id),
                name: food.name,
                quantity: Some(food.serving_size_amount * multiplier),
                quantity_unit: Some(food.serving_size_unit),
            }],
            1.0,
        )
        .await?;
    }

    Ok(Json(meal))
}

pub async fn create_meal_log_for_user(
    state: &AppState,
    user_id: Uuid,
    entry: CreateMealLogEntry,
) -> Result<MealLogDto, AppError> {
    if entry.serving_multiplier <= 0.0 {
        return Err(AppError::bad_request(
            "serving multiplier must be greater than zero",
        ));
    }
    if entry.meal_type.trim().is_empty() {
        return Err(AppError::bad_request("meal type is required"));
    }

    let logged_at = entry.logged_at.unwrap_or_else(Utc::now);
    let private = MealPrivateData {
        meal_type: entry.meal_type.trim().to_string(),
        logged_at,
        serving_multiplier: entry.serving_multiplier,
        food_name_snapshot: entry.food_name_snapshot,
        calories: entry.calories,
        protein_g: entry.protein_g,
        carbs_g: entry.carbs_g,
        fat_g: entry.fat_g,
        fiber_g: entry.fiber_g,
    };
    let entry_ciphertext = state.crypto.encrypt_json("meal_logs.entry.v1", &private)?;

    sqlx::query_as::<_, EncryptedMealLogRecord>(
        r#"
        INSERT INTO meal_logs (
            id, user_id, food_id, logged_date, entry_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, food_id, entry_ciphertext, created_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(entry.food_id)
    .bind(logged_at.date_naive())
    .bind(entry_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(state)
}

#[utoipa::path(
    delete,
    path = "/api/meals/{meal_log_id}",
    tag = "meals",
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_meal_log(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(meal_log_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    let result = sqlx::query("DELETE FROM meal_logs WHERE id = $1 AND user_id = $2")
        .bind(meal_log_id)
        .bind(auth.user.id)
        .execute(&state.pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::not_found("meal log was not found"));
    }

    Ok(axum::http::StatusCode::NO_CONTENT)
}
