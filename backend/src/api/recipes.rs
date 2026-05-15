use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use reqwest::header::USER_AGENT;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    api::{
        foods::accessible_food,
        meals::{create_meal_log_for_user, CreateMealLogEntry, MealLogDto},
        pantry::{
            consume_pantry_for_user, pantry_availability_for_needs,
            PantryConsumptionDto, PantryIngredientAvailability, PantryNeed,
        },
        shopping_lists::{
            add_shopping_list_item_for_user, create_shopping_list_for_user,
            shopping_list_for_user, CreateShoppingListItemRequest, CreateShoppingListRequest,
            ShoppingListDto,
        },
    },
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_recipes).post(create_recipe))
        .route("/external/providers", get(list_external_recipe_providers))
        .route("/external/search", get(search_external_recipes))
        .route(
            "/external/:provider/:external_id",
            get(get_external_recipe),
        )
        .route(
            "/external/:provider/:external_id/import",
            post(import_external_recipe),
        )
        .route(
            "/:recipe_id",
            get(get_recipe).patch(update_recipe).delete(delete_recipe),
        )
        .route("/:recipe_id/log", post(log_recipe_meal))
        .route(
            "/:recipe_id/add-missing-to-shopping-list",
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
    let rows = sqlx::query_as::<_, RecipeRecord>(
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
        LIMIT 100
        "#,
    )
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;

    let mut recipes = Vec::with_capacity(rows.len());
    for row in rows {
        recipes.push(recipe_dto_for_record(&state, auth.user.id, row).await?);
    }

    Ok(Json(recipes))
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
    responses((status = 200, body = [ExternalRecipeSummaryDto]), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn search_external_recipes(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Query(query): Query<ExternalRecipeSearchQuery>,
) -> Result<Json<Vec<ExternalRecipeSummaryDto>>, AppError> {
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
    responses((status = 200, body = ExternalRecipeDetailDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_external_recipe(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
    Path((provider, external_id)): Path<(String, String)>,
) -> Result<Json<ExternalRecipeDetailDto>, AppError> {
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
    responses((status = 200, body = ImportExternalRecipeResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn import_external_recipe(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path((provider, external_id)): Path<(String, String)>,
    Json(payload): Json<ImportExternalRecipeRequest>,
) -> Result<Json<ImportExternalRecipeResponse>, AppError> {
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
    let recipe_ciphertext = state.crypto.encrypt_json("recipes.recipe.v1", &private)?;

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
    let recipe_ciphertext = state.crypto.encrypt_json("recipes.recipe.v1", &private)?;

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
    reqwest::Client::new()
        .get(url)
        .query(params)
        .header(USER_AGENT, "PantryPulse/0.1 self-hosted recipe import")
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

    CreateUserRecipeRequest {
        name: external.name.clone(),
        description: Some(description_parts.join("\n")),
        servings: 1.0,
        calories_per_serving: 0.0,
        protein_g: 0.0,
        carbs_g: 0.0,
        fat_g: 0.0,
        fiber_g: Some(0.0),
        ingredients: external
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
            .collect(),
        instructions: external.instructions.clone(),
        household_id: payload.household_id,
        visibility: payload.visibility,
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
