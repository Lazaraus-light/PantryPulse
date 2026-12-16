use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth::AuthenticatedUser,
    crypto::KeyScope,
    data_keys::create_key,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_households).post(create_household))
        .route("/{household_id}/analytics", get(household_analytics))
        .route(
            "/{household_id}/shared-meals",
            get(list_shared_meals).post(create_shared_meal),
        )
        .route("/{household_id}/recipes", get(list_recipes).post(create_recipe))
        .route(
            "/{household_id}/challenges",
            get(list_challenges).post(create_challenge),
        )
        .route(
            "/{household_id}/challenges/{challenge_id}/checkins",
            post(create_challenge_checkin),
        )
}

#[derive(Deserialize, ToSchema)]
pub struct CreateHouseholdRequest {
    pub name: String,
}

#[derive(Serialize, ToSchema)]
pub struct HouseholdDto {
    pub id: Uuid,
    pub name: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize, Serialize)]
struct HouseholdPrivateData {
    name: String,
}

#[derive(sqlx::FromRow)]
struct EncryptedHouseholdRecord {
    id: Uuid,
    name_ciphertext: Vec<u8>,
    role: String,
    created_at: DateTime<Utc>,
}

impl EncryptedHouseholdRecord {
    fn decrypt(self, state: &AppState) -> Result<HouseholdDto, AppError> {
        let private: HouseholdPrivateData = state
            .crypto
            .decrypt_json("households.name.v1", &self.name_ciphertext)?;

        Ok(HouseholdDto {
            id: self.id,
            name: private.name,
            role: self.role,
            created_at: self.created_at,
        })
    }
}

