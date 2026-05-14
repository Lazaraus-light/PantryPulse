use axum::{
    extract::{Path, Query, State},
    routing::{get, patch},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_foods).post(create_food))
        .route("/barcode/:barcode", get(find_by_barcode))
        .route("/:food_id/share", patch(share_food))
}

#[derive(Deserialize, IntoParams)]
pub struct FoodSearchQuery {
    pub q: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct CreateFoodRequest {
    pub barcode: Option<String>,
    pub name: String,
    pub brand: Option<String>,
    pub serving_size_amount: f64,
    pub serving_size_unit: String,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: Option<f64>,
    pub sugar_g: Option<f64>,
    pub sodium_mg: Option<f64>,
}

#[derive(Deserialize, ToSchema)]
pub struct ShareFoodRequest {
    pub visibility: String,
    pub household_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FoodDto {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub barcode: Option<String>,
    pub name: String,
    pub brand: Option<String>,
    pub serving_size_amount: f64,
    pub serving_size_unit: String,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub sugar_g: f64,
    pub sodium_mg: f64,
    pub source: String,
    pub visibility: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Serialize)]
struct FoodPrivateData {
    barcode: Option<String>,
    name: String,
    brand: Option<String>,
    serving_size_amount: f64,
    serving_size_unit: String,
    calories_per_serving: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
    sugar_g: f64,
    sodium_mg: f64,
}

#[derive(sqlx::FromRow)]
struct EncryptedFoodRecord {
    id: Uuid,
    household_id: Option<Uuid>,
    food_ciphertext: Vec<u8>,
    source: String,
    visibility: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl EncryptedFoodRecord {
    fn decrypt(self, state: &AppState) -> Result<FoodDto, AppError> {
        let private: FoodPrivateData =
            state.crypto.decrypt_json("foods.private.v1", &self.food_ciphertext)?;

        Ok(FoodDto {
            id: self.id,
            household_id: self.household_id,
            barcode: private.barcode,
            name: private.name,
            brand: private.brand,
            serving_size_amount: private.serving_size_amount,
            serving_size_unit: private.serving_size_unit,
            calories_per_serving: private.calories_per_serving,
            protein_g: private.protein_g,
            carbs_g: private.carbs_g,
            fat_g: private.fat_g,
            fiber_g: private.fiber_g,
            sugar_g: private.sugar_g,
            sodium_mg: private.sodium_mg,
            source: self.source,
            visibility: self.visibility,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/foods",
    tag = "foods",
    params(FoodSearchQuery),
    responses((status = 200, body = [FoodDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_foods(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<FoodSearchQuery>,
) -> Result<Json<Vec<FoodDto>>, AppError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 100) as usize;
    let raw_limit = if has_query(&query.q) { 500 } else { limit as i64 };

    let rows = sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        SELECT id, household_id, food_ciphertext, source, visibility, created_at, updated_at
        FROM foods
        WHERE owner_user_id = $1
            OR visibility = 'instance'
            OR (
                visibility = 'household'
                AND household_id IN (
                    SELECT household_id FROM household_members WHERE user_id = $1
                )
            )
        ORDER BY updated_at DESC
        LIMIT $2
        "#,
    )
    .bind(auth.user.id)
    .bind(raw_limit)
    .fetch_all(&state.pool)
    .await?;

    let mut foods = Vec::new();
    for row in rows {
        let food = row.decrypt(&state)?;
        if matches_food_query(&food, query.q.as_deref()) {
            foods.push(food);
        }
        if foods.len() >= limit {
            break;
        }
    }

    Ok(Json(foods))
}

#[utoipa::path(
    post,
    path = "/api/foods",
    tag = "foods",
    request_body = CreateFoodRequest,
    responses((status = 200, body = FoodDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_food(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateFoodRequest>,
) -> Result<Json<FoodDto>, AppError> {
    let food = create_food_for_user(&state, auth.user.id, payload, "local", None).await?;
    Ok(Json(food))
}

pub async fn create_food_for_user(
    state: &AppState,
    user_id: Uuid,
    payload: CreateFoodRequest,
    visibility: &str,
    household_id: Option<Uuid>,
) -> Result<FoodDto, AppError> {
    validate_food(&payload)?;
    validate_visibility(visibility)?;

    let stored_household_id = if visibility == "household" {
        let household_id =
            household_id.ok_or_else(|| AppError::bad_request("household_id is required"))?;
        ensure_household_member(state, user_id, household_id).await?;
        Some(household_id)
    } else {
        None
    };

    let barcode = payload
        .barcode
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    let barcode_blind_index = barcode
        .as_deref()
        .map(|value| state.crypto.blind_index("foods.barcode.v1", value))
        .transpose()?;
    let private = FoodPrivateData {
        barcode,
        name: payload.name.trim().to_string(),
        brand: payload
            .brand
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned),
        serving_size_amount: payload.serving_size_amount,
        serving_size_unit: payload.serving_size_unit.trim().to_string(),
        calories_per_serving: payload.calories_per_serving,
        protein_g: payload.protein_g,
        carbs_g: payload.carbs_g,
        fat_g: payload.fat_g,
        fiber_g: payload.fiber_g.unwrap_or(0.0),
        sugar_g: payload.sugar_g.unwrap_or(0.0),
        sodium_mg: payload.sodium_mg.unwrap_or(0.0),
    };
    let food_ciphertext = state.crypto.encrypt_json("foods.private.v1", &private)?;

    let food = sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        INSERT INTO foods (
            id, owner_user_id, household_id, barcode_blind_index, food_ciphertext,
            source, visibility, created_by
        )
        VALUES ($1, $2, $3, $4, $5, 'user', $6, $2)
        RETURNING id, household_id, food_ciphertext, source, visibility, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(stored_household_id)
    .bind(barcode_blind_index)
    .bind(food_ciphertext)
    .bind(visibility)
    .fetch_one(&state.pool)
    .await?
    .decrypt(state)?;

    Ok(food)
}

#[utoipa::path(
    get,
    path = "/api/foods/barcode/{barcode}",
    tag = "foods",
    responses((status = 200, body = FoodDto), (status = 404, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn find_by_barcode(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(barcode): Path<String>,
) -> Result<Json<FoodDto>, AppError> {
    let barcode_blind_index = state.crypto.blind_index("foods.barcode.v1", &barcode)?;
    let food = sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        SELECT id, household_id, food_ciphertext, source, visibility, created_at, updated_at
        FROM foods
        WHERE barcode_blind_index = $1
            AND (
                owner_user_id = $2
                OR visibility = 'instance'
                OR (
                    visibility = 'household'
                    AND household_id IN (
                        SELECT household_id FROM household_members WHERE user_id = $2
                    )
                )
            )
        ORDER BY updated_at DESC
        LIMIT 1
        "#,
    )
    .bind(barcode_blind_index)
    .bind(auth.user.id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("barcode was not found locally"))?
    .decrypt(&state)?;

    Ok(Json(food))
}

pub async fn accessible_food(
    state: &AppState,
    user_id: Uuid,
    food_id: Uuid,
) -> Result<FoodDto, AppError> {
    sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        SELECT id, household_id, food_ciphertext, source, visibility, created_at, updated_at
        FROM foods
        WHERE id = $1 AND (
            owner_user_id = $2
            OR visibility = 'instance'
            OR (
                visibility = 'household'
                AND household_id IN (
                    SELECT household_id FROM household_members WHERE user_id = $2
                )
            )
        )
        "#,
    )
    .bind(food_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("food was not found"))?
    .decrypt(state)
}

#[utoipa::path(
    patch,
    path = "/api/foods/{food_id}/share",
    tag = "foods",
    request_body = ShareFoodRequest,
    responses((status = 200, body = FoodDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn share_food(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(food_id): Path<Uuid>,
    Json(payload): Json<ShareFoodRequest>,
) -> Result<Json<FoodDto>, AppError> {
    let visibility = payload.visibility.trim().to_lowercase();
    validate_visibility(&visibility)?;

    if visibility == "household" {
        let household_id = payload
            .household_id
            .ok_or_else(|| AppError::bad_request("household_id is required"))?;
        ensure_household_member(&state, auth.user.id, household_id).await?;
    }
    if visibility == "instance" {
        auth.require_admin()?;
    }

    let row = sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        UPDATE foods
        SET visibility = $1, household_id = $2, updated_at = now()
        WHERE id = $3 AND owner_user_id = $4
        RETURNING id, household_id, food_ciphertext, source, visibility, created_at, updated_at
        "#,
    )
    .bind(&visibility)
    .bind(if visibility == "household" {
        payload.household_id
    } else {
        None
    })
    .bind(food_id)
    .bind(auth.user.id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("food was not found"))?;

    Ok(Json(row.decrypt(&state)?))
}

fn matches_food_query(food: &FoodDto, query: Option<&str>) -> bool {
    let Some(term) = query.map(str::trim).filter(|term| !term.is_empty()) else {
        return true;
    };

    let term = term.to_lowercase();
    food.name.to_lowercase().contains(&term)
        || food
            .brand
            .as_deref()
            .map(|brand| brand.to_lowercase().contains(&term))
            .unwrap_or(false)
        || food
            .barcode
            .as_deref()
            .map(|barcode| barcode.to_lowercase() == term)
            .unwrap_or(false)
}

fn has_query(query: &Option<String>) -> bool {
    query
        .as_deref()
        .map(str::trim)
        .map(|term| !term.is_empty())
        .unwrap_or(false)
}

fn validate_food(payload: &CreateFoodRequest) -> Result<(), AppError> {
    if payload.name.trim().is_empty() {
        return Err(AppError::bad_request("food name is required"));
    }
    if payload.serving_size_amount <= 0.0 {
        return Err(AppError::bad_request("serving size must be greater than zero"));
    }
    if payload.serving_size_unit.trim().is_empty() {
        return Err(AppError::bad_request("serving size unit is required"));
    }
    for (label, value) in [
        ("calories", payload.calories_per_serving),
        ("protein", payload.protein_g),
        ("carbs", payload.carbs_g),
        ("fat", payload.fat_g),
    ] {
        if value < 0.0 {
            return Err(AppError::bad_request(format!("{label} cannot be negative")));
        }
    }
    Ok(())
}

fn validate_visibility(visibility: &str) -> Result<(), AppError> {
    if matches!(visibility, "local" | "household" | "instance") {
        Ok(())
    } else {
        Err(AppError::bad_request(
            "visibility must be local, household, or instance",
        ))
    }
}

async fn ensure_household_member(
    state: &AppState,
    user_id: Uuid,
    household_id: Uuid,
) -> Result<(), AppError> {
    let member_exists: Option<i32> = sqlx::query_scalar(
        r#"
        SELECT 1
        FROM household_members
        WHERE user_id = $1 AND household_id = $2
        "#,
    )
    .bind(user_id)
    .bind(household_id)
    .fetch_optional(&state.pool)
    .await?;

    if member_exists.is_some() {
        Ok(())
    } else {
        Err(AppError::forbidden("household membership is required"))
    }
}
