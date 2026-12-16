use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    api::{
        foods::accessible_food,
        goals::{ensure_goal, GoalDto},
        meals::{create_meal_log_for_user, CreateMealLogEntry, MealLogDto},
        pantry::{
            accessible_pantry_items_for_user, consume_pantry_for_user,
            pantry_availability_for_needs, pantry_availability_from_items,
            PantryConsumptionDto, PantryIngredientAvailability, PantryItemDto, PantryNeed,
        },
        shopping_lists::{
            add_shopping_list_item_for_user, create_shopping_list_for_user,
            shopping_list_for_user, CreateShoppingListItemRequest, CreateShoppingListRequest,
            ShoppingListDto,
        },
    },
    auth::AuthenticatedUser,
    crypto::KeyScope,
    error::{AppError, ErrorResponse},
    rate_limit::enforce_rate_limit,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_recipes).post(create_recipe))
        .route("/suggestions", get(suggest_recipes))
        .route("/external/providers", get(list_external_recipe_providers))
        .route("/external/search", get(search_external_recipes))
        .route(
            "/external/{provider}/{external_id}",
            get(get_external_recipe),
        )
        .route(
            "/external/{provider}/{external_id}/import",
            post(import_external_recipe),
        )
        .route(
            "/{recipe_id}",
            get(get_recipe).patch(update_recipe).delete(delete_recipe),
        )
        .route("/{recipe_id}/log", post(log_recipe_meal))
        .route(
            "/{recipe_id}/add-missing-to-shopping-list",
            post(add_missing_ingredients_to_shopping_list),
        )
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
pub struct RecipeIngredientInput {
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreateUserRecipeRequest {
    pub name: String,
    pub description: Option<String>,
    pub servings: f64,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: Option<f64>,
    pub ingredients: Vec<RecipeIngredientInput>,
    pub instructions: Vec<String>,
    pub household_id: Option<Uuid>,
    pub visibility: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct UpdateUserRecipeRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub servings: Option<f64>,
    pub calories_per_serving: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub ingredients: Option<Vec<RecipeIngredientInput>>,
    pub instructions: Option<Vec<String>>,
    pub household_id: Option<Uuid>,
    pub visibility: Option<String>,
    pub status: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct LogRecipeMealRequest {
    pub meal_type: String,
    pub logged_at: Option<DateTime<Utc>>,
    pub serving_multiplier: f64,
    pub pull_from_pantry: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct AddMissingIngredientsRequest {
    pub shopping_list_id: Option<Uuid>,
    pub serving_multiplier: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, IntoParams, ToSchema)]
pub struct ExternalRecipeSearchQuery {
    pub provider: Option<String>,
    pub q: Option<String>,
    pub ingredient: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct ImportExternalRecipeRequest {
    pub household_id: Option<Uuid>,
    pub visibility: Option<String>,
    pub servings: Option<f64>,
    pub calories_per_serving: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub ingredients: Option<Vec<RecipeIngredientInput>>,
    pub instructions: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ExternalRecipeProviderDto {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ExternalRecipeSummaryDto {
    pub provider: String,
    pub external_id: String,
    pub name: String,
    pub category: Option<String>,
    pub area: Option<String>,
    pub thumbnail_url: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ExternalRecipeIngredientDto {
    pub name: String,
    pub measure: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ExternalRecipeDetailDto {
    pub provider: String,
    pub external_id: String,
    pub name: String,
    pub category: Option<String>,
    pub area: Option<String>,
    pub instructions: Vec<String>,
    pub ingredients: Vec<ExternalRecipeIngredientDto>,
    pub thumbnail_url: Option<String>,
    pub source_url: Option<String>,
    pub youtube_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportExternalRecipeResponse {
    pub external: ExternalRecipeDetailDto,
    pub recipe: RecipeDto,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecipeIngredientDto {
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub notes: Option<String>,
    pub has_pantry_item: bool,
    pub has_enough_pantry: bool,
    pub pantry_quantity: Option<f64>,
    pub pantry_item_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecipePantryMatchDto {
    pub all_ingredients_available: bool,
    pub matched_count: usize,
    pub missing_count: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecipeDto {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub name: String,
    pub description: Option<String>,
    pub servings: f64,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub ingredients: Vec<RecipeIngredientDto>,
    pub instructions: Vec<String>,
    pub visibility: String,
    pub status: String,
    pub pantry_match: RecipePantryMatchDto,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecipeLogResponse {
    pub meal: MealLogDto,
    pub pantry_updates: Vec<PantryConsumptionDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MissingIngredientDto {
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub available_quantity: Option<f64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecipeShoppingListResponse {
    pub shopping_list: Option<ShoppingListDto>,
    pub added_items: Vec<MissingIngredientDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecipeSuggestionDto {
    pub recipe: RecipeDto,
    pub pantry_score: f64,
    pub goal_score: f64,
    pub total_score: f64,
    pub suggested_serving_multiplier: f64,
    pub missing_ingredients: Vec<MissingIngredientDto>,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct RecipePrivateData {
    name: String,
    description: Option<String>,
    servings: f64,
    calories_per_serving: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
    ingredients: Vec<RecipeIngredientInput>,
    instructions: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct RecipePlanningData {
    pub household_id: Option<Uuid>,
    pub name: String,
    pub servings: f64,
    pub calories_per_serving: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub ingredients: Vec<RecipeIngredientInput>,
}

#[derive(sqlx::FromRow)]
struct RecipeRecord {
    id: Uuid,
    household_id: Option<Uuid>,
    visibility: String,
    status: String,
    recipe_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct RecipeAccessRecord {
    user_id: Uuid,
    household_id: Option<Uuid>,
    visibility: String,
}

impl RecipeRecord {
    fn decrypt_private(&self, state: &AppState) -> Result<RecipePrivateData, AppError> {
        Ok(state
            .crypto
            .decrypt_json("recipes.recipe.v1", &self.recipe_ciphertext)?)
    }
}

#[utoipa::path(
    get,
    path = "/api/recipes",
    tag = "recipes",
    responses((status = 200, body = [RecipeDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_recipes(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<RecipeDto>>, AppError> {
    let rows = accessible_recipe_records(&state, auth.user.id, 100).await?;

    let mut recipes = Vec::with_capacity(rows.len());
    for row in rows {
        recipes.push(recipe_dto_for_record(&state, auth.user.id, row).await?);
    }

    Ok(Json(recipes))
}

#[utoipa::path(
    get,
    path = "/api/recipes/suggestions",
    tag = "recipes",
    responses((status = 200, body = [RecipeSuggestionDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn suggest_recipes(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<RecipeSuggestionDto>>, AppError> {
    Ok(Json(
        recipe_suggestions_for_user(&state, auth.user.id, 8).await?,
    ))
}

pub async fn recipe_suggestions_for_user(
    state: &AppState,
    user_id: Uuid,
    limit: usize,
) -> Result<Vec<RecipeSuggestionDto>, AppError> {
    let goal = ensure_goal(state, user_id).await?;
    let pantry_items = accessible_pantry_items_for_user(state, user_id).await?;
    let rows = accessible_recipe_records(state, user_id, 100).await?;
    let mut suggestions = Vec::with_capacity(rows.len());

    for row in rows {
        suggestions.push(recipe_suggestion_for_record(state, &pantry_items, &goal, row)?);
    }

    suggestions.sort_by(|left, right| {
        right
            .total_score
            .partial_cmp(&left.total_score)
            .unwrap_or(Ordering::Equal)
    });
    suggestions.truncate(limit);

    Ok(suggestions)
}

#[utoipa::path(
    get,
    path = "/api/recipes/external/providers",
    tag = "recipes",
    responses((status = 200, body = [ExternalRecipeProviderDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_external_recipe_providers(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
) -> Result<Json<Vec<ExternalRecipeProviderDto>>, AppError> {
    Ok(Json(vec![ExternalRecipeProviderDto {
        id: "themealdb".to_string(),
        name: "TheMealDB".to_string(),
        enabled: state.config.features.recipe_providers_enabled,
        status: if state.config.features.recipe_providers_enabled {
            "available".to_string()
        } else {
            "disabled".to_string()
        },
    }]))
}

#[utoipa::path(
    get,
    path = "/api/recipes/external/search",
    tag = "recipes",
    params(ExternalRecipeSearchQuery),
    responses((status = 200, body = [ExternalRecipeSummaryDto]), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn search_external_recipes(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<ExternalRecipeSearchQuery>,
) -> Result<Json<Vec<ExternalRecipeSummaryDto>>, AppError> {
    enforce_rate_limit(
        &state,
        "recipes.external.search.user",
        &auth.user.id.to_string(),
        state.config.external_recipe_rate_limit_attempts,
    )
    .await?;

    ensure_external_recipes_enabled(&state)?;
    let provider = clean_provider(query.provider.as_deref())?;
    let q = clean_optional(query.q.as_deref());
    let ingredient = clean_optional(query.ingredient.as_deref());
    if q.is_none() && ingredient.is_none() {
        return Err(AppError::bad_request("q or ingredient is required"));
    }

    let recipes = match provider.as_str() {
        "themealdb" => search_themealdb(&state, q.as_deref(), ingredient.as_deref()).await?,
        _ => return Err(AppError::bad_request("unsupported recipe provider")),
    };
    Ok(Json(recipes))
}

#[utoipa::path(
    get,
    path = "/api/recipes/external/{provider}/{external_id}",
    tag = "recipes",
    responses((status = 200, body = ExternalRecipeDetailDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_external_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path((provider, external_id)): Path<(String, String)>,
) -> Result<Json<ExternalRecipeDetailDto>, AppError> {
    enforce_rate_limit(
        &state,
        "recipes.external.detail.user",
        &auth.user.id.to_string(),
        state.config.external_recipe_rate_limit_attempts,
    )
    .await?;

    ensure_external_recipes_enabled(&state)?;
    let provider = clean_provider(Some(&provider))?;
    let detail = match provider.as_str() {
        "themealdb" => lookup_themealdb(&state, &external_id).await?,
        _ => return Err(AppError::bad_request("unsupported recipe provider")),
    };
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/recipes/external/{provider}/{external_id}/import",
    tag = "recipes",
    request_body = ImportExternalRecipeRequest,
    responses((status = 200, body = ImportExternalRecipeResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn import_external_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path((provider, external_id)): Path<(String, String)>,
    Json(payload): Json<ImportExternalRecipeRequest>,
) -> Result<Json<ImportExternalRecipeResponse>, AppError> {
    enforce_rate_limit(
        &state,
        "recipes.external.import.user",
        &auth.user.id.to_string(),
        state.config.external_recipe_rate_limit_attempts,
    )
    .await?;

    ensure_external_recipes_enabled(&state)?;
    let provider = clean_provider(Some(&provider))?;
    let external = match provider.as_str() {
        "themealdb" => lookup_themealdb(&state, &external_id).await?,
        _ => return Err(AppError::bad_request("unsupported recipe provider")),
    };
    let recipe = create_recipe_for_user(
        &state,
        auth.user.id,
        external_recipe_to_create_request(&external, payload),
    )
    .await?;

    Ok(Json(ImportExternalRecipeResponse { external, recipe }))
}

#[utoipa::path(
    post,
    path = "/api/recipes",
    tag = "recipes",
    request_body = CreateUserRecipeRequest,
    responses((status = 200, body = RecipeDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateUserRecipeRequest>,
) -> Result<Json<RecipeDto>, AppError> {
    Ok(Json(create_recipe_for_user(&state, auth.user.id, payload).await?))
}

async fn create_recipe_for_user(
    state: &AppState,
    user_id: Uuid,
    payload: CreateUserRecipeRequest,
) -> Result<RecipeDto, AppError> {
    let visibility = payload
        .visibility
        .as_deref()
        .map(clean_visibility)
        .transpose()?
        .unwrap_or_else(|| {
            if payload.household_id.is_some() {
                "household".to_string()
            } else {
                "private".to_string()
            }
        });
    let household_id =
        household_id_for_visibility(state, user_id, &visibility, payload.household_id)
            .await?;
    let private = recipe_private_from_create(state, user_id, payload).await?;
    let recipe_ciphertext = state.crypto.encrypt_json(KeyScope::shared(user_id, &visibility, household_id), "recipes.recipe.v1", &private)?;

    let row = sqlx::query_as::<_, RecipeRecord>(
        r#"
        INSERT INTO recipes (
          id, user_id, household_id, visibility, status, recipe_ciphertext
        )
        VALUES ($1, $2, $3, $4, 'active', $5)
        RETURNING id, household_id, visibility, status, recipe_ciphertext, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(household_id)
    .bind(visibility)
    .bind(recipe_ciphertext)
    .fetch_one(&state.pool)
    .await?;

    recipe_dto_for_record(state, user_id, row).await
}

#[utoipa::path(
    get,
    path = "/api/recipes/{recipe_id}",
    tag = "recipes",
    responses((status = 200, body = RecipeDto), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(recipe_id): Path<Uuid>,
) -> Result<Json<RecipeDto>, AppError> {
    ensure_recipe_access(&state, auth.user.id, recipe_id).await?;
    Ok(Json(fetch_recipe(&state, auth.user.id, recipe_id).await?))
}

#[utoipa::path(
    patch,
    path = "/api/recipes/{recipe_id}",
    tag = "recipes",
    request_body = UpdateUserRecipeRequest,
    responses((status = 200, body = RecipeDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(recipe_id): Path<Uuid>,
    Json(payload): Json<UpdateUserRecipeRequest>,
) -> Result<Json<RecipeDto>, AppError> {
    let access = ensure_recipe_access(&state, auth.user.id, recipe_id).await?;
    ensure_recipe_owner(&access, auth.user.id)?;
    let current = fetch_recipe_record(&state, recipe_id).await?;
    let current_private = current.decrypt_private(&state)?;
    let visibility = payload
        .visibility
        .as_deref()
        .map(clean_visibility)
        .transpose()?
        .unwrap_or(current.visibility);
    let household_id = household_id_for_visibility(
        &state,
        auth.user.id,
        &visibility,
        payload.household_id.or(current.household_id),
    )
    .await?;
    let status = payload
        .status
        .as_deref()
        .map(clean_status)
        .transpose()?
        .unwrap_or(current.status);
    let private = recipe_private_from_update(&state, auth.user.id, current_private, payload).await?;
    let recipe_ciphertext = state.crypto.encrypt_json(KeyScope::shared(access.user_id, &visibility, household_id), "recipes.recipe.v1", &private)?;

    let row = sqlx::query_as::<_, RecipeRecord>(
        r#"
        UPDATE recipes
        SET household_id = $1,
            visibility = $2,
            status = $3,
            recipe_ciphertext = $4,
            updated_at = now()
        WHERE id = $5
        RETURNING id, household_id, visibility, status, recipe_ciphertext, created_at, updated_at
        "#,
    )
    .bind(household_id)
    .bind(visibility)
    .bind(status)
    .bind(recipe_ciphertext)
    .bind(recipe_id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(recipe_dto_for_record(&state, auth.user.id, row).await?))
}

#[utoipa::path(
    delete,
    path = "/api/recipes/{recipe_id}",
    tag = "recipes",
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(recipe_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    let access = ensure_recipe_access(&state, auth.user.id, recipe_id).await?;
    ensure_recipe_owner(&access, auth.user.id)?;
    sqlx::query("DELETE FROM recipes WHERE id = $1")
        .bind(recipe_id)
        .execute(&state.pool)
        .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/recipes/{recipe_id}/log",
    tag = "recipes",
    request_body = LogRecipeMealRequest,
    responses((status = 200, body = RecipeLogResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn log_recipe_meal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(recipe_id): Path<Uuid>,
    Json(payload): Json<LogRecipeMealRequest>,
) -> Result<Json<RecipeLogResponse>, AppError> {
    ensure_recipe_access(&state, auth.user.id, recipe_id).await?;
    if payload.serving_multiplier <= 0.0 {
        return Err(AppError::bad_request("servings must be greater than zero"));
    }
    let row = fetch_recipe_record(&state, recipe_id).await?;
    let private = row.decrypt_private(&state)?;
    let meal = create_meal_log_for_user(
        &state,
        auth.user.id,
        CreateMealLogEntry {
            food_id: None,
            meal_type: clean_required(&payload.meal_type, "meal type")?,
            logged_at: payload.logged_at,
            serving_multiplier: payload.serving_multiplier,
            food_name_snapshot: private.name.clone(),
            calories: private.calories_per_serving * payload.serving_multiplier,
            protein_g: private.protein_g * payload.serving_multiplier,
            carbs_g: private.carbs_g * payload.serving_multiplier,
            fat_g: private.fat_g * payload.serving_multiplier,
            fiber_g: private.fiber_g * payload.serving_multiplier,
        },
    )
    .await?;

    let pantry_updates = if payload.pull_from_pantry.unwrap_or(true) {
        consume_pantry_for_user(
            &state,
            auth.user.id,
            &recipe_needs(&private.ingredients),
            payload.serving_multiplier / private.servings,
        )
        .await?
    } else {
        Vec::new()
    };

    Ok(Json(RecipeLogResponse {
        meal,
        pantry_updates,
    }))
}

#[utoipa::path(
    post,
    path = "/api/recipes/{recipe_id}/add-missing-to-shopping-list",
    tag = "recipes",
    request_body = AddMissingIngredientsRequest,
    responses((status = 200, body = RecipeShoppingListResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn add_missing_ingredients_to_shopping_list(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(recipe_id): Path<Uuid>,
    Json(payload): Json<AddMissingIngredientsRequest>,
) -> Result<Json<RecipeShoppingListResponse>, AppError> {
    ensure_recipe_access(&state, auth.user.id, recipe_id).await?;
    let row = fetch_recipe_record(&state, recipe_id).await?;
    let private = row.decrypt_private(&state)?;
    let scale = payload
        .serving_multiplier
        .map(|servings| servings / private.servings)
        .unwrap_or(1.0);
    if scale <= 0.0 {
        return Err(AppError::bad_request("servings must be greater than zero"));
    }

    let needs = scaled_needs(&private.ingredients, scale);
    let availability = pantry_availability_for_needs(&state, auth.user.id, &needs).await?;
    let missing = missing_ingredients(&needs, &availability);
    let mut shopping_list = if let Some(list_id) = payload.shopping_list_id {
        Some(shopping_list_for_user(&state, auth.user.id, list_id).await?)
    } else if missing.is_empty() {
        None
    } else {
        Some(
            create_shopping_list_for_user(
                &state,
                auth.user.id,
                CreateShoppingListRequest {
                    name: format!("{} ingredients", private.name),
                    household_id: if row.visibility == "household" {
                        row.household_id
                    } else {
                        None
                    },
                    visibility: Some(row.visibility.clone()),
                },
            )
            .await?,
        )
    };

    if let Some(mut updated) = shopping_list.take() {
        for ingredient in &missing {
            updated = add_shopping_list_item_for_user(
                &state,
                auth.user.id,
                updated.id,
                CreateShoppingListItemRequest {
                    food_id: ingredient.food_id,
                    name: ingredient.name.clone(),
                    quantity: ingredient.quantity,
                    quantity_unit: ingredient.quantity_unit.clone(),
                    source: Some("recipe".to_string()),
                    pantry_item_id: None,
                    recipe_id: Some(recipe_id),
                },
            )
            .await?;
        }
        shopping_list = Some(updated);
    }

    Ok(Json(RecipeShoppingListResponse {
        shopping_list,
        added_items: missing,
    }))
}

async fn accessible_recipe_records(
    state: &AppState,
    user_id: Uuid,
    limit: i64,
) -> Result<Vec<RecipeRecord>, AppError> {
    sqlx::query_as::<_, RecipeRecord>(
        r#"
        SELECT id, household_id, visibility, status, recipe_ciphertext, created_at, updated_at
        FROM recipes
        WHERE status = 'active'
          AND (
            user_id = $1
            OR (
              visibility = 'household'
              AND household_id IN (
                SELECT household_id FROM household_members WHERE user_id = $1
              )
            )
          )
        ORDER BY updated_at DESC
        LIMIT $2
        "#,
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::from)
}

fn recipe_suggestion_for_record(
    state: &AppState,
    pantry_items: &[PantryItemDto],
    goal: &GoalDto,
    row: RecipeRecord,
) -> Result<RecipeSuggestionDto, AppError> {
    let private = row.decrypt_private(state)?;
    let needs = recipe_needs(&private.ingredients);
    let full_availability = availability_for_needs_from_items(pantry_items, &needs);
    let suggested_serving_multiplier = suggested_serving_multiplier(&private, goal);
    let serving_scale = suggested_serving_multiplier / private.servings.max(0.1);
    let serving_needs = scaled_needs(&private.ingredients, serving_scale);
    let serving_availability = availability_for_needs_from_items(pantry_items, &serving_needs);
    let missing_ingredients = missing_ingredients(&serving_needs, &serving_availability);
    let pantry_score = round_score(score_pantry_availability(&serving_availability));
    let goal_score = round_score(score_goal_fit(&private, goal, suggested_serving_multiplier));
    let total_score = round_score((pantry_score * 0.65) + (goal_score * 0.35));
    let reasons = recipe_suggestion_reasons(
        &missing_ingredients,
        pantry_score,
        goal_score,
        suggested_serving_multiplier,
    );
    let recipe = recipe_dto(row, private, full_availability);

    Ok(RecipeSuggestionDto {
        recipe,
        pantry_score,
        goal_score,
        total_score,
        suggested_serving_multiplier,
        missing_ingredients,
        reasons,
    })
}

async fn fetch_recipe(
    state: &AppState,
    user_id: Uuid,
    recipe_id: Uuid,
) -> Result<RecipeDto, AppError> {
    recipe_dto_for_record(state, user_id, fetch_recipe_record(state, recipe_id).await?).await
}

async fn fetch_recipe_record(state: &AppState, recipe_id: Uuid) -> Result<RecipeRecord, AppError> {
    sqlx::query_as::<_, RecipeRecord>(
        r#"
        SELECT id, household_id, visibility, status, recipe_ciphertext, created_at, updated_at
        FROM recipes
        WHERE id = $1
        "#,
    )
    .bind(recipe_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("recipe was not found"))
}

pub async fn recipe_planning_data_for_user(
    state: &AppState,
    user_id: Uuid,
    recipe_id: Uuid,
) -> Result<RecipePlanningData, AppError> {
    ensure_recipe_access(state, user_id, recipe_id).await?;
    let row = fetch_recipe_record(state, recipe_id).await?;
    let private = row.decrypt_private(state)?;
    Ok(RecipePlanningData {
        household_id: row.household_id,
        name: private.name,
        servings: private.servings,
        calories_per_serving: private.calories_per_serving,
        protein_g: private.protein_g,
        carbs_g: private.carbs_g,
        fat_g: private.fat_g,
        fiber_g: private.fiber_g,
        ingredients: private.ingredients,
    })
}

pub fn scaled_recipe_needs(data: &RecipePlanningData, serving_multiplier: f64) -> Vec<PantryNeed> {
    let scale = serving_multiplier / data.servings.max(0.1);
    scaled_needs(&data.ingredients, scale)
}

async fn recipe_dto_for_record(
    state: &AppState,
    user_id: Uuid,
    row: RecipeRecord,
) -> Result<RecipeDto, AppError> {
    let private = row.decrypt_private(state)?;
    let needs = recipe_needs(&private.ingredients);
    let availability = pantry_availability_for_needs(state, user_id, &needs).await?;
    Ok(recipe_dto(row, private, availability))
}

fn recipe_dto(
    row: RecipeRecord,
    private: RecipePrivateData,
    availability: Vec<PantryIngredientAvailability>,
) -> RecipeDto {
    let ingredients = private
        .ingredients
        .into_iter()
        .zip(availability)
        .map(|(ingredient, availability)| RecipeIngredientDto {
            food_id: ingredient.food_id,
            name: ingredient.name,
            quantity: ingredient.quantity,
            quantity_unit: ingredient.quantity_unit,
            notes: ingredient.notes,
            has_pantry_item: availability.has_item,
            has_enough_pantry: availability.has_enough,
            pantry_quantity: availability.available_quantity,
            pantry_item_ids: availability.pantry_item_ids,
        })
        .collect::<Vec<_>>();
    let matched_count = ingredients
        .iter()
        .filter(|ingredient| ingredient.has_enough_pantry)
        .count();
    let missing_count = ingredients.len().saturating_sub(matched_count);

    RecipeDto {
        id: row.id,
        household_id: row.household_id,
        name: private.name,
        description: private.description,
        servings: private.servings,
        calories_per_serving: private.calories_per_serving,
        protein_g: private.protein_g,
        carbs_g: private.carbs_g,
        fat_g: private.fat_g,
        fiber_g: private.fiber_g,
        instructions: private.instructions,
        pantry_match: RecipePantryMatchDto {
            all_ingredients_available: missing_count == 0,
            matched_count,
            missing_count,
        },
        ingredients,
        visibility: row.visibility,
        status: row.status,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

fn availability_for_needs_from_items(
    pantry_items: &[PantryItemDto],
    needs: &[PantryNeed],
) -> Vec<PantryIngredientAvailability> {
    needs
        .iter()
        .map(|need| pantry_availability_from_items(pantry_items, need, 1.0))
        .collect()
}

fn score_pantry_availability(availability: &[PantryIngredientAvailability]) -> f64 {
    if availability.is_empty() {
        return 0.0;
    }

    let points = availability
        .iter()
        .map(|item| {
            if item.has_enough {
                1.0
            } else if item.has_item {
                0.4
            } else {
                0.0
            }
        })
        .sum::<f64>();

    (points / availability.len() as f64) * 100.0
}

fn suggested_serving_multiplier(private: &RecipePrivateData, goal: &GoalDto) -> f64 {
    if private.calories_per_serving <= 0.0 {
        return 1.0_f64.min(private.servings.max(0.1));
    }

    let target_servings = meal_target(goal.target_calories) / private.calories_per_serving;
    let upper = private.servings.max(0.1).min(2.0);
    let lower = 0.5_f64.min(upper);
    round_to_quarter(target_servings.clamp(lower, upper)).max(0.1)
}

fn score_goal_fit(private: &RecipePrivateData, goal: &GoalDto, serving_multiplier: f64) -> f64 {
    let calories = private.calories_per_serving * serving_multiplier;
    let protein = private.protein_g * serving_multiplier;
    let carbs = private.carbs_g * serving_multiplier;
    let fat = private.fat_g * serving_multiplier;
    let fiber = private.fiber_g * serving_multiplier;

    let score = (score_component(calories, meal_target(goal.target_calories)) * 0.45)
        + (score_component(protein, meal_target(goal.protein_g)) * 0.20)
        + (score_component(carbs, meal_target(goal.carbs_g)) * 0.15)
        + (score_component(fat, meal_target(goal.fat_g)) * 0.15)
        + (score_component(fiber, meal_target(goal.fiber_g)) * 0.05);

    score.clamp(0.0, 100.0)
}

fn score_component(value: f64, target: f64) -> f64 {
    if target <= 0.000_001 {
        return if value <= 0.000_001 { 100.0 } else { 0.0 };
    }

    let deviation = ((value - target).abs() / target).min(1.0);
    100.0 * (1.0 - deviation)
}

fn meal_target(daily_target: f64) -> f64 {
    (daily_target.max(0.0) * 0.33).max(0.0)
}

fn round_to_quarter(value: f64) -> f64 {
    (value * 4.0).round() / 4.0
}

fn round_score(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn recipe_suggestion_reasons(
    missing: &[MissingIngredientDto],
    pantry_score: f64,
    goal_score: f64,
    suggested_serving_multiplier: f64,
) -> Vec<String> {
    let mut reasons = Vec::new();
    if missing.is_empty() {
        reasons.push("All ingredients are available for the suggested serving.".to_string());
    } else {
        reasons.push(format!(
            "{} ingredient{} need shopping for the suggested serving.",
            missing.len(),
            if missing.len() == 1 { "" } else { "s" }
        ));
    }

    if pantry_score >= 80.0 {
        reasons.push("Pantry coverage is high.".to_string());
    }

    reasons.push(if goal_score >= 80.0 {
        "Strong fit for current nutrition goals.".to_string()
    } else if goal_score >= 60.0 {
        "Reasonable fit for current nutrition goals.".to_string()
    } else {
        "Looser fit for current nutrition goals.".to_string()
    });

    let rounded_serving = (suggested_serving_multiplier * 100.0).round() / 100.0;
    reasons.push(format!(
        "Suggested serving: {rounded_serving} serving{}.",
        if (rounded_serving - 1.0).abs() < 0.000_001 {
            ""
        } else {
            "s"
        }
    ));

    reasons
}

async fn ensure_recipe_access(
    state: &AppState,
    user_id: Uuid,
    recipe_id: Uuid,
) -> Result<RecipeAccessRecord, AppError> {
    let recipe = sqlx::query_as::<_, RecipeAccessRecord>(
        r#"
        SELECT user_id, household_id, visibility
        FROM recipes
        WHERE id = $1
        "#,
    )
    .bind(recipe_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("recipe was not found"))?;

    if recipe.user_id == user_id {
        return Ok(recipe);
    }
    if recipe.visibility == "household" {
        if let Some(household_id) = recipe.household_id {
            ensure_household_member(state, user_id, household_id).await?;
            return Ok(recipe);
        }
    }

    Err(AppError::not_found("recipe was not found"))
}

fn ensure_recipe_owner(access: &RecipeAccessRecord, user_id: Uuid) -> Result<(), AppError> {
    if access.user_id == user_id {
        Ok(())
    } else {
        Err(AppError::forbidden("recipe owner access is required"))
    }
}

fn ensure_external_recipes_enabled(state: &AppState) -> Result<(), AppError> {
    if state.config.features.recipe_providers_enabled {
        Ok(())
    } else {
        Err(AppError::forbidden("external recipe providers are disabled"))
    }
}

fn clean_provider(provider: Option<&str>) -> Result<String, AppError> {
    let provider = provider
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("themealdb")
        .to_lowercase();
    if provider == "themealdb" {
        Ok(provider)
    } else {
        Err(AppError::bad_request("unsupported recipe provider"))
    }
}

async fn search_themealdb(
    state: &AppState,
    q: Option<&str>,
    ingredient: Option<&str>,
) -> Result<Vec<ExternalRecipeSummaryDto>, AppError> {
    let value = if let Some(ingredient) = ingredient {
        themealdb_get(
            state,
            "filter.php",
            &[("i", ingredient.replace(' ', "_"))],
        )
        .await?
    } else {
        let q = q.ok_or_else(|| AppError::bad_request("q is required"))?;
        let value = themealdb_get(state, "search.php", &[("s", q.to_string())]).await?;
        if themealdb_meals(&value).is_empty() {
            themealdb_get(state, "filter.php", &[("i", q.replace(' ', "_"))]).await?
        } else {
            value
        }
    };

    Ok(themealdb_meals(&value)
        .into_iter()
        .filter_map(|meal| themealdb_summary(meal))
        .collect())
}

async fn lookup_themealdb(
    state: &AppState,
    external_id: &str,
) -> Result<ExternalRecipeDetailDto, AppError> {
    let external_id = clean_required(external_id, "external recipe id")?;
    let value = themealdb_get(state, "lookup.php", &[("i", external_id)]).await?;
    let meal = themealdb_meals(&value)
        .into_iter()
        .next()
        .ok_or_else(|| AppError::not_found("external recipe was not found"))?;
    themealdb_detail(meal)
}

async fn themealdb_get(
    state: &AppState,
    endpoint: &str,
    params: &[(&str, String)],
) -> Result<serde_json::Value, AppError> {
    let configured_api_key = state
        .config
        .themealdb_api_key
        .trim()
        .trim_matches('/')
        .to_string();
    let api_key = if configured_api_key.is_empty() {
        "1"
    } else {
        configured_api_key.as_str()
    };
    let url = format!("https://www.themealdb.com/api/json/v1/{api_key}/{endpoint}");
    state
        .http
        .get(url)
        .query(params)
        .send()
        .await
        .map_err(external_provider_error)?
        .error_for_status()
        .map_err(external_provider_error)?
        .json::<serde_json::Value>()
        .await
        .map_err(external_provider_error)
}

fn themealdb_meals(value: &serde_json::Value) -> Vec<&serde_json::Value> {
    value
        .get("meals")
        .and_then(serde_json::Value::as_array)
        .map(|meals| meals.iter().collect())
        .unwrap_or_default()
}

fn themealdb_summary(meal: &serde_json::Value) -> Option<ExternalRecipeSummaryDto> {
    let external_id = json_string(meal, "idMeal")?;
    let name = json_string(meal, "strMeal")?;
    Some(ExternalRecipeSummaryDto {
        provider: "themealdb".to_string(),
        external_id: external_id.clone(),
        name,
        category: json_string(meal, "strCategory"),
        area: json_string(meal, "strArea"),
        thumbnail_url: json_string(meal, "strMealThumb"),
        source_url: json_string(meal, "strSource")
            .or_else(|| Some(format!("https://www.themealdb.com/meal/{external_id}"))),
    })
}

fn themealdb_detail(meal: &serde_json::Value) -> Result<ExternalRecipeDetailDto, AppError> {
    let summary = themealdb_summary(meal)
        .ok_or_else(|| AppError::not_found("external recipe was not found"))?;
    Ok(ExternalRecipeDetailDto {
        provider: summary.provider,
        external_id: summary.external_id,
        name: summary.name,
        category: summary.category,
        area: summary.area,
        instructions: split_external_instructions(
            json_string(meal, "strInstructions").unwrap_or_default(),
        ),
        ingredients: themealdb_ingredients(meal),
        thumbnail_url: summary.thumbnail_url,
        source_url: summary.source_url,
        youtube_url: json_string(meal, "strYoutube"),
    })
}

fn themealdb_ingredients(meal: &serde_json::Value) -> Vec<ExternalRecipeIngredientDto> {
    (1..=20)
        .filter_map(|index| {
            let name = json_string(meal, &format!("strIngredient{index}"))?;
            Some(ExternalRecipeIngredientDto {
                name,
                measure: json_string(meal, &format!("strMeasure{index}")),
            })
        })
        .collect()
}

fn external_recipe_to_create_request(
    external: &ExternalRecipeDetailDto,
    payload: ImportExternalRecipeRequest,
) -> CreateUserRecipeRequest {
    let ImportExternalRecipeRequest {
        household_id,
        visibility,
        servings,
        calories_per_serving,
        protein_g,
        carbs_g,
        fat_g,
        fiber_g,
        ingredients,
        instructions,
    } = payload;
    let mut description_parts = vec![format!("Imported from {}", external.provider)];
    if let Some(category) = &external.category {
        description_parts.push(format!("Category: {category}"));
    }
    if let Some(area) = &external.area {
        description_parts.push(format!("Area: {area}"));
    }
    if let Some(source_url) = &external.source_url {
        description_parts.push(format!("Source: {source_url}"));
    }
    let external_ingredients = external
        .ingredients
        .iter()
        .map(|ingredient| {
            let (quantity, quantity_unit) = parse_external_measure(ingredient.measure.as_deref());
            RecipeIngredientInput {
                food_id: None,
                name: ingredient.name.clone(),
                quantity,
                quantity_unit,
                notes: ingredient.measure.clone(),
            }
        })
        .collect();

    CreateUserRecipeRequest {
        name: external.name.clone(),
        description: Some(description_parts.join("\n")),
        servings: servings.unwrap_or(1.0),
        calories_per_serving: calories_per_serving.unwrap_or(0.0),
        protein_g: protein_g.unwrap_or(0.0),
        carbs_g: carbs_g.unwrap_or(0.0),
        fat_g: fat_g.unwrap_or(0.0),
        fiber_g: Some(fiber_g.unwrap_or(0.0)),
        ingredients: ingredients.unwrap_or(external_ingredients),
        instructions: instructions.unwrap_or_else(|| external.instructions.clone()),
        household_id,
        visibility,
    }
}

fn parse_external_measure(measure: Option<&str>) -> (Option<f64>, Option<String>) {
    let Some(measure) = clean_optional(measure) else {
        return (None, None);
    };
    let mut parts = measure.split_whitespace();
    let Some(first) = parts.next() else {
        return (None, None);
    };

    if let Some(quantity) = parse_quantity(first) {
        let unit = parts.collect::<Vec<_>>().join(" ");
        return (Some(quantity), clean_optional(Some(&unit)));
    }

    let (number, unit) = split_number_prefix(first);
    if let Some(quantity) = number.and_then(|value| value.parse::<f64>().ok()) {
        let rest = [unit.unwrap_or_default(), parts.collect::<Vec<_>>().join(" ")]
            .into_iter()
            .filter(|value| !value.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        return (Some(quantity), clean_optional(Some(&rest)));
    }

    (None, None)
}

fn parse_quantity(value: &str) -> Option<f64> {
    let value = value.trim();
    if let Some((left, right)) = value.split_once('/') {
        let numerator = left.parse::<f64>().ok()?;
        let denominator = right.parse::<f64>().ok()?;
        return (denominator != 0.0).then_some(numerator / denominator);
    }
    value.parse::<f64>().ok()
}

fn split_number_prefix(value: &str) -> (Option<String>, Option<String>) {
    let mut number = String::new();
    let mut unit = String::new();
    let mut in_number = true;
    for ch in value.chars() {
        if in_number && (ch.is_ascii_digit() || ch == '.') {
            number.push(ch);
        } else {
            in_number = false;
            unit.push(ch);
        }
    }
    (
        (!number.is_empty()).then_some(number),
        clean_optional(Some(&unit)),
    )
}

fn split_external_instructions(value: String) -> Vec<String> {
    value
        .lines()
        .flat_map(|line| line.split(". "))
        .map(|line| line.trim().trim_matches('.').to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

fn json_string(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn external_provider_error(error: reqwest::Error) -> AppError {
    tracing::warn!(?error, "external recipe provider request failed");
    AppError::internal("external recipe provider request failed")
}

async fn household_id_for_visibility(
    state: &AppState,
    user_id: Uuid,
    visibility: &str,
    household_id: Option<Uuid>,
) -> Result<Option<Uuid>, AppError> {
    if visibility == "household" {
        let household_id =
            household_id.ok_or_else(|| AppError::bad_request("household_id is required"))?;
        ensure_household_member(state, user_id, household_id).await?;
        Ok(Some(household_id))
    } else {
        Ok(None)
    }
}

async fn ensure_household_member(
    state: &AppState,
    user_id: Uuid,
    household_id: Uuid,
) -> Result<(), AppError> {
    let exists: Option<i32> = sqlx::query_scalar(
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

    if exists.is_some() {
        Ok(())
    } else {
        Err(AppError::forbidden("household membership is required"))
    }
}

async fn recipe_private_from_create(
    state: &AppState,
    user_id: Uuid,
    payload: CreateUserRecipeRequest,
) -> Result<RecipePrivateData, AppError> {
    validate_macros(
        payload.calories_per_serving,
        payload.protein_g,
        payload.carbs_g,
        payload.fat_g,
        payload.fiber_g.unwrap_or(0.0),
    )?;
    if payload.servings <= 0.0 {
        return Err(AppError::bad_request("recipe servings must be greater than zero"));
    }
    let ingredients = clean_ingredients(state, user_id, payload.ingredients).await?;
    if ingredients.is_empty() {
        return Err(AppError::bad_request("at least one ingredient is required"));
    }

    Ok(RecipePrivateData {
        name: clean_required(&payload.name, "recipe name")?,
        description: clean_optional(payload.description.as_deref()),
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

async fn recipe_private_from_update(
    state: &AppState,
    user_id: Uuid,
    current: RecipePrivateData,
    payload: UpdateUserRecipeRequest,
) -> Result<RecipePrivateData, AppError> {
    let servings = payload.servings.unwrap_or(current.servings);
    if servings <= 0.0 {
        return Err(AppError::bad_request("recipe servings must be greater than zero"));
    }
    let calories_per_serving = payload
        .calories_per_serving
        .unwrap_or(current.calories_per_serving);
    let protein_g = payload.protein_g.unwrap_or(current.protein_g);
    let carbs_g = payload.carbs_g.unwrap_or(current.carbs_g);
    let fat_g = payload.fat_g.unwrap_or(current.fat_g);
    let fiber_g = payload.fiber_g.unwrap_or(current.fiber_g);
    validate_macros(calories_per_serving, protein_g, carbs_g, fat_g, fiber_g)?;
    let ingredients = if let Some(ingredients) = payload.ingredients {
        clean_ingredients(state, user_id, ingredients).await?
    } else {
        current.ingredients
    };
    if ingredients.is_empty() {
        return Err(AppError::bad_request("at least one ingredient is required"));
    }

    Ok(RecipePrivateData {
        name: payload
            .name
            .as_deref()
            .map(|value| clean_required(value, "recipe name"))
            .transpose()?
            .unwrap_or(current.name),
        description: payload
            .description
            .as_deref()
            .map(|value| clean_optional(Some(value)))
            .unwrap_or(current.description),
        servings,
        calories_per_serving,
        protein_g,
        carbs_g,
        fat_g,
        fiber_g,
        ingredients,
        instructions: payload
            .instructions
            .map(clean_lines)
            .unwrap_or(current.instructions),
    })
}

async fn clean_ingredients(
    state: &AppState,
    user_id: Uuid,
    ingredients: Vec<RecipeIngredientInput>,
) -> Result<Vec<RecipeIngredientInput>, AppError> {
    let mut cleaned = Vec::new();
    for ingredient in ingredients {
        if let Some(food_id) = ingredient.food_id {
            accessible_food(state, user_id, food_id).await?;
        }
        if let Some(quantity) = ingredient.quantity {
            if quantity < 0.0 {
                return Err(AppError::bad_request("ingredient quantity cannot be negative"));
            }
        }
        let name = clean_required(&ingredient.name, "ingredient name")?;
        cleaned.push(RecipeIngredientInput {
            food_id: ingredient.food_id,
            name,
            quantity: ingredient.quantity,
            quantity_unit: clean_optional(ingredient.quantity_unit.as_deref()),
            notes: clean_optional(ingredient.notes.as_deref()),
        });
    }
    Ok(cleaned)
}

fn recipe_needs(ingredients: &[RecipeIngredientInput]) -> Vec<PantryNeed> {
    ingredients
        .iter()
        .map(|ingredient| PantryNeed {
            food_id: ingredient.food_id,
            name: ingredient.name.clone(),
            quantity: ingredient.quantity,
            quantity_unit: ingredient.quantity_unit.clone(),
        })
        .collect()
}

fn scaled_needs(ingredients: &[RecipeIngredientInput], scale: f64) -> Vec<PantryNeed> {
    ingredients
        .iter()
        .map(|ingredient| PantryNeed {
            food_id: ingredient.food_id,
            name: ingredient.name.clone(),
            quantity: ingredient.quantity.map(|quantity| quantity * scale),
            quantity_unit: ingredient.quantity_unit.clone(),
        })
        .collect()
}

fn missing_ingredients(
    needs: &[PantryNeed],
    availability: &[PantryIngredientAvailability],
) -> Vec<MissingIngredientDto> {
    needs
        .iter()
        .zip(availability)
        .filter_map(|(need, availability)| {
            if availability.has_enough {
                return None;
            }
            let quantity = match (need.quantity, availability.available_quantity) {
                (Some(needed), Some(available)) => Some((needed - available).max(0.0)),
                (Some(needed), None) => Some(needed),
                (None, _) => None,
            };
            Some(MissingIngredientDto {
                food_id: need.food_id,
                name: need.name.clone(),
                quantity,
                quantity_unit: need.quantity_unit.clone(),
                available_quantity: availability.available_quantity,
            })
        })
        .collect()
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

fn clean_lines(values: Vec<String>) -> Vec<String> {
    values
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

fn clean_visibility(value: &str) -> Result<String, AppError> {
    let value = value.trim().to_lowercase();
    if matches!(value.as_str(), "private" | "household") {
        Ok(value)
    } else {
        Err(AppError::bad_request(
            "visibility must be private or household",
        ))
    }
}

fn clean_status(value: &str) -> Result<String, AppError> {
    let value = value.trim().to_lowercase();
    if matches!(value.as_str(), "active" | "archived") {
        Ok(value)
    } else {
        Err(AppError::bad_request("status must be active or archived"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_goal() -> GoalDto {
        GoalDto {
            id: Uuid::new_v4(),
            target_calories: 2400.0,
            protein_g: 150.0,
            carbs_g: 250.0,
            fat_g: 80.0,
            fiber_g: 30.0,
            step_goal: 8000,
            goal_type: "maintenance".to_string(),
            activity_level: "moderate".to_string(),
            goal_pace_kg_per_week: 0.0,
            updated_at: Utc::now(),
        }
    }

    fn test_recipe(calories: f64, servings: f64) -> RecipePrivateData {
        RecipePrivateData {
            name: "Test recipe".to_string(),
            description: None,
            servings,
            calories_per_serving: calories,
            protein_g: 50.0,
            carbs_g: 82.5,
            fat_g: 26.4,
            fiber_g: 9.9,
            ingredients: vec![],
            instructions: vec![],
        }
    }

    #[test]
    fn suggested_serving_scales_toward_meal_calorie_target() {
        let serving = suggested_serving_multiplier(&test_recipe(400.0, 6.0), &test_goal());

        assert_eq!(serving, 2.0);
    }

    #[test]
    fn suggested_serving_does_not_exceed_recipe_servings() {
        let serving = suggested_serving_multiplier(&test_recipe(100.0, 1.0), &test_goal());

        assert_eq!(serving, 1.0);
    }

    #[test]
    fn goal_fit_scores_recipe_macros_against_one_third_of_daily_goal() {
        let goal = test_goal();
        let matching_recipe = test_recipe(792.0, 4.0);
        let low_recipe = test_recipe(100.0, 4.0);

        assert!(score_goal_fit(&matching_recipe, &goal, 1.0) > 99.0);
        assert!(score_goal_fit(&low_recipe, &goal, 1.0) < 70.0);
    }

    #[test]
    fn pantry_score_gives_partial_credit_for_present_but_insufficient_items() {
        let score = score_pantry_availability(&[
            PantryIngredientAvailability {
                has_item: true,
                has_enough: true,
                available_quantity: Some(2.0),
                pantry_item_ids: vec![Uuid::new_v4()],
            },
            PantryIngredientAvailability {
                has_item: true,
                has_enough: false,
                available_quantity: Some(0.5),
                pantry_item_ids: vec![Uuid::new_v4()],
            },
            PantryIngredientAvailability {
                has_item: false,
                has_enough: false,
                available_quantity: None,
                pantry_item_ids: vec![],
            },
        ]);

        assert!((score - 46.666).abs() < 0.01);
    }

    #[test]
    fn external_recipe_import_uses_reviewed_recipe_fields() {
        let request = external_recipe_to_create_request(
            &ExternalRecipeDetailDto {
                provider: "themealdb".to_string(),
                external_id: "52772".to_string(),
                name: "Teriyaki Chicken".to_string(),
                category: Some("Chicken".to_string()),
                area: Some("Japanese".to_string()),
                instructions: vec!["Cook chicken".to_string()],
                ingredients: vec![ExternalRecipeIngredientDto {
                    name: "Chicken".to_string(),
                    measure: Some("500 g".to_string()),
                }],
                thumbnail_url: None,
                source_url: Some("https://example.test/recipe".to_string()),
                youtube_url: None,
            },
            ImportExternalRecipeRequest {
                household_id: None,
                visibility: Some("private".to_string()),
                servings: Some(4.0),
                calories_per_serving: Some(420.0),
                protein_g: Some(34.0),
                carbs_g: Some(22.0),
                fat_g: Some(18.0),
                fiber_g: Some(2.0),
                ingredients: Some(vec![RecipeIngredientInput {
                    food_id: None,
                    name: "Chicken thigh".to_string(),
                    quantity: Some(600.0),
                    quantity_unit: Some("g".to_string()),
                    notes: Some("trimmed".to_string()),
                }]),
                instructions: Some(vec!["Cook reviewed recipe".to_string()]),
            },
        );

        assert_eq!(request.name, "Teriyaki Chicken");
        assert_eq!(request.servings, 4.0);
        assert_eq!(request.calories_per_serving, 420.0);
        assert_eq!(request.protein_g, 34.0);
        assert_eq!(request.ingredients[0].name, "Chicken thigh");
        assert_eq!(request.instructions, vec!["Cook reviewed recipe".to_string()]);
    }
}