#[derive(Deserialize, IntoParams, ToSchema)]
pub struct HouseholdDateQuery {
    pub date: Option<NaiveDate>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSharedMealRequest {
    pub name: String,
    pub meal_type: String,
    pub served_at: Option<DateTime<Utc>>,
    pub servings: f64,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: Option<f64>,
    pub notes: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HouseholdSharedMealDto {
    pub id: Uuid,
    pub household_id: Uuid,
    pub created_by: Option<Uuid>,
    pub name: String,
    pub meal_type: String,
    pub served_at: DateTime<Utc>,
    pub servings: f64,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub total_calories: f64,
    pub total_protein_g: f64,
    pub total_carbs_g: f64,
    pub total_fat_g: f64,
    pub total_fiber_g: f64,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize, Serialize)]
struct SharedMealPrivateData {
    name: String,
    meal_type: String,
    served_at: DateTime<Utc>,
    servings: f64,
    calories_per_serving: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
    notes: Option<String>,
}

#[derive(sqlx::FromRow)]
struct EncryptedSharedMealRecord {
    id: Uuid,
    household_id: Uuid,
    created_by: Option<Uuid>,
    meal_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

impl EncryptedSharedMealRecord {
    fn decrypt(self, state: &AppState) -> Result<HouseholdSharedMealDto, AppError> {
        let private: SharedMealPrivateData = state
            .crypto
            .decrypt_json("household_shared_meals.v1", &self.meal_ciphertext)?;
        let totals = shared_meal_totals(&private);

        Ok(HouseholdSharedMealDto {
            id: self.id,
            household_id: self.household_id,
            created_by: self.created_by,
            name: private.name,
            meal_type: private.meal_type,
            served_at: private.served_at,
            servings: private.servings,
            calories_per_serving: private.calories_per_serving,
            protein_g: private.protein_g,
            carbs_g: private.carbs_g,
            fat_g: private.fat_g,
            fiber_g: private.fiber_g,
            total_calories: totals.calories,
            total_protein_g: totals.protein_g,
            total_carbs_g: totals.carbs_g,
            total_fat_g: totals.fat_g,
            total_fiber_g: totals.fiber_g,
            notes: private.notes,
            created_at: self.created_at,
        })
    }
}

#[derive(Deserialize, ToSchema)]
pub struct CreateRecipeRequest {
    pub name: String,
    pub description: Option<String>,
    pub servings: f64,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: Option<f64>,
    pub ingredients: Vec<String>,
    pub instructions: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HouseholdRecipeDto {
    pub id: Uuid,
    pub household_id: Uuid,
    pub created_by: Option<Uuid>,
    pub name: String,
    pub description: Option<String>,
    pub servings: f64,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub ingredients: Vec<String>,
    pub instructions: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, Serialize)]
struct RecipePrivateData {
    name: String,
    description: Option<String>,
    servings: f64,
    calories_per_serving: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
    ingredients: Vec<String>,
    instructions: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct EncryptedRecipeRecord {
    id: Uuid,
    household_id: Uuid,
    created_by: Option<Uuid>,
    recipe_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl EncryptedRecipeRecord {
    fn decrypt(self, state: &AppState) -> Result<HouseholdRecipeDto, AppError> {
        let private: RecipePrivateData = state
            .crypto
            .decrypt_json("household_recipes.v1", &self.recipe_ciphertext)?;

        Ok(HouseholdRecipeDto {
            id: self.id,
            household_id: self.household_id,
            created_by: self.created_by,
            name: private.name,
            description: private.description,
            servings: private.servings,
            calories_per_serving: private.calories_per_serving,
            protein_g: private.protein_g,
            carbs_g: private.carbs_g,
            fat_g: private.fat_g,
            fiber_g: private.fiber_g,
            ingredients: private.ingredients,
            instructions: private.instructions,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[derive(Deserialize, ToSchema)]
pub struct CreateChallengeRequest {
    pub name: String,
    pub description: Option<String>,
    pub metric: String,
    pub target_value: f64,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateChallengeCheckinRequest {
    pub checkin_date: Option<NaiveDate>,
    pub value: f64,
    pub note: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct HouseholdChallengeDto {
    pub id: Uuid,
    pub household_id: Uuid,
    pub created_by: Option<Uuid>,
    pub name: String,
    pub description: Option<String>,
    pub metric: String,
    pub target_value: f64,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub total_value: f64,
    pub my_value: f64,
    pub created_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct HouseholdChallengeCheckinDto {
    pub id: Uuid,
    pub challenge_id: Uuid,
    pub user_id: Uuid,
    pub checkin_date: NaiveDate,
    pub value: f64,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize, Serialize)]
struct ChallengePrivateData {
    name: String,
    description: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct ChallengeCheckinPrivateData {
    value: f64,
    note: Option<String>,
}

#[derive(sqlx::FromRow)]
struct EncryptedChallengeRecord {
    id: Uuid,
    household_id: Uuid,
    created_by: Option<Uuid>,
    metric: String,
    start_date: NaiveDate,
    end_date: NaiveDate,
    target_value: f64,
    challenge_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

impl EncryptedChallengeRecord {
    fn decrypt(
        self,
        state: &AppState,
        total_value: f64,
        my_value: f64,
    ) -> Result<HouseholdChallengeDto, AppError> {
        let private: ChallengePrivateData = state
            .crypto
            .decrypt_json("household_challenges.v1", &self.challenge_ciphertext)?;

        Ok(HouseholdChallengeDto {
            id: self.id,
            household_id: self.household_id,
            created_by: self.created_by,
            name: private.name,
            description: private.description,
            metric: self.metric,
            target_value: self.target_value,
            start_date: self.start_date,
            end_date: self.end_date,
            total_value,
            my_value,
            created_at: self.created_at,
        })
    }
}

#[derive(sqlx::FromRow)]
struct EncryptedChallengeCheckinRecord {
    id: Uuid,
    challenge_id: Uuid,
    user_id: Uuid,
    checkin_date: NaiveDate,
    value_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
}

impl EncryptedChallengeCheckinRecord {
    fn decrypt(self, state: &AppState) -> Result<HouseholdChallengeCheckinDto, AppError> {
        let private: ChallengeCheckinPrivateData = state
            .crypto
            .decrypt_json("household_challenge_checkins.v1", &self.value_ciphertext)?;

        Ok(HouseholdChallengeCheckinDto {
            id: self.id,
            challenge_id: self.challenge_id,
            user_id: self.user_id,
            checkin_date: self.checkin_date,
            value: private.value,
            note: private.note,
            created_at: self.created_at,
        })
    }
}

#[derive(Default, Serialize, ToSchema)]
pub struct HouseholdMacroTotals {
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
}

#[derive(Serialize, ToSchema)]
pub struct HouseholdAnalyticsResponse {
    pub household_id: Uuid,
    pub date: NaiveDate,
    pub member_count: i64,
    pub shared_meal_count: i64,
    pub recipe_count: i64,
    pub active_challenge_count: i64,
    pub shared_meal_totals: HouseholdMacroTotals,
}

#[utoipa::path(
    get,
    path = "/api/households",
    tag = "households",
    responses((status = 200, body = [HouseholdDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_households(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<HouseholdDto>>, AppError> {
    let rows = sqlx::query_as::<_, EncryptedHouseholdRecord>(
        r#"
        SELECT h.id, h.name_ciphertext, hm.role, h.created_at
        FROM households h
        JOIN household_members hm ON hm.household_id = h.id
        WHERE hm.user_id = $1
        ORDER BY h.created_at DESC
        "#,
    )
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;

    let households = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(households))
}

#[utoipa::path(
    post,
    path = "/api/households",
    tag = "households",
    request_body = CreateHouseholdRequest,
    responses((status = 200, body = HouseholdDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_household(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateHouseholdRequest>,
) -> Result<Json<HouseholdDto>, AppError> {
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("household name is required"));
    }

    let private = HouseholdPrivateData {
        name: name.to_string(),
    };
    let household_id = Uuid::new_v4();
    let key_scope = KeyScope::Household(household_id);

    let mut tx = state.pool.begin().await?;
    create_key(&state.crypto, &mut tx, key_scope).await?;
    let name_ciphertext = state.crypto.encrypt_json(key_scope, "households.name.v1", &private)?;
    let row = sqlx::query_as::<_, EncryptedHouseholdRecord>(
        r#"
        INSERT INTO households (id, name_ciphertext)
        VALUES ($1, $2)
        RETURNING id, name_ciphertext, 'owner'::text AS role, created_at
        "#,
    )
    .bind(household_id)
    .bind(name_ciphertext)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO household_members (household_id, user_id, role)
        VALUES ($1, $2, 'owner')
        "#,
    )
    .bind(household_id)
    .bind(auth.user.id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(row.decrypt(&state)?))
}

#[utoipa::path(
    get,
    path = "/api/households/{household_id}/analytics",
    tag = "households",
    params(("household_id" = Uuid, Path), HouseholdDateQuery),
    responses((status = 200, body = HouseholdAnalyticsResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn household_analytics(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(household_id): Path<Uuid>,
    Query(query): Query<HouseholdDateQuery>,
) -> Result<Json<HouseholdAnalyticsResponse>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;
    let date = query.date.unwrap_or_else(|| Utc::now().date_naive());

    let meals = shared_meals_for_date(&state, household_id, date).await?;
    let mut shared_meal_totals = HouseholdMacroTotals::default();
    for meal in &meals {
        shared_meal_totals.calories += meal.total_calories;
        shared_meal_totals.protein_g += meal.total_protein_g;
        shared_meal_totals.carbs_g += meal.total_carbs_g;
        shared_meal_totals.fat_g += meal.total_fat_g;
        shared_meal_totals.fiber_g += meal.total_fiber_g;
    }

    let member_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM household_members
        WHERE household_id = $1
        "#,
    )
    .bind(household_id)
    .fetch_one(&state.pool)
    .await?;

    let recipe_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM household_recipes
        WHERE household_id = $1
        "#,
    )
    .bind(household_id)
    .fetch_one(&state.pool)
    .await?;

    let active_challenge_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM household_challenges
        WHERE household_id = $1 AND start_date <= $2 AND end_date >= $2
        "#,
    )
    .bind(household_id)
    .bind(date)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(HouseholdAnalyticsResponse {
        household_id,
        date,
        member_count,
        shared_meal_count: meals.len() as i64,
        recipe_count,
        active_challenge_count,
        shared_meal_totals,
    }))
}

#[utoipa::path(
    get,
    path = "/api/households/{household_id}/shared-meals",
    tag = "households",
    params(("household_id" = Uuid, Path), HouseholdDateQuery),
    responses((status = 200, body = [HouseholdSharedMealDto]), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_shared_meals(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(household_id): Path<Uuid>,
    Query(query): Query<HouseholdDateQuery>,
) -> Result<Json<Vec<HouseholdSharedMealDto>>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;
    let date = query.date.unwrap_or_else(|| Utc::now().date_naive());
    Ok(Json(shared_meals_for_date(&state, household_id, date).await?))
}

#[utoipa::path(
    post,
    path = "/api/households/{household_id}/shared-meals",
    tag = "households",
    params(("household_id" = Uuid, Path)),
    request_body = CreateSharedMealRequest,
    responses((status = 200, body = HouseholdSharedMealDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_shared_meal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(household_id): Path<Uuid>,
    Json(payload): Json<CreateSharedMealRequest>,
) -> Result<Json<HouseholdSharedMealDto>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;
    let private = shared_meal_private(payload)?;
    let meal_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::Household(household_id), "household_shared_meals.v1", &private)?;

    let meal = sqlx::query_as::<_, EncryptedSharedMealRecord>(
        r#"
        INSERT INTO household_shared_meals (
            id, household_id, created_by, meal_date, meal_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, household_id, created_by, meal_ciphertext, created_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(household_id)
    .bind(auth.user.id)
    .bind(private.served_at.date_naive())
    .bind(meal_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)?;

    Ok(Json(meal))
}

#[utoipa::path(
    get,
    path = "/api/households/{household_id}/recipes",
    tag = "households",
    params(("household_id" = Uuid, Path)),
    responses((status = 200, body = [HouseholdRecipeDto]), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_recipes(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(household_id): Path<Uuid>,
) -> Result<Json<Vec<HouseholdRecipeDto>>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;

    let rows = sqlx::query_as::<_, EncryptedRecipeRecord>(
        r#"
        SELECT id, household_id, created_by, recipe_ciphertext, created_at, updated_at
        FROM household_recipes
        WHERE household_id = $1
        ORDER BY updated_at DESC
        LIMIT 50
        "#,
    )
    .bind(household_id)
    .fetch_all(&state.pool)
    .await?;

    let recipes = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(recipes))
}

#[utoipa::path(
    post,
    path = "/api/households/{household_id}/recipes",
    tag = "households",
    params(("household_id" = Uuid, Path)),
    request_body = CreateRecipeRequest,
    responses((status = 200, body = HouseholdRecipeDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(household_id): Path<Uuid>,
    Json(payload): Json<CreateRecipeRequest>,
) -> Result<Json<HouseholdRecipeDto>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;
    let private = recipe_private(payload)?;
    let recipe_ciphertext = state.crypto.encrypt_json(KeyScope::Household(household_id), "household_recipes.v1", &private)?;

    let recipe = sqlx::query_as::<_, EncryptedRecipeRecord>(
        r#"
        INSERT INTO household_recipes (
            id, household_id, created_by, recipe_ciphertext
        )
        VALUES ($1, $2, $3, $4)
        RETURNING id, household_id, created_by, recipe_ciphertext, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(household_id)
    .bind(auth.user.id)
    .bind(recipe_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)?;

    Ok(Json(recipe))
}

#[utoipa::path(
    get,
    path = "/api/households/{household_id}/challenges",
    tag = "households",
    params(("household_id" = Uuid, Path)),
    responses((status = 200, body = [HouseholdChallengeDto]), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_challenges(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(household_id): Path<Uuid>,
) -> Result<Json<Vec<HouseholdChallengeDto>>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;

    let rows = sqlx::query_as::<_, EncryptedChallengeRecord>(
        r#"
        SELECT id, household_id, created_by, metric, start_date, end_date,
               target_value, challenge_ciphertext, created_at
        FROM household_challenges
        WHERE household_id = $1
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .bind(household_id)
    .fetch_all(&state.pool)
    .await?;

    let mut challenges = Vec::with_capacity(rows.len());
    for row in rows {
        let challenge_id = row.id;
        let checkins = challenge_checkins_for(&state, challenge_id).await?;
        let total_value = checkins.iter().map(|checkin| checkin.value).sum();
        let my_value = checkins
            .iter()
            .filter(|checkin| checkin.user_id == auth.user.id)
            .map(|checkin| checkin.value)
            .sum();
        challenges.push(row.decrypt(&state, total_value, my_value)?);
    }

    Ok(Json(challenges))
}

#[utoipa::path(
    post,
    path = "/api/households/{household_id}/challenges",
    tag = "households",
    params(("household_id" = Uuid, Path)),
    request_body = CreateChallengeRequest,
    responses((status = 200, body = HouseholdChallengeDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_challenge(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(household_id): Path<Uuid>,
    Json(payload): Json<CreateChallengeRequest>,
) -> Result<Json<HouseholdChallengeDto>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;
    let metric = payload.metric.trim().to_lowercase();
    if metric.is_empty() {
        return Err(AppError::bad_request("challenge metric is required"));
    }
    if payload.target_value <= 0.0 {
        return Err(AppError::bad_request(
            "challenge target must be greater than zero",
        ));
    }
    if payload.end_date < payload.start_date {
        return Err(AppError::bad_request(
            "challenge end date must be after the start date",
        ));
    }

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("challenge name is required"));
    }
    let private = ChallengePrivateData {
        name: name.to_string(),
        description: clean_optional(payload.description),
    };
    let challenge_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::Household(household_id), "household_challenges.v1", &private)?;

    let challenge = sqlx::query_as::<_, EncryptedChallengeRecord>(
        r#"
        INSERT INTO household_challenges (
            id, household_id, created_by, metric, start_date, end_date,
            target_value, challenge_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, household_id, created_by, metric, start_date, end_date,
                  target_value, challenge_ciphertext, created_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(household_id)
    .bind(auth.user.id)
    .bind(metric)
    .bind(payload.start_date)
    .bind(payload.end_date)
    .bind(payload.target_value)
    .bind(challenge_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state, 0.0, 0.0)?;

    Ok(Json(challenge))
}

#[utoipa::path(
    post,
    path = "/api/households/{household_id}/challenges/{challenge_id}/checkins",
    tag = "households",
    params(("household_id" = Uuid, Path), ("challenge_id" = Uuid, Path)),
    request_body = CreateChallengeCheckinRequest,
    responses((status = 200, body = HouseholdChallengeCheckinDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_challenge_checkin(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path((household_id, challenge_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<CreateChallengeCheckinRequest>,
) -> Result<Json<HouseholdChallengeCheckinDto>, AppError> {
    ensure_household_member(&state, auth.user.id, household_id).await?;
    ensure_challenge_in_household(&state, household_id, challenge_id).await?;
    if payload.value < 0.0 {
        return Err(AppError::bad_request("check-in value cannot be negative"));
    }

    let private = ChallengeCheckinPrivateData {
        value: payload.value,
        note: clean_optional(payload.note),
    };
    let value_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::Household(household_id), "household_challenge_checkins.v1", &private)?;
    let checkin_date = payload
        .checkin_date
        .unwrap_or_else(|| Utc::now().date_naive());

    let checkin = sqlx::query_as::<_, EncryptedChallengeCheckinRecord>(
        r#"
        INSERT INTO household_challenge_checkins (
            id, challenge_id, user_id, checkin_date, value_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (challenge_id, user_id, checkin_date)
        DO UPDATE SET value_ciphertext = EXCLUDED.value_ciphertext, created_at = now()
        RETURNING id, challenge_id, user_id, checkin_date, value_ciphertext, created_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(challenge_id)
    .bind(auth.user.id)
    .bind(checkin_date)
    .bind(value_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)?;

    Ok(Json(checkin))
}

async fn shared_meals_for_date(
    state: &AppState,
    household_id: Uuid,
    date: NaiveDate,
) -> Result<Vec<HouseholdSharedMealDto>, AppError> {
    let rows = sqlx::query_as::<_, EncryptedSharedMealRecord>(
        r#"
        SELECT id, household_id, created_by, meal_ciphertext, created_at
        FROM household_shared_meals
        WHERE household_id = $1 AND meal_date = $2
        ORDER BY created_at DESC
        "#,
    )
    .bind(household_id)
    .bind(date)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| row.decrypt(state))
        .collect::<Result<Vec<_>, _>>()
}

async fn challenge_checkins_for(
    state: &AppState,
    challenge_id: Uuid,
) -> Result<Vec<HouseholdChallengeCheckinDto>, AppError> {
    let rows = sqlx::query_as::<_, EncryptedChallengeCheckinRecord>(
        r#"
        SELECT id, challenge_id, user_id, checkin_date, value_ciphertext, created_at
        FROM household_challenge_checkins
        WHERE challenge_id = $1
        ORDER BY checkin_date DESC
        "#,
    )
    .bind(challenge_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| row.decrypt(state))
        .collect::<Result<Vec<_>, _>>()
}

async fn ensure_household_member(
    state: &AppState,
    user_id: Uuid,
    household_id: Uuid,
) -> Result<String, AppError> {
    sqlx::query_scalar::<_, String>(
        r#"
        SELECT role
        FROM household_members
        WHERE user_id = $1 AND household_id = $2
        "#,
    )
    .bind(user_id)
    .bind(household_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::forbidden("household membership is required"))
}

async fn ensure_challenge_in_household(
    state: &AppState,
    household_id: Uuid,
    challenge_id: Uuid,
) -> Result<(), AppError> {
    let exists: Option<i32> = sqlx::query_scalar(
        r#"
        SELECT 1
        FROM household_challenges
        WHERE id = $1 AND household_id = $2
        "#,
    )
    .bind(challenge_id)
    .bind(household_id)
    .fetch_optional(&state.pool)
    .await?;

    if exists.is_some() {
        Ok(())
    } else {
        Err(AppError::not_found("challenge was not found"))
    }
}

fn shared_meal_private(
    payload: CreateSharedMealRequest,
) -> Result<SharedMealPrivateData, AppError> {
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("shared meal name is required"));
    }
    let meal_type = payload.meal_type.trim();
    if meal_type.is_empty() {
        return Err(AppError::bad_request("meal type is required"));
    }
    if payload.servings <= 0.0 {
        return Err(AppError::bad_request("servings must be greater than zero"));
    }
    validate_macros(
        payload.calories_per_serving,
        payload.protein_g,
        payload.carbs_g,
        payload.fat_g,
        payload.fiber_g.unwrap_or(0.0),
    )?;

    Ok(SharedMealPrivateData {
        name: name.to_string(),
        meal_type: meal_type.to_string(),
        served_at: payload.served_at.unwrap_or_else(Utc::now),
        servings: payload.servings,
        calories_per_serving: payload.calories_per_serving,
        protein_g: payload.protein_g,
        carbs_g: payload.carbs_g,
        fat_g: payload.fat_g,
        fiber_g: payload.fiber_g.unwrap_or(0.0),
        notes: clean_optional(payload.notes),
    })
}

fn recipe_private(payload: CreateRecipeRequest) -> Result<RecipePrivateData, AppError> {
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("recipe name is required"));
    }
    if payload.servings <= 0.0 {
        return Err(AppError::bad_request("recipe servings must be greater than zero"));
    }
    validate_macros(
        payload.calories_per_serving,
        payload.protein_g,
        payload.carbs_g,
        payload.fat_g,
        payload.fiber_g.unwrap_or(0.0),
    )?;

    let ingredients = clean_lines(payload.ingredients);
    if ingredients.is_empty() {
        return Err(AppError::bad_request("at least one ingredient is required"));
    }

    Ok(RecipePrivateData {
        name: name.to_string(),
        description: clean_optional(payload.description),
        servings: payload.servings,
        calories_per_serving: payload.calories_per_serving,
        protein_g: payload.protein_g,
        carbs_g: payload.carbs_g,
        fat_g: payload.fat_g,
        fiber_g: payload.fiber_g.unwrap_or(0.0),
        ingredients,
        instructions: clean_lines(payload.instructions),
    })
}

fn validate_macros(
    calories: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
) -> Result<(), AppError> {
    for (label, value) in [
        ("calories", calories),
        ("protein", protein_g),
        ("carbs", carbs_g),
        ("fat", fat_g),
        ("fiber", fiber_g),
    ] {
        if value < 0.0 {
            return Err(AppError::bad_request(format!("{label} cannot be negative")));
        }
    }
    Ok(())
}

fn shared_meal_totals(private: &SharedMealPrivateData) -> HouseholdMacroTotals {
    HouseholdMacroTotals {
        calories: private.calories_per_serving * private.servings,
        protein_g: private.protein_g * private.servings,
        carbs_g: private.carbs_g * private.servings,
        fat_g: private.fat_g * private.servings,
        fiber_g: private.fiber_g * private.servings,
    }
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn clean_lines(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}
