use axum::{
    extract::{Path, Query, State},
    routing::{get, patch, post},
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
    crypto::KeyScope,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/daily", get(list_daily_meals))
        .route("/", post(create_meal_log))
        .route("/{meal_log_id}", patch(update_meal_log).delete(delete_meal_log))
        .route("/{meal_log_id}/copy", post(copy_meal_log))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateMealLogRequest {
    pub food_id: Uuid,
    pub meal_type: String,
    pub logged_at: Option<DateTime<Utc>>,
    pub serving_multiplier: f64,
    pub pull_from_pantry: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateMealLogRequest {
    pub meal_type: Option<String>,
    pub logged_at: Option<DateTime<Utc>>,
    pub serving_multiplier: Option<f64>,
    pub pull_from_pantry: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct CopyMealLogRequest {
    pub meal_type: Option<String>,
    pub logged_at: Option<DateTime<Utc>>,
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

    Ok(Json(daily_meals_for_user(&state, auth.user.id, date).await?))
}

pub async fn daily_meals_for_user(
    state: &AppState,
    user_id: Uuid,
    date: NaiveDate,
) -> Result<DailyMealsResponse, AppError> {
    let rows = sqlx::query_as::<_, EncryptedMealLogRecord>(
        r#"
        SELECT id, food_id, entry_ciphertext, created_at
        FROM meal_logs
        WHERE user_id = $1 AND logged_date = $2
        ORDER BY created_at DESC
        "#,
    )
    .bind(user_id)
    .bind(date)
    .fetch_all(&state.pool)
    .await?;

    let mut meals = rows
        .into_iter()
        .map(|row| row.decrypt(state))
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

    Ok(DailyMealsResponse {
        date,
        totals,
        meals,
    })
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

#[utoipa::path(
    patch,
    path = "/api/meals/{meal_log_id}",
    tag = "meals",
    request_body = UpdateMealLogRequest,
    responses((status = 200, body = MealLogDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_meal_log(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(meal_log_id): Path<Uuid>,
    Json(payload): Json<UpdateMealLogRequest>,
) -> Result<Json<MealLogDto>, AppError> {
    let current = owned_meal_log(&state, auth.user.id, meal_log_id).await?;
    let meal_type = match payload.meal_type {
        Some(value) => clean_meal_type(&value)?,
        None => current.meal_type.clone(),
    };
    let logged_at = payload.logged_at.unwrap_or(current.logged_at);
    let serving_multiplier = payload
        .serving_multiplier
        .unwrap_or(current.serving_multiplier);
    if serving_multiplier <= 0.0 {
        return Err(AppError::bad_request(
            "serving multiplier must be greater than zero",
        ));
    }

    let entry = if let Some(food_id) = current.food_id {
        let food = accessible_food(&state, auth.user.id, food_id).await?;
        let entry = CreateMealLogEntry {
            food_id: Some(food.id),
            meal_type,
            logged_at: Some(logged_at),
            serving_multiplier,
            food_name_snapshot: food.name.clone(),
            calories: food.calories_per_serving * serving_multiplier,
            protein_g: food.protein_g * serving_multiplier,
            carbs_g: food.carbs_g * serving_multiplier,
            fat_g: food.fat_g * serving_multiplier,
            fiber_g: food.fiber_g * serving_multiplier,
        };

        if payload.pull_from_pantry.unwrap_or(false) {
            consume_food_from_pantry(&state, auth.user.id, &food, serving_multiplier).await?;
        }

        entry
    } else {
        let scale = if current.serving_multiplier > 0.0 {
            serving_multiplier / current.serving_multiplier
        } else {
            1.0
        };
        CreateMealLogEntry {
            food_id: None,
            meal_type,
            logged_at: Some(logged_at),
            serving_multiplier,
            food_name_snapshot: current.food_name_snapshot,
            calories: current.calories * scale,
            protein_g: current.protein_g * scale,
            carbs_g: current.carbs_g * scale,
            fat_g: current.fat_g * scale,
            fiber_g: current.fiber_g * scale,
        }
    };

    Ok(Json(replace_meal_log_for_user(
        &state,
        auth.user.id,
        meal_log_id,
        entry,
    )
    .await?))
}

#[utoipa::path(
    post,
    path = "/api/meals/{meal_log_id}/copy",
    tag = "meals",
    request_body = CopyMealLogRequest,
    responses((status = 200, body = MealLogDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn copy_meal_log(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(meal_log_id): Path<Uuid>,
    Json(payload): Json<CopyMealLogRequest>,
) -> Result<Json<MealLogDto>, AppError> {
    let current = owned_meal_log(&state, auth.user.id, meal_log_id).await?;
    let meal_type = match payload.meal_type {
        Some(value) => clean_meal_type(&value)?,
        None => current.meal_type.clone(),
    };

    if payload.pull_from_pantry.unwrap_or(current.food_id.is_some()) {
        if let Some(food_id) = current.food_id {
            let food = accessible_food(&state, auth.user.id, food_id).await?;
            consume_food_from_pantry(&state, auth.user.id, &food, current.serving_multiplier)
                .await?;
        }
    }

    Ok(Json(
        create_meal_log_for_user(
            &state,
            auth.user.id,
            CreateMealLogEntry {
                food_id: current.food_id,
                meal_type,
                logged_at: payload.logged_at,
                serving_multiplier: current.serving_multiplier,
                food_name_snapshot: current.food_name_snapshot,
                calories: current.calories,
                protein_g: current.protein_g,
                carbs_g: current.carbs_g,
                fat_g: current.fat_g,
                fiber_g: current.fiber_g,
            },
        )
        .await?,
    ))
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
    let entry_ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "meal_logs.entry.v1", &private)?;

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

async fn replace_meal_log_for_user(
    state: &AppState,
    user_id: Uuid,
    meal_log_id: Uuid,
    entry: CreateMealLogEntry,
) -> Result<MealLogDto, AppError> {
    if entry.serving_multiplier <= 0.0 {
        return Err(AppError::bad_request(
            "serving multiplier must be greater than zero",
        ));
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
    let entry_ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "meal_logs.entry.v1", &private)?;

    sqlx::query_as::<_, EncryptedMealLogRecord>(
        r#"
        UPDATE meal_logs
        SET logged_date = $1, entry_ciphertext = $2
        WHERE id = $3 AND user_id = $4
        RETURNING id, food_id, entry_ciphertext, created_at
        "#,
    )
    .bind(logged_at.date_naive())
    .bind(entry_ciphertext)
    .bind(meal_log_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("meal log was not found"))?
    .decrypt(state)
}

async fn owned_meal_log(
    state: &AppState,
    user_id: Uuid,
    meal_log_id: Uuid,
) -> Result<MealLogDto, AppError> {
    sqlx::query_as::<_, EncryptedMealLogRecord>(
        r#"
        SELECT id, food_id, entry_ciphertext, created_at
        FROM meal_logs
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(meal_log_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("meal log was not found"))?
    .decrypt(state)
}

async fn consume_food_from_pantry(
    state: &AppState,
    user_id: Uuid,
    food: &crate::api::foods::FoodDto,
    serving_multiplier: f64,
) -> Result<(), AppError> {
    let _updates = consume_pantry_for_user(
        state,
        user_id,
        &[PantryNeed {
            food_id: Some(food.id),
            name: food.name.clone(),
            quantity: Some(food.serving_size_amount * serving_multiplier),
            quantity_unit: Some(food.serving_size_unit.clone()),
        }],
        1.0,
    )
    .await?;
    Ok(())
}

fn clean_meal_type(value: &str) -> Result<String, AppError> {
    let meal_type = value.trim();
    if meal_type.is_empty() {
        return Err(AppError::bad_request("meal type is required"));
    }
    Ok(meal_type.to_string())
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
