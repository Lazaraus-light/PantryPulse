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
    crypto::KeyScope,
    error::{AppError, ErrorResponse},
    rate_limit::enforce_rate_limit,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_foods).post(create_food))
        .route("/barcode/{barcode}/lookup", get(lookup_barcode))
        .route("/barcode/{barcode}", get(find_by_barcode))
        .route("/{food_id}/favorite", patch(set_favorite))
        .route("/{food_id}/share", patch(share_food))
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

#[derive(Deserialize, ToSchema)]
pub struct FavoriteFoodRequest {
    pub favorite: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BarcodeLookupResponse {
    pub barcode: String,
    pub source: String,
    pub food: Option<FoodDto>,
    pub draft: Option<CreateFoodRequest>,
    pub message: String,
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
    pub is_favorite: bool,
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
    is_favorite: bool,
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
            is_favorite: self.is_favorite,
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
        SELECT
            f.id,
            f.household_id,
            f.food_ciphertext,
            f.source,
            f.visibility,
            EXISTS (
                SELECT 1 FROM food_favorites fav
                WHERE fav.user_id = $1 AND fav.food_id = f.id
            ) AS is_favorite,
            f.created_at,
            f.updated_at
        FROM foods f
        WHERE f.owner_user_id = $1
            OR f.visibility = 'instance'
            OR (
                f.visibility = 'household'
                AND f.household_id IN (
                    SELECT household_id FROM household_members WHERE user_id = $1
                )
            )
        ORDER BY f.updated_at DESC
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
    let food_ciphertext = state.crypto.encrypt_json(
        food_key_scope(user_id, visibility, stored_household_id),
        "foods.private.v1",
        &private,
    )?;

    let food = sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        INSERT INTO foods (
            id, owner_user_id, household_id, barcode_blind_index, food_ciphertext,
            source, visibility, created_by
        )
        VALUES ($1, $2, $3, $4, $5, 'user', $6, $2)
        RETURNING id, household_id, food_ciphertext, source, visibility, false AS is_favorite, created_at, updated_at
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
    responses((status = 200, body = FoodDto), (status = 404, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn find_by_barcode(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(barcode): Path<String>,
) -> Result<Json<FoodDto>, AppError> {
    enforce_rate_limit(
        &state,
        "foods.barcode.find.user",
        &auth.user.id.to_string(),
        state.config.barcode_lookup_rate_limit_attempts,
    )
    .await?;

    let food = find_accessible_food_by_barcode(&state, auth.user.id, &barcode)
        .await?
        .ok_or_else(|| AppError::not_found("barcode was not found locally"))?;

    Ok(Json(food))
}

#[utoipa::path(
    get,
    path = "/api/foods/barcode/{barcode}/lookup",
    tag = "foods",
    responses((status = 200, body = BarcodeLookupResponse), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn lookup_barcode(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(barcode): Path<String>,
) -> Result<Json<BarcodeLookupResponse>, AppError> {
    enforce_rate_limit(
        &state,
        "foods.barcode.lookup.user",
        &auth.user.id.to_string(),
        state.config.barcode_lookup_rate_limit_attempts,
    )
    .await?;

    let barcode = normalize_lookup_barcode(&barcode)?;

    if let Some(food) = find_accessible_food_by_barcode(&state, auth.user.id, &barcode).await? {
        return Ok(Json(BarcodeLookupResponse {
            barcode,
            source: "local".to_string(),
            food: Some(food),
            draft: None,
            message: "Found in local PantryPulse foods.".to_string(),
        }));
    }

    match lookup_open_food_facts(&state.http, &barcode).await {
        Ok(Some(draft)) => Ok(Json(BarcodeLookupResponse {
            barcode,
            source: "open_food_facts".to_string(),
            food: None,
            draft: Some(draft),
            message: "Found in Open Food Facts. Review before saving.".to_string(),
        })),
        Ok(None) => Ok(Json(BarcodeLookupResponse {
            barcode,
            source: "not_found".to_string(),
            food: None,
            draft: None,
            message: "Barcode was not found locally or in Open Food Facts.".to_string(),
        })),
        Err(error) => {
            tracing::warn!(?error, "Open Food Facts lookup failed");
            Ok(Json(BarcodeLookupResponse {
                barcode,
                source: "not_found".to_string(),
                food: None,
                draft: None,
                message: "Local lookup missed and Open Food Facts was unavailable.".to_string(),
            }))
        }
    }
}

async fn find_accessible_food_by_barcode(
    state: &AppState,
    user_id: Uuid,
    barcode: &str,
) -> Result<Option<FoodDto>, AppError> {
    let barcode_blind_index = state.crypto.blind_index("foods.barcode.v1", &barcode)?;
    let food = sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        SELECT
            f.id,
            f.household_id,
            f.food_ciphertext,
            f.source,
            f.visibility,
            EXISTS (
                SELECT 1 FROM food_favorites fav
                WHERE fav.user_id = $2 AND fav.food_id = f.id
            ) AS is_favorite,
            f.created_at,
            f.updated_at
        FROM foods f
        WHERE f.barcode_blind_index = $1
            AND (
                f.owner_user_id = $2
                OR f.visibility = 'instance'
                OR (
                    f.visibility = 'household'
                    AND f.household_id IN (
                        SELECT household_id FROM household_members WHERE user_id = $2
                    )
                )
            )
        ORDER BY f.updated_at DESC
        LIMIT 1
        "#,
    )
    .bind(barcode_blind_index)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?;

    food.map(|row| row.decrypt(state)).transpose()
}

/// EAN/UPC/GTIN barcodes are 6 to 20 digits. Anything else is rejected before
/// it is placed in the Open Food Facts URL path.
fn normalize_lookup_barcode(raw: &str) -> Result<String, AppError> {
    let barcode: String = raw.chars().filter(|character| !character.is_whitespace()).collect();
    if barcode.is_empty() {
        return Err(AppError::bad_request("barcode is required"));
    }
    if !(6..=20).contains(&barcode.len()) || !barcode.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(AppError::bad_request("barcode must be 6 to 20 digits"));
    }
    Ok(barcode)
}

async fn lookup_open_food_facts(
    http: &reqwest::Client,
    barcode: &str,
) -> Result<Option<CreateFoodRequest>, reqwest::Error> {
    let fields = [
        "product_name",
        "brands",
        "serving_quantity",
        "serving_size",
        "nutriments",
    ]
    .join(",");
    let url = format!(
        "https://world.openfoodfacts.org/api/v2/product/{barcode}.json?fields={fields}"
    );

    let response = http
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .json::<OpenFoodFactsResponse>()
        .await?;

    Ok(open_food_facts_draft(barcode, response))
}

fn open_food_facts_draft(
    barcode: &str,
    response: OpenFoodFactsResponse,
) -> Option<CreateFoodRequest> {
    let product = response.product.filter(|_| response.status == Some(1))?;
    let (serving_size_amount, serving_size_unit) = product.serving();
    let nutriments = product.nutriments.unwrap_or_default();
    let (serving_size_amount, serving_size_unit) =
        normalize_serving_for_nutrition(serving_size_amount, serving_size_unit, &nutriments);

    Some(CreateFoodRequest {
        barcode: Some(barcode.to_string()),
        name: product
            .product_name
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| format!("Barcode {barcode}")),
        brand: product.brands.filter(|value| !value.trim().is_empty()),
        serving_size_amount,
        serving_size_unit: serving_size_unit.clone(),
        calories_per_serving: nutriments.value_per_serving(
            nutriments.energy_kcal_serving,
            nutriments.energy_kcal_100g,
            serving_size_amount,
            &serving_size_unit,
        ),
        protein_g: nutriments.value_per_serving(
            nutriments.proteins_serving,
            nutriments.proteins_100g,
            serving_size_amount,
            &serving_size_unit,
        ),
        carbs_g: nutriments.value_per_serving(
            nutriments.carbohydrates_serving,
            nutriments.carbohydrates_100g,
            serving_size_amount,
            &serving_size_unit,
        ),
        fat_g: nutriments.value_per_serving(
            nutriments.fat_serving,
            nutriments.fat_100g,
            serving_size_amount,
            &serving_size_unit,
        ),
        fiber_g: Some(nutriments.value_per_serving(
            nutriments.fiber_serving,
            nutriments.fiber_100g,
            serving_size_amount,
            &serving_size_unit,
        )),
        sugar_g: Some(nutriments.value_per_serving(
            nutriments.sugars_serving,
            nutriments.sugars_100g,
            serving_size_amount,
            &serving_size_unit,
        )),
        sodium_mg: Some(nutriments.sodium_mg_per_serving(
            serving_size_amount,
            &serving_size_unit,
        )),
    })
}

#[derive(Debug, Deserialize)]
struct OpenFoodFactsResponse {
    status: Option<u8>,
    product: Option<OpenFoodFactsProduct>,
}

#[derive(Debug, Deserialize)]
struct OpenFoodFactsProduct {
    product_name: Option<String>,
    brands: Option<String>,
    serving_quantity: Option<f64>,
    serving_size: Option<String>,
    nutriments: Option<OpenFoodFactsNutriments>,
}

impl OpenFoodFactsProduct {
    fn serving(&self) -> (f64, String) {
        if let Some(quantity) = self.serving_quantity.filter(|value| *value > 0.0) {
            return (quantity, serving_unit(self.serving_size.as_deref()).unwrap_or("g".to_string()));
        }

        self.serving_size
            .as_deref()
            .and_then(parse_amount_and_unit)
            .unwrap_or((1.0, "serving".to_string()))
    }
}

#[derive(Debug, Default, Deserialize)]
struct OpenFoodFactsNutriments {
    #[serde(rename = "energy-kcal_serving")]
    energy_kcal_serving: Option<f64>,
    #[serde(rename = "energy-kcal_100g")]
    energy_kcal_100g: Option<f64>,
    proteins_serving: Option<f64>,
    proteins_100g: Option<f64>,
    carbohydrates_serving: Option<f64>,
    carbohydrates_100g: Option<f64>,
    fat_serving: Option<f64>,
    fat_100g: Option<f64>,
    fiber_serving: Option<f64>,
    fiber_100g: Option<f64>,
    sugars_serving: Option<f64>,
    sugars_100g: Option<f64>,
    sodium_serving: Option<f64>,
    sodium_100g: Option<f64>,
    salt_serving: Option<f64>,
    salt_100g: Option<f64>,
}

impl OpenFoodFactsNutriments {
    fn value_per_serving(
        &self,
        serving_value: Option<f64>,
        per_100g_value: Option<f64>,
        serving_size_amount: f64,
        serving_size_unit: &str,
    ) -> f64 {
        serving_value
            .or_else(|| {
                per_100g_value.map(|value| {
                    scale_100g_value(value, serving_size_amount, serving_size_unit)
                })
            })
            .unwrap_or(0.0)
    }

    fn sodium_mg_per_serving(&self, serving_size_amount: f64, serving_size_unit: &str) -> f64 {
        if let Some(grams) = self.sodium_serving {
            return grams * 1000.0;
        }
        if let Some(grams) = self.sodium_100g {
            return scale_100g_value(grams, serving_size_amount, serving_size_unit) * 1000.0;
        }
        if let Some(grams) = self.salt_serving {
            return grams * 393.4;
        }
        if let Some(grams) = self.salt_100g {
            return scale_100g_value(grams, serving_size_amount, serving_size_unit) * 393.4;
        }
        0.0
    }

    fn has_100g_values(&self) -> bool {
        self.energy_kcal_100g
            .or(self.proteins_100g)
            .or(self.carbohydrates_100g)
            .or(self.fat_100g)
            .or(self.fiber_100g)
            .or(self.sugars_100g)
            .or(self.sodium_100g)
            .or(self.salt_100g)
            .is_some()
    }

    fn has_serving_values(&self) -> bool {
        self.energy_kcal_serving
            .or(self.proteins_serving)
            .or(self.carbohydrates_serving)
            .or(self.fat_serving)
            .or(self.fiber_serving)
            .or(self.sugars_serving)
            .or(self.sodium_serving)
            .or(self.salt_serving)
            .is_some()
    }
}

fn normalize_serving_for_nutrition(
    serving_size_amount: f64,
    serving_size_unit: String,
    nutriments: &OpenFoodFactsNutriments,
) -> (f64, String) {
    if serving_size_amount == 1.0
        && serving_size_unit == "serving"
        && nutriments.has_100g_values()
        && !nutriments.has_serving_values()
    {
        return (100.0, "g".to_string());
    }

    (serving_size_amount, serving_size_unit)
}

fn scale_100g_value(value: f64, serving_size_amount: f64, serving_size_unit: &str) -> f64 {
    if is_gram_unit(serving_size_unit) {
        value * serving_size_amount / 100.0
    } else {
        value
    }
}

fn is_gram_unit(unit: &str) -> bool {
    matches!(unit.trim().to_lowercase().as_str(), "g" | "gram" | "grams")
}

fn parse_amount_and_unit(value: &str) -> Option<(f64, String)> {
    let amount = first_number(value)?;
    let unit = serving_unit(Some(value)).unwrap_or_else(|| "serving".to_string());
    Some((amount, unit))
}

fn serving_unit(value: Option<&str>) -> Option<String> {
    let value = value?;
    value
        .split_whitespace()
        .find(|part| part.chars().any(|ch| ch.is_ascii_alphabetic()))
        .map(|unit| unit.trim_matches(|ch: char| !ch.is_ascii_alphabetic()))
        .filter(|unit| !unit.is_empty())
        .map(ToOwned::to_owned)
}

fn first_number(input: &str) -> Option<f64> {
    let mut number = String::new();
    let mut seen_digit = false;
    for ch in input.chars() {
        if ch.is_ascii_digit() || (ch == '.' && seen_digit) {
            number.push(ch);
            if ch.is_ascii_digit() {
                seen_digit = true;
            }
        } else if seen_digit {
            break;
        }
    }

    number.parse::<f64>().ok()
}

pub async fn accessible_food(
    state: &AppState,
    user_id: Uuid,
    food_id: Uuid,
) -> Result<FoodDto, AppError> {
    sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        SELECT
            f.id,
            f.household_id,
            f.food_ciphertext,
            f.source,
            f.visibility,
            EXISTS (
                SELECT 1 FROM food_favorites fav
                WHERE fav.user_id = $2 AND fav.food_id = f.id
            ) AS is_favorite,
            f.created_at,
            f.updated_at
        FROM foods f
        WHERE f.id = $1 AND (
            f.owner_user_id = $2
            OR f.visibility = 'instance'
            OR (
                f.visibility = 'household'
                AND f.household_id IN (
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
    path = "/api/foods/{food_id}/favorite",
    tag = "foods",
    request_body = FavoriteFoodRequest,
    responses((status = 200, body = FoodDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn set_favorite(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(food_id): Path<Uuid>,
    Json(payload): Json<FavoriteFoodRequest>,
) -> Result<Json<FoodDto>, AppError> {
    accessible_food(&state, auth.user.id, food_id).await?;

    if payload.favorite {
        sqlx::query(
            r#"
            INSERT INTO food_favorites (user_id, food_id)
            VALUES ($1, $2)
            ON CONFLICT (user_id, food_id) DO NOTHING
            "#,
        )
        .bind(auth.user.id)
        .bind(food_id)
        .execute(&state.pool)
        .await?;
    } else {
        sqlx::query(
            r#"
            DELETE FROM food_favorites
            WHERE user_id = $1 AND food_id = $2
            "#,
        )
        .bind(auth.user.id)
        .bind(food_id)
        .execute(&state.pool)
        .await?;
    }

    Ok(Json(accessible_food(&state, auth.user.id, food_id).await?))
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

    let household_id = payload.household_id.filter(|_| visibility == "household");
    let mut tx = state.pool.begin().await?;
    let food_ciphertext: Vec<u8> = sqlx::query_scalar(
        "SELECT food_ciphertext FROM foods WHERE id = $1 AND owner_user_id = $2 FOR UPDATE",
    )
    .bind(food_id)
    .bind(auth.user.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("food was not found"))?;
    // Who can see the food decides whose key protects it.
    let food_ciphertext = state.crypto.reencrypt(
        food_key_scope(auth.user.id, &visibility, household_id),
        "foods.private.v1",
        &food_ciphertext,
    )?;

    let row = sqlx::query_as::<_, EncryptedFoodRecord>(
        r#"
        UPDATE foods
        SET visibility = $1, household_id = $2, food_ciphertext = $5, updated_at = now()
        WHERE id = $3 AND owner_user_id = $4
        RETURNING
            id,
            household_id,
            food_ciphertext,
            source,
            visibility,
            EXISTS (
                SELECT 1 FROM food_favorites fav
                WHERE fav.user_id = $4 AND fav.food_id = id
            ) AS is_favorite,
            created_at,
            updated_at
        "#,
    )
    .bind(&visibility)
    .bind(household_id)
    .bind(food_id)
    .bind(auth.user.id)
    .bind(food_ciphertext)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(Json(row.decrypt(&state)?))
}

/// Foods shared with a household or with everyone on the server outlive their
/// owner's account, so they are not protected with the owner's key.
pub(crate) fn food_key_scope(owner: Uuid, visibility: &str, household_id: Option<Uuid>) -> KeyScope {
    if visibility == "instance" {
        KeyScope::Instance
    } else {
        KeyScope::shared(owner, visibility, household_id)
    }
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

#[cfg(test)]
mod tests {
    #[test]
    fn lookup_barcodes_must_be_digits() {
        assert_eq!(super::normalize_lookup_barcode(" 7038010 069307 ").unwrap(), "7038010069307");
        for bad in ["", "12345", "../../api?x=1", "7038010069307.json", "1".repeat(21).as_str()] {
            assert!(super::normalize_lookup_barcode(bad).is_err(), "{bad:?}");
        }
    }

    use super::*;

    #[test]
    fn maps_open_food_facts_serving_nutrition_to_import_draft() {
        let draft = open_food_facts_draft(
            "1234567890123",
            OpenFoodFactsResponse {
                status: Some(1),
                product: Some(OpenFoodFactsProduct {
                    product_name: Some("Greek yogurt".to_string()),
                    brands: Some("Local Dairy".to_string()),
                    serving_quantity: Some(170.0),
                    serving_size: Some("170 g".to_string()),
                    nutriments: Some(OpenFoodFactsNutriments {
                        energy_kcal_serving: Some(120.0),
                        proteins_serving: Some(18.0),
                        carbohydrates_serving: Some(7.0),
                        fat_serving: Some(2.0),
                        fiber_serving: Some(0.0),
                        sugars_serving: Some(6.0),
                        sodium_serving: Some(0.08),
                        ..Default::default()
                    }),
                }),
            },
        )
        .expect("draft should be created");

        assert_eq!(draft.barcode.as_deref(), Some("1234567890123"));
        assert_eq!(draft.name, "Greek yogurt");
        assert_eq!(draft.brand.as_deref(), Some("Local Dairy"));
        assert_eq!(draft.serving_size_amount, 170.0);
        assert_eq!(draft.serving_size_unit, "g");
        assert_eq!(draft.calories_per_serving, 120.0);
        assert_eq!(draft.protein_g, 18.0);
        assert_eq!(draft.carbs_g, 7.0);
        assert_eq!(draft.fat_g, 2.0);
        assert_eq!(draft.sodium_mg, Some(80.0));
    }

    #[test]
    fn maps_open_food_facts_100g_values_when_serving_values_are_missing() {
        let draft = open_food_facts_draft(
            "555",
            OpenFoodFactsResponse {
                status: Some(1),
                product: Some(OpenFoodFactsProduct {
                    product_name: Some("Oats".to_string()),
                    brands: None,
                    serving_quantity: None,
                    serving_size: Some("50 g".to_string()),
                    nutriments: Some(OpenFoodFactsNutriments {
                        energy_kcal_100g: Some(380.0),
                        proteins_100g: Some(13.0),
                        carbohydrates_100g: Some(67.0),
                        fat_100g: Some(7.0),
                        fiber_100g: Some(10.0),
                        sugars_100g: Some(1.0),
                        salt_100g: Some(1.0),
                        ..Default::default()
                    }),
                }),
            },
        )
        .expect("draft should be created");

        assert_eq!(draft.serving_size_amount, 50.0);
        assert_eq!(draft.serving_size_unit, "g");
        assert_eq!(draft.calories_per_serving, 190.0);
        assert_eq!(draft.protein_g, 6.5);
        assert_eq!(draft.carbs_g, 33.5);
        assert_eq!(draft.fat_g, 3.5);
        assert_eq!(draft.fiber_g, Some(5.0));
        assert_eq!(draft.sugar_g, Some(0.5));
        assert!((draft.sodium_mg.unwrap_or_default() - 196.7).abs() < 0.0001);
    }

    #[test]
    fn uses_100g_serving_when_only_100g_values_exist() {
        let draft = open_food_facts_draft(
            "777",
            OpenFoodFactsResponse {
                status: Some(1),
                product: Some(OpenFoodFactsProduct {
                    product_name: Some("Rice".to_string()),
                    brands: None,
                    serving_quantity: None,
                    serving_size: None,
                    nutriments: Some(OpenFoodFactsNutriments {
                        energy_kcal_100g: Some(360.0),
                        proteins_100g: Some(7.0),
                        carbohydrates_100g: Some(78.0),
                        fat_100g: Some(1.0),
                        ..Default::default()
                    }),
                }),
            },
        )
        .expect("draft should be created");

        assert_eq!(draft.serving_size_amount, 100.0);
        assert_eq!(draft.serving_size_unit, "g");
        assert_eq!(draft.calories_per_serving, 360.0);
        assert_eq!(draft.protein_g, 7.0);
        assert_eq!(draft.carbs_g, 78.0);
        assert_eq!(draft.fat_g, 1.0);
    }

    #[test]
    fn ignores_unsuccessful_open_food_facts_response() {
        let draft = open_food_facts_draft(
            "404",
            OpenFoodFactsResponse {
                status: Some(0),
                product: Some(OpenFoodFactsProduct {
                    product_name: Some("Unknown".to_string()),
                    brands: None,
                    serving_quantity: None,
                    serving_size: None,
                    nutriments: None,
                }),
            },
        );

        assert!(draft.is_none());
    }

    #[test]
    fn parses_open_food_facts_serving_amount_and_unit() {
        assert_eq!(parse_amount_and_unit("2 slices"), Some((2.0, "slices".to_string())));
        assert_eq!(parse_amount_and_unit("330 ml"), Some((330.0, "ml".to_string())));
    }
}
