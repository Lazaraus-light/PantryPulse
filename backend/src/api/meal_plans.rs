use axum::{
    extract::{Path, Query, State},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    api::{
        foods::accessible_food,
        meals::{create_meal_log_for_user, CreateMealLogEntry, MealLogDto},
        pantry::{consume_pantry_for_user, pantry_availability_for_needs, PantryNeed},
        recipes::{recipe_planning_data_for_user, scaled_recipe_needs, MissingIngredientDto},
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
        .route("/", get(list_planned_meals).post(create_planned_meal))
        .route("/shopping-list", post(create_shopping_list_from_plan))
        .route("/:planned_meal_id", patch(update_planned_meal).delete(delete_planned_meal))
        .route("/:planned_meal_id/log", post(log_planned_meal))
}

#[derive(Deserialize, IntoParams, ToSchema)]
pub struct MealPlanRangeQuery {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
}

#[derive(Deserialize, ToSchema)]
pub struct CreatePlannedMealRequest {
    pub planned_date: NaiveDate,
    pub meal_type: String,
    pub food_id: Option<Uuid>,
    pub recipe_id: Option<Uuid>,
    pub serving_multiplier: f64,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdatePlannedMealRequest {
    pub planned_date: Option<NaiveDate>,
    pub meal_type: Option<String>,
    pub serving_multiplier: Option<f64>,
    pub notes: Option<String>,
    pub status: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct PlannedMealsShoppingListRequest {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub shopping_list_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct PlannedMealDto {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub planned_date: NaiveDate,
    pub meal_type: String,
    pub food_id: Option<Uuid>,
    pub recipe_id: Option<Uuid>,
    pub title: String,
    pub serving_multiplier: f64,
    pub notes: Option<String>,
    pub status: String,
    pub calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct PlannedMealLogResponse {
    pub planned_meal: PlannedMealDto,
    pub meal: MealLogDto,
}

#[derive(Serialize, ToSchema)]
pub struct PlannedMealsShoppingListResponse {
    pub shopping_list: Option<ShoppingListDto>,
    pub added_items: Vec<MissingIngredientDto>,
}

#[derive(Deserialize, Serialize)]
struct PlannedMealPrivateData {
    meal_type: String,
    title: String,
    serving_multiplier: f64,
    notes: Option<String>,
    calories: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
}

#[derive(sqlx::FromRow)]
struct PlannedMealRecord {
    id: Uuid,
    household_id: Option<Uuid>,
    food_id: Option<Uuid>,
    recipe_id: Option<Uuid>,
    planned_date: NaiveDate,
    status: String,
    plan_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl PlannedMealRecord {
    fn decrypt(self, state: &AppState) -> Result<PlannedMealDto, AppError> {
        let private: PlannedMealPrivateData = state
            .crypto
            .decrypt_json("planned_meals.plan.v1", &self.plan_ciphertext)?;

        Ok(PlannedMealDto {
            id: self.id,
            household_id: self.household_id,
            planned_date: self.planned_date,
            meal_type: private.meal_type,
            food_id: self.food_id,
            recipe_id: self.recipe_id,
            title: private.title,
            serving_multiplier: private.serving_multiplier,
            notes: private.notes,
            status: self.status,
            calories: private.calories,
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
    path = "/api/meal-plans",
    tag = "meal-plans",
    params(MealPlanRangeQuery),
    responses((status = 200, body = [PlannedMealDto]), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_planned_meals(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<MealPlanRangeQuery>,
) -> Result<Json<Vec<PlannedMealDto>>, AppError> {
    validate_range(query.start_date, query.end_date)?;
    let records = planned_meal_records_for_range(
        &state,
        auth.user.id,
        query.start_date,
        query.end_date,
        false,
    )
    .await?;
    records
        .into_iter()
        .map(|record| record.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()
        .map(Json)
}

#[utoipa::path(
    post,
    path = "/api/meal-plans",
    tag = "meal-plans",
    request_body = CreatePlannedMealRequest,
    responses((status = 200, body = PlannedMealDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_planned_meal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreatePlannedMealRequest>,
) -> Result<Json<PlannedMealDto>, AppError> {
    let source = planned_meal_source(&state, auth.user.id, payload.food_id, payload.recipe_id).await?;
    let private = private_from_source(
        clean_meal_type(&payload.meal_type)?,
        payload.serving_multiplier,
        clean_optional(payload.notes.as_deref()),
        &source,
    )?;
    let plan_ciphertext = state
        .crypto
        .encrypt_json("planned_meals.plan.v1", &private)?;

    sqlx::query_as::<_, PlannedMealRecord>(
        r#"
        INSERT INTO planned_meals (
          id, user_id, household_id, food_id, recipe_id, planned_date, status, plan_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'planned', $7)
        RETURNING id, household_id, food_id, recipe_id, planned_date, status, plan_ciphertext, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(auth.user.id)
    .bind(source.household_id())
    .bind(payload.food_id)
    .bind(payload.recipe_id)
    .bind(payload.planned_date)
    .bind(plan_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)
    .map(Json)
}

#[utoipa::path(
    patch,
    path = "/api/meal-plans/{planned_meal_id}",
    tag = "meal-plans",
    request_body = UpdatePlannedMealRequest,
    responses((status = 200, body = PlannedMealDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_planned_meal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(planned_meal_id): Path<Uuid>,
    Json(payload): Json<UpdatePlannedMealRequest>,
) -> Result<Json<PlannedMealDto>, AppError> {
    let current = owned_planned_meal_record(&state, auth.user.id, planned_meal_id).await?;
    let current_private: PlannedMealPrivateData = state
        .crypto
        .decrypt_json("planned_meals.plan.v1", &current.plan_ciphertext)?;
    let source = planned_meal_source(&state, auth.user.id, current.food_id, current.recipe_id).await?;
    let meal_type = payload
        .meal_type
        .as_deref()
        .map(clean_meal_type)
        .transpose()?
        .unwrap_or(current_private.meal_type);
    let serving_multiplier = payload
        .serving_multiplier
        .unwrap_or(current_private.serving_multiplier);
    let private = private_from_source(
        meal_type,
        serving_multiplier,
        payload
            .notes
            .as_deref()
            .map(|value| clean_optional(Some(value)))
            .unwrap_or(current_private.notes),
        &source,
    )?;
    let status = payload
        .status
        .as_deref()
        .map(clean_status)
        .transpose()?
        .unwrap_or(current.status);
    let plan_ciphertext = state
        .crypto
        .encrypt_json("planned_meals.plan.v1", &private)?;

    sqlx::query_as::<_, PlannedMealRecord>(
        r#"
        UPDATE planned_meals
        SET planned_date = $1,
            status = $2,
            plan_ciphertext = $3,
            updated_at = now()
        WHERE id = $4 AND user_id = $5
        RETURNING id, household_id, food_id, recipe_id, planned_date, status, plan_ciphertext, created_at, updated_at
        "#,
    )
    .bind(payload.planned_date.unwrap_or(current.planned_date))
    .bind(status)
    .bind(plan_ciphertext)
    .bind(planned_meal_id)
    .bind(auth.user.id)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)
    .map(Json)
}

#[utoipa::path(
    delete,
    path = "/api/meal-plans/{planned_meal_id}",
    tag = "meal-plans",
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_planned_meal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(planned_meal_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    let result = sqlx::query("DELETE FROM planned_meals WHERE id = $1 AND user_id = $2")
        .bind(planned_meal_id)
        .bind(auth.user.id)
        .execute(&state.pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::not_found("planned meal was not found"));
    }
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/meal-plans/{planned_meal_id}/log",
    tag = "meal-plans",
    responses((status = 200, body = PlannedMealLogResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn log_planned_meal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(planned_meal_id): Path<Uuid>,
) -> Result<Json<PlannedMealLogResponse>, AppError> {
    let current = owned_planned_meal_record(&state, auth.user.id, planned_meal_id).await?;
    let private: PlannedMealPrivateData = state
        .crypto
        .decrypt_json("planned_meals.plan.v1", &current.plan_ciphertext)?;
    let logged_at = current
        .planned_date
        .and_hms_opt(12, 0, 0)
        .ok_or_else(|| AppError::internal("invalid planned meal date"))?
        .and_utc();

    if let Some(recipe_id) = current.recipe_id {
        let recipe = recipe_planning_data_for_user(&state, auth.user.id, recipe_id).await?;
        consume_pantry_for_user(
            &state,
            auth.user.id,
            &scaled_recipe_needs(&recipe, private.serving_multiplier),
            1.0,
        )
        .await?;
    } else if let Some(food_id) = current.food_id {
        let food = accessible_food(&state, auth.user.id, food_id).await?;
        consume_pantry_for_user(
            &state,
            auth.user.id,
            &[PantryNeed {
                food_id: Some(food.id),
                name: food.name,
                quantity: Some(food.serving_size_amount * private.serving_multiplier),
                quantity_unit: Some(food.serving_size_unit),
            }],
            1.0,
        )
        .await?;
    }

    let meal = create_meal_log_for_user(
        &state,
        auth.user.id,
        CreateMealLogEntry {
            food_id: current.food_id,
            meal_type: private.meal_type,
            logged_at: Some(logged_at),
            serving_multiplier: private.serving_multiplier,
            food_name_snapshot: private.title,
            calories: private.calories,
            protein_g: private.protein_g,
            carbs_g: private.carbs_g,
            fat_g: private.fat_g,
            fiber_g: private.fiber_g,
        },
    )
    .await?;

    sqlx::query("UPDATE planned_meals SET status = 'logged', updated_at = now() WHERE id = $1 AND user_id = $2")
        .bind(planned_meal_id)
        .bind(auth.user.id)
        .execute(&state.pool)
        .await?;

    let planned_meal = owned_planned_meal_record(&state, auth.user.id, planned_meal_id)
        .await?
        .decrypt(&state)?;
    Ok(Json(PlannedMealLogResponse { planned_meal, meal }))
}

#[utoipa::path(
    post,
    path = "/api/meal-plans/shopping-list",
    tag = "meal-plans",
    request_body = PlannedMealsShoppingListRequest,
    responses((status = 200, body = PlannedMealsShoppingListResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_shopping_list_from_plan(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<PlannedMealsShoppingListRequest>,
) -> Result<Json<PlannedMealsShoppingListResponse>, AppError> {
    validate_range(payload.start_date, payload.end_date)?;
    let planned = planned_meal_records_for_range(
        &state,
        auth.user.id,
        payload.start_date,
        payload.end_date,
        true,
    )
    .await?;
    let mut needs = Vec::new();

    for record in planned {
        let Some(recipe_id) = record.recipe_id else {
            continue;
        };
        let private: PlannedMealPrivateData = state
            .crypto
            .decrypt_json("planned_meals.plan.v1", &record.plan_ciphertext)?;
        let recipe = recipe_planning_data_for_user(&state, auth.user.id, recipe_id).await?;
        needs.extend(scaled_recipe_needs(&recipe, private.serving_multiplier));
    }

    let needs = aggregate_needs(needs);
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
                    name: format!("Meal plan {} - {}", payload.start_date, payload.end_date),
                    household_id: None,
                    visibility: Some("private".to_string()),
                },
            )
            .await?,
        )
    };

    if let Some(mut updated) = shopping_list.take() {
        for ingredient in &missing {
            if shopping_item_exists(&updated, ingredient) {
                continue;
            }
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
                    recipe_id: None,
                },
            )
            .await?;
        }
        shopping_list = Some(updated);
    }

    Ok(Json(PlannedMealsShoppingListResponse {
        shopping_list,
        added_items: missing,
    }))
}

async fn planned_meal_records_for_range(
    state: &AppState,
    user_id: Uuid,
    start_date: NaiveDate,
    end_date: NaiveDate,
    only_planned: bool,
) -> Result<Vec<PlannedMealRecord>, AppError> {
    let status_clause = if only_planned { "AND status = 'planned'" } else { "" };
    let query = format!(
        r#"
        SELECT id, household_id, food_id, recipe_id, planned_date, status, plan_ciphertext, created_at, updated_at
        FROM planned_meals
        WHERE user_id = $1
          AND planned_date >= $2
          AND planned_date <= $3
          {status_clause}
        ORDER BY planned_date ASC, created_at ASC
        "#
    );

    sqlx::query_as::<_, PlannedMealRecord>(&query)
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&state.pool)
        .await
        .map_err(AppError::from)
}

async fn owned_planned_meal_record(
    state: &AppState,
    user_id: Uuid,
    planned_meal_id: Uuid,
) -> Result<PlannedMealRecord, AppError> {
    sqlx::query_as::<_, PlannedMealRecord>(
        r#"
        SELECT id, household_id, food_id, recipe_id, planned_date, status, plan_ciphertext, created_at, updated_at
        FROM planned_meals
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(planned_meal_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("planned meal was not found"))
}

enum PlannedMealSource {
    Food {
        household_id: Option<Uuid>,
        title: String,
        calories_per_serving: f64,
        protein_g: f64,
        carbs_g: f64,
        fat_g: f64,
        fiber_g: f64,
    },
    Recipe {
        household_id: Option<Uuid>,
        title: String,
        calories_per_serving: f64,
        protein_g: f64,
        carbs_g: f64,
        fat_g: f64,
        fiber_g: f64,
    },
}

impl PlannedMealSource {
    fn household_id(&self) -> Option<Uuid> {
        match self {
            Self::Food { household_id, .. } | Self::Recipe { household_id, .. } => *household_id,
        }
    }
}

async fn planned_meal_source(
    state: &AppState,
    user_id: Uuid,
    food_id: Option<Uuid>,
    recipe_id: Option<Uuid>,
) -> Result<PlannedMealSource, AppError> {
    match (food_id, recipe_id) {
        (Some(food_id), None) => {
            let food = accessible_food(state, user_id, food_id).await?;
            Ok(PlannedMealSource::Food {
                household_id: food.household_id,
                title: food.name,
                calories_per_serving: food.calories_per_serving,
                protein_g: food.protein_g,
                carbs_g: food.carbs_g,
                fat_g: food.fat_g,
                fiber_g: food.fiber_g,
            })
        }
        (None, Some(recipe_id)) => {
            let recipe = recipe_planning_data_for_user(state, user_id, recipe_id).await?;
            Ok(PlannedMealSource::Recipe {
                household_id: recipe.household_id,
                title: recipe.name,
                calories_per_serving: recipe.calories_per_serving,
                protein_g: recipe.protein_g,
                carbs_g: recipe.carbs_g,
                fat_g: recipe.fat_g,
                fiber_g: recipe.fiber_g,
            })
        }
        _ => Err(AppError::bad_request("planned meal requires one food or recipe")),
    }
}

fn private_from_source(
    meal_type: String,
    serving_multiplier: f64,
    notes: Option<String>,
    source: &PlannedMealSource,
) -> Result<PlannedMealPrivateData, AppError> {
    if serving_multiplier <= 0.0 {
        return Err(AppError::bad_request("servings must be greater than zero"));
    }
    let (title, calories_per_serving, protein_g, carbs_g, fat_g, fiber_g) = match source {
        PlannedMealSource::Food {
            title,
            calories_per_serving,
            protein_g,
            carbs_g,
            fat_g,
            fiber_g,
            ..
        }
        | PlannedMealSource::Recipe {
            title,
            calories_per_serving,
            protein_g,
            carbs_g,
            fat_g,
            fiber_g,
            ..
        } => (
            title,
            calories_per_serving,
            protein_g,
            carbs_g,
            fat_g,
            fiber_g,
        ),
    };

    Ok(PlannedMealPrivateData {
        meal_type,
        title: title.clone(),
        serving_multiplier,
        notes,
        calories: calories_per_serving * serving_multiplier,
        protein_g: protein_g * serving_multiplier,
        carbs_g: carbs_g * serving_multiplier,
        fat_g: fat_g * serving_multiplier,
        fiber_g: fiber_g * serving_multiplier,
    })
}

fn aggregate_needs(needs: Vec<PantryNeed>) -> Vec<PantryNeed> {
    let mut grouped: HashMap<String, PantryNeed> = HashMap::new();
    for need in needs {
        let key = format!(
            "{}:{}:{}",
            need.food_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| need.name.trim().to_lowercase()),
            need.quantity_unit.clone().unwrap_or_default().to_lowercase(),
            need.food_id.is_some()
        );
        grouped
            .entry(key)
            .and_modify(|current| {
                current.quantity = match (current.quantity, need.quantity) {
                    (Some(left), Some(right)) => Some(left + right),
                    _ => None,
                };
            })
            .or_insert(need);
    }
    grouped.into_values().collect()
}

fn missing_ingredients(
    needs: &[PantryNeed],
    availability: &[crate::api::pantry::PantryIngredientAvailability],
) -> Vec<MissingIngredientDto> {
    needs
        .iter()
        .zip(availability)
        .filter_map(|(need, availability)| {
            if availability.has_enough {
                return None;
            }
            Some(MissingIngredientDto {
                food_id: need.food_id,
                name: need.name.clone(),
                quantity: match (need.quantity, availability.available_quantity) {
                    (Some(needed), Some(available)) => Some((needed - available).max(0.0)),
                    (Some(needed), None) => Some(needed),
                    (None, _) => None,
                },
                quantity_unit: need.quantity_unit.clone(),
                available_quantity: availability.available_quantity,
            })
        })
        .collect()
}

fn shopping_item_exists(list: &ShoppingListDto, ingredient: &MissingIngredientDto) -> bool {
    list.items.iter().any(|item| {
        !item.checked
            && item.name.eq_ignore_ascii_case(&ingredient.name)
            && item.quantity_unit == ingredient.quantity_unit
            && item.food_id == ingredient.food_id
    })
}

fn validate_range(start_date: NaiveDate, end_date: NaiveDate) -> Result<(), AppError> {
    if end_date < start_date {
        return Err(AppError::bad_request("end_date must be on or after start_date"));
    }
    if (end_date - start_date).num_days() > 31 {
        return Err(AppError::bad_request("meal plan range cannot exceed 31 days"));
    }
    Ok(())
}

fn clean_meal_type(value: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() {
        Err(AppError::bad_request("meal type is required"))
    } else {
        Ok(value.to_string())
    }
}

fn clean_status(value: &str) -> Result<String, AppError> {
    let value = value.trim().to_lowercase();
    if matches!(value.as_str(), "planned" | "logged" | "skipped" | "cancelled") {
        Ok(value)
    } else {
        Err(AppError::bad_request(
            "status must be planned, logged, skipped, or cancelled",
        ))
    }
}

fn clean_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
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
    fn aggregate_needs_combines_matching_food_and_unit() {
        let food_id = Uuid::new_v4();
        let needs = aggregate_needs(vec![
            PantryNeed {
                food_id: Some(food_id),
                name: "Rice".to_string(),
                quantity: Some(100.0),
                quantity_unit: Some("g".to_string()),
            },
            PantryNeed {
                food_id: Some(food_id),
                name: "Rice".to_string(),
                quantity: Some(50.0),
                quantity_unit: Some("g".to_string()),
            },
        ]);

        assert_eq!(needs.len(), 1);
        assert_eq!(needs[0].quantity, Some(150.0));
    }

    #[test]
    fn validate_range_limits_large_queries() {
        let start = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();

        assert!(validate_range(start, end).is_err());
    }

    #[tokio::test]
    async fn planned_meals_are_owned_by_the_authenticated_user() {
        let Some(state) = integration_state().await else {
            return;
        };
        let owner = insert_test_user(&state, "plan-owner").await;
        let other = insert_test_user(&state, "plan-other").await;
        let recipe_id = insert_test_recipe(&state, owner.id).await;

        let planned = create_planned_meal(
            axum::extract::State(state.clone()),
            auth_for(&owner),
            Json(CreatePlannedMealRequest {
                planned_date: NaiveDate::from_ymd_opt(2026, 5, 22).unwrap(),
                meal_type: "dinner".to_string(),
                food_id: None,
                recipe_id: Some(recipe_id),
                serving_multiplier: 1.0,
                notes: None,
            }),
        )
        .await
        .expect("owner should create planned meal")
        .0;

        let update_error = match update_planned_meal(
            axum::extract::State(state.clone()),
            auth_for(&other),
            Path(planned.id),
            Json(UpdatePlannedMealRequest {
                planned_date: None,
                meal_type: Some("lunch".to_string()),
                serving_multiplier: None,
                notes: None,
                status: None,
            }),
        )
        .await
        {
            Ok(_) => panic!("other user should not update owner planned meal"),
            Err(error) => error,
        };
        assert_eq!(update_error.status, StatusCode::NOT_FOUND);

        let log_error = match log_planned_meal(
            axum::extract::State(state.clone()),
            auth_for(&other),
            Path(planned.id),
        )
        .await
        {
            Ok(_) => panic!("other user should not log owner planned meal"),
            Err(error) => error,
        };
        assert_eq!(log_error.status, StatusCode::NOT_FOUND);

        let delete_error = match delete_planned_meal(
            axum::extract::State(state.clone()),
            auth_for(&other),
            Path(planned.id),
        )
        .await
        {
            Ok(_) => panic!("other user should not delete owner planned meal"),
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
            .expect("migrations should run for meal plan tests");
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
