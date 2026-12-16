use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    api::foods::accessible_food,
    auth::AuthenticatedUser,
    crypto::KeyScope,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_pantry_items).post(create_pantry_item))
        .route("/score", get(pantry_score))
        .route("/expiring-soon", get(expiring_soon_pantry_items))
        .route(
            "/{item_id}",
            get(get_pantry_item)
                .patch(update_pantry_item)
                .delete(delete_pantry_item),
        )
}

const EXPIRING_SOON_DAYS: i64 = 7;
const MAX_EXPIRING_SOON_DAYS: i64 = 30;

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct CreatePantryItemRequest {
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub storage_location: Option<String>,
    pub low_stock_threshold: Option<f64>,
    pub expires_on: Option<NaiveDate>,
    pub household_id: Option<Uuid>,
    pub visibility: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
pub struct UpdatePantryItemRequest {
    pub food_id: Option<Uuid>,
    pub name: Option<String>,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub storage_location: Option<String>,
    pub low_stock_threshold: Option<f64>,
    pub expires_on: Option<NaiveDate>,
    pub household_id: Option<Uuid>,
    pub visibility: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PantryItemDto {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub storage_location: Option<String>,
    pub low_stock_threshold: Option<f64>,
    pub expires_on: Option<NaiveDate>,
    pub visibility: String,
    pub status: String,
    pub notes: Option<String>,
    pub is_low_stock: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PantryScoreReasonDto {
    pub label: String,
    pub detail: String,
    pub tone: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PantryScoreResponse {
    pub score: i32,
    pub status: String,
    pub active_item_count: usize,
    pub low_stock_count: usize,
    pub expiring_soon_count: usize,
    pub expired_count: usize,
    pub missing_expiry_count: usize,
    pub storage_location_count: usize,
    pub reasons: Vec<PantryScoreReasonDto>,
    pub next_actions: Vec<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct ExpiringPantryItemDto {
    pub item: PantryItemDto,
    pub days_until_expiry: i64,
    pub urgency: String,
}

#[derive(Clone, Debug, Deserialize, IntoParams, ToSchema)]
pub struct ExpiringSoonQuery {
    pub days: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct PantryItemPrivateData {
    name: String,
    quantity: Option<f64>,
    quantity_unit: Option<String>,
    storage_location: Option<String>,
    low_stock_threshold: Option<f64>,
    notes: Option<String>,
}

#[derive(Clone, sqlx::FromRow)]
struct PantryItemRecord {
    id: Uuid,
    user_id: Uuid,
    household_id: Option<Uuid>,
    food_id: Option<Uuid>,
    visibility: String,
    status: String,
    expires_on: Option<NaiveDate>,
    item_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct PantryNeed {
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PantryIngredientAvailability {
    pub has_item: bool,
    pub has_enough: bool,
    pub available_quantity: Option<f64>,
    pub pantry_item_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct PantryConsumptionDto {
    pub ingredient_name: String,
    pub requested_quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub consumed_quantity: f64,
    pub remaining_needed: Option<f64>,
    pub pantry_item_ids: Vec<Uuid>,
}

#[derive(sqlx::FromRow)]
struct PantryItemAccessRecord {
    user_id: Uuid,
    household_id: Option<Uuid>,
    visibility: String,
}

impl PantryItemRecord {
    fn key_scope(&self) -> KeyScope {
        KeyScope::shared(self.user_id, &self.visibility, self.household_id)
    }

    fn decrypt_private(&self, state: &AppState) -> Result<PantryItemPrivateData, AppError> {
        Ok(state
            .crypto
            .decrypt_json("pantry_items.item.v1", &self.item_ciphertext)?)
    }

    fn decrypt(self, state: &AppState) -> Result<PantryItemDto, AppError> {
        let private = self.decrypt_private(state)?;
        let is_low_stock = match (private.quantity, private.low_stock_threshold) {
            (Some(quantity), Some(threshold)) => quantity <= threshold,
            _ => false,
        };

        Ok(PantryItemDto {
            id: self.id,
            household_id: self.household_id,
            food_id: self.food_id,
            name: private.name,
            quantity: private.quantity,
            quantity_unit: private.quantity_unit,
            storage_location: private.storage_location,
            low_stock_threshold: private.low_stock_threshold,
            expires_on: self.expires_on,
            visibility: self.visibility,
            status: self.status,
            notes: private.notes,
            is_low_stock,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/pantry",
    tag = "pantry",
    responses((status = 200, body = [PantryItemDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_pantry_items(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<PantryItemDto>>, AppError> {
    Ok(Json(accessible_pantry_items_for_user(&state, auth.user.id).await?))
}

#[utoipa::path(
    get,
    path = "/api/pantry/score",
    tag = "pantry",
    responses((status = 200, body = PantryScoreResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn pantry_score(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<PantryScoreResponse>, AppError> {
    let items = accessible_pantry_items_for_user(&state, auth.user.id).await?;
    Ok(Json(pantry_score_from_items(
        &items,
        Utc::now().date_naive(),
    )))
}

#[utoipa::path(
    get,
    path = "/api/pantry/expiring-soon",
    tag = "pantry",
    params(ExpiringSoonQuery),
    responses((status = 200, body = [ExpiringPantryItemDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn expiring_soon_pantry_items(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<ExpiringSoonQuery>,
) -> Result<Json<Vec<ExpiringPantryItemDto>>, AppError> {
    let items = accessible_pantry_items_for_user(&state, auth.user.id).await?;
    let days = query
        .days
        .unwrap_or(EXPIRING_SOON_DAYS)
        .clamp(1, MAX_EXPIRING_SOON_DAYS);
    Ok(Json(expiring_pantry_items_from_items(
        &items,
        Utc::now().date_naive(),
        days,
    )))
}

pub async fn accessible_pantry_items_for_user(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<PantryItemDto>, AppError> {
    let rows = sqlx::query_as::<_, PantryItemRecord>(
        r#"
        SELECT
          id, user_id, household_id, food_id, visibility, status, expires_on,
          item_ciphertext, created_at, updated_at
        FROM pantry_items
        WHERE user_id = $1
          OR (
            visibility = 'household'
            AND household_id IN (
              SELECT household_id FROM household_members WHERE user_id = $1
            )
          )
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| row.decrypt(state))
        .collect::<Result<Vec<_>, _>>()
}

pub async fn pantry_availability_for_needs(
    state: &AppState,
    user_id: Uuid,
    needs: &[PantryNeed],
) -> Result<Vec<PantryIngredientAvailability>, AppError> {
    let items = accessible_pantry_items_for_user(state, user_id).await?;
    Ok(needs
        .iter()
        .map(|need| pantry_availability_from_items(&items, need, 1.0))
        .collect())
}

fn pantry_score_from_items(items: &[PantryItemDto], today: NaiveDate) -> PantryScoreResponse {
    let active_items = items
        .iter()
        .filter(|item| item.status == "active")
        .collect::<Vec<_>>();
    let active_item_count = active_items.len();
    let mut reasons = Vec::new();
    let mut next_actions = Vec::new();

    if active_item_count == 0 {
        reasons.push(PantryScoreReasonDto {
            label: "No active pantry items".to_string(),
            detail: "Add a few staples or scan items after shopping.".to_string(),
            tone: "warn".to_string(),
        });
        next_actions.push("Add pantry staples, then set locations and use-by dates.".to_string());
        return PantryScoreResponse {
            score: 0,
            status: "empty".to_string(),
            active_item_count,
            low_stock_count: 0,
            expiring_soon_count: 0,
            expired_count: 0,
            missing_expiry_count: 0,
            storage_location_count: 0,
            reasons,
            next_actions,
        };
    }

    let low_stock_count = active_items.iter().filter(|item| item.is_low_stock).count();
    let expired_count = active_items
        .iter()
        .filter(|item| item.expires_on.is_some_and(|date| date < today))
        .count();
    let expiring_soon_count = active_items
        .iter()
        .filter(|item| {
            item.expires_on
                .is_some_and(|date| {
                    let days = days_until_date(date, today);
                    (0..=EXPIRING_SOON_DAYS).contains(&days)
                })
        })
        .count();
    let missing_expiry_count = active_items
        .iter()
        .filter(|item| item.expires_on.is_none())
        .count();
    let storage_location_count = active_items
        .iter()
        .filter_map(|item| item.storage_location.as_deref())
        .map(normalized_name)
        .filter(|location| !location.is_empty())
        .collect::<HashSet<_>>()
        .len();

    let mut score = 100_i32;
    score -= ((expired_count as i32) * 18).min(35);
    score -= ((expiring_soon_count as i32) * 7).min(25);
    score -= ((low_stock_count as i32) * 8).min(25);

    let missing_expiry_ratio = missing_expiry_count as f64 / active_item_count as f64;
    if missing_expiry_ratio >= 0.75 {
        score -= 12;
    } else if missing_expiry_ratio >= 0.4 {
        score -= 6;
    }
    if storage_location_count == 0 {
        score -= 8;
    }
    if active_item_count < 5 {
        score -= 5;
    }
    score = score.clamp(0, 100);

    if expired_count > 0 {
        reasons.push(PantryScoreReasonDto {
            label: "Expired items".to_string(),
            detail: format!("{expired_count} active item(s) are past their use-by date."),
            tone: "warn".to_string(),
        });
        next_actions.push("Remove expired items or use safe items first.".to_string());
    }
    if expiring_soon_count > 0 {
        reasons.push(PantryScoreReasonDto {
            label: "Use soon".to_string(),
            detail: format!("{expiring_soon_count} item(s) expire within 7 days."),
            tone: "warn".to_string(),
        });
        next_actions.push("Plan meals around pantry items expiring this week.".to_string());
    }
    if low_stock_count > 0 {
        reasons.push(PantryScoreReasonDto {
            label: "Low stock".to_string(),
            detail: format!("{low_stock_count} item(s) are at or below their low-stock threshold."),
            tone: "warn".to_string(),
        });
        next_actions.push("Move needed staples into Shopping before the next shop.".to_string());
    }
    if missing_expiry_ratio >= 0.4 {
        reasons.push(PantryScoreReasonDto {
            label: "Missing dates".to_string(),
            detail: format!("{missing_expiry_count} item(s) do not have use-by dates."),
            tone: "neutral".to_string(),
        });
        next_actions.push("Add use-by dates to refrigerated or opened items.".to_string());
    }
    if storage_location_count == 0 {
        reasons.push(PantryScoreReasonDto {
            label: "No locations".to_string(),
            detail: "Locations make fridge, freezer, and pantry review faster.".to_string(),
            tone: "neutral".to_string(),
        });
        next_actions.push("Add storage locations for active pantry items.".to_string());
    }
    if active_item_count < 5 {
        reasons.push(PantryScoreReasonDto {
            label: "Light pantry".to_string(),
            detail: "A few more staples will improve recipe and shopping suggestions.".to_string(),
            tone: "neutral".to_string(),
        });
    }
    if reasons.is_empty() {
        reasons.push(PantryScoreReasonDto {
            label: "Ready to cook".to_string(),
            detail: "Pantry stock, locations, and use-by dates look healthy.".to_string(),
            tone: "good".to_string(),
        });
        next_actions.push("Use pantry-ready recipes or plan meals for the week.".to_string());
    }

    PantryScoreResponse {
        score,
        status: pantry_score_status(score).to_string(),
        active_item_count,
        low_stock_count,
        expiring_soon_count,
        expired_count,
        missing_expiry_count,
        storage_location_count,
        reasons,
        next_actions,
    }
}

pub(crate) fn expiring_pantry_items_from_items(
    items: &[PantryItemDto],
    today: NaiveDate,
    days: i64,
) -> Vec<ExpiringPantryItemDto> {
    let cutoff = today + Duration::days(days);
    let mut expiring_items = items
        .iter()
        .filter(|item| item.status == "active")
        .filter_map(|item| {
            let expires_on = item.expires_on?;
            if expires_on > cutoff {
                return None;
            }
            let days_until_expiry = days_until_date(expires_on, today);
            Some(ExpiringPantryItemDto {
                item: item.clone(),
                days_until_expiry,
                urgency: pantry_expiry_urgency(days_until_expiry).to_string(),
            })
        })
        .collect::<Vec<_>>();

    expiring_items.sort_by(|left, right| {
        left.days_until_expiry
            .cmp(&right.days_until_expiry)
            .then_with(|| left.item.name.cmp(&right.item.name))
    });
    expiring_items
}

pub async fn consume_pantry_for_user(
    state: &AppState,
    user_id: Uuid,
    needs: &[PantryNeed],
    scale: f64,
) -> Result<Vec<PantryConsumptionDto>, AppError> {
    if scale <= 0.0 {
        return Err(AppError::bad_request("pantry consumption scale must be greater than zero"));
    }

    let rows = accessible_pantry_item_records_for_user(state, user_id).await?;
    let mut items = rows
        .into_iter()
        .map(|record| {
            let private = record.decrypt_private(state)?;
            Ok(PantryWorkingItem { record, private })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    let mut results = Vec::with_capacity(needs.len());

    for need in needs {
        let requested_quantity = need.quantity.map(|quantity| quantity * scale);
        let mut remaining = requested_quantity.unwrap_or(0.0);
        let mut consumed = 0.0;
        let mut pantry_item_ids = Vec::new();

        if let Some(_quantity) = requested_quantity {
            for item in items.iter_mut() {
                if remaining <= 0.000_001 {
                    break;
                }
                if item.record.status != "active" || !pantry_private_matches_need(item, need) {
                    continue;
                }
                if !units_compatible(need.quantity_unit.as_deref(), item.private.quantity_unit.as_deref()) {
                    continue;
                }

                let Some(current_quantity) = item.private.quantity else {
                    continue;
                };
                if current_quantity <= 0.0 {
                    continue;
                }

                let taken = current_quantity.min(remaining);
                let next_quantity = (current_quantity - taken).max(0.0);
                remaining -= taken;
                consumed += taken;
                item.private.quantity = Some(next_quantity);
                if next_quantity <= 0.000_001 {
                    item.record.status = "depleted".to_string();
                }
                update_pantry_private(state, &item.record, &item.private).await?;
                pantry_item_ids.push(item.record.id);
            }
        }

        results.push(PantryConsumptionDto {
            ingredient_name: need.name.clone(),
            requested_quantity,
            quantity_unit: clean_optional(need.quantity_unit.as_deref()),
            consumed_quantity: consumed,
            remaining_needed: requested_quantity.map(|_| remaining.max(0.0)),
            pantry_item_ids,
        });
    }

    Ok(results)
}

#[utoipa::path(
    post,
    path = "/api/pantry",
    tag = "pantry",
    request_body = CreatePantryItemRequest,
    responses((status = 200, body = PantryItemDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_pantry_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreatePantryItemRequest>,
) -> Result<Json<PantryItemDto>, AppError> {
    Ok(Json(
        create_pantry_item_for_user(&state, auth.user.id, payload).await?,
    ))
}

pub async fn create_pantry_item_for_user(
    state: &AppState,
    user_id: Uuid,
    payload: CreatePantryItemRequest,
) -> Result<PantryItemDto, AppError> {
    if let Some(food_id) = payload.food_id {
        accessible_food(state, user_id, food_id).await?;
    }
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
        household_id_for_visibility(state, user_id, &visibility, payload.household_id).await?;
    let private = PantryItemPrivateData {
        name: clean_required(&payload.name, "pantry item name")?,
        quantity: valid_quantity(payload.quantity, "quantity")?,
        quantity_unit: clean_optional(payload.quantity_unit.as_deref()),
        storage_location: clean_optional(payload.storage_location.as_deref()),
        low_stock_threshold: valid_quantity(payload.low_stock_threshold, "low stock threshold")?,
        notes: clean_optional(payload.notes.as_deref()),
    };
    let item_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::shared(user_id, &visibility, household_id), "pantry_items.item.v1", &private)?;

    sqlx::query_as::<_, PantryItemRecord>(
        r#"
        INSERT INTO pantry_items (
          id, user_id, household_id, food_id, visibility, status, expires_on, item_ciphertext
        )
        VALUES ($1, $2, $3, $4, $5, 'active', $6, $7)
        RETURNING
          id, user_id, household_id, food_id, visibility, status, expires_on,
          item_ciphertext, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(household_id)
    .bind(payload.food_id)
    .bind(visibility)
    .bind(payload.expires_on)
    .bind(item_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(state)
}

#[utoipa::path(
    get,
    path = "/api/pantry/{item_id}",
    tag = "pantry",
    responses((status = 200, body = PantryItemDto), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_pantry_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(item_id): Path<Uuid>,
) -> Result<Json<PantryItemDto>, AppError> {
    ensure_item_access(&state, auth.user.id, item_id).await?;
    Ok(Json(fetch_item(&state, item_id).await?))
}

#[utoipa::path(
    patch,
    path = "/api/pantry/{item_id}",
    tag = "pantry",
    request_body = UpdatePantryItemRequest,
    responses((status = 200, body = PantryItemDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_pantry_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(item_id): Path<Uuid>,
    Json(payload): Json<UpdatePantryItemRequest>,
) -> Result<Json<PantryItemDto>, AppError> {
    let access = ensure_item_access(&state, auth.user.id, item_id).await?;
    if let Some(food_id) = payload.food_id {
        accessible_food(&state, auth.user.id, food_id).await?;
    }

    let current = fetch_item(&state, item_id).await?;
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
    let private = PantryItemPrivateData {
        name: payload
            .name
            .as_deref()
            .map(|value| clean_required(value, "pantry item name"))
            .transpose()?
            .unwrap_or(current.name),
        quantity: valid_quantity(payload.quantity, "quantity")?.or(current.quantity),
        quantity_unit: payload
            .quantity_unit
            .as_deref()
            .map(|value| clean_optional(Some(value)))
            .unwrap_or(current.quantity_unit),
        storage_location: payload
            .storage_location
            .as_deref()
            .map(|value| clean_optional(Some(value)))
            .unwrap_or(current.storage_location),
        low_stock_threshold: valid_quantity(payload.low_stock_threshold, "low stock threshold")?
            .or(current.low_stock_threshold),
        notes: payload
            .notes
            .as_deref()
            .map(|value| clean_optional(Some(value)))
            .unwrap_or(current.notes),
    };
    let item_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::shared(access.user_id, &visibility, household_id), "pantry_items.item.v1", &private)?;

    sqlx::query(
        r#"
        UPDATE pantry_items
        SET household_id = $1,
            food_id = $2,
            visibility = $3,
            status = $4,
            expires_on = $5,
            item_ciphertext = $6,
            updated_at = now()
        WHERE id = $7
        "#,
    )
    .bind(household_id)
    .bind(payload.food_id.or(current.food_id))
    .bind(visibility)
    .bind(status)
    .bind(payload.expires_on.or(current.expires_on))
    .bind(item_ciphertext)
    .bind(item_id)
    .execute(&state.pool)
    .await?;

    Ok(Json(fetch_item(&state, item_id).await?))
}

#[utoipa::path(
    delete,
    path = "/api/pantry/{item_id}",
    tag = "pantry",
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_pantry_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(item_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    ensure_item_access(&state, auth.user.id, item_id).await?;
    sqlx::query("DELETE FROM pantry_items WHERE id = $1")
        .bind(item_id)
        .execute(&state.pool)
        .await?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

async fn fetch_item(state: &AppState, item_id: Uuid) -> Result<PantryItemDto, AppError> {
    sqlx::query_as::<_, PantryItemRecord>(
        r#"
        SELECT
          id, user_id, household_id, food_id, visibility, status, expires_on,
          item_ciphertext, created_at, updated_at
        FROM pantry_items
        WHERE id = $1
        "#,
    )
    .bind(item_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("pantry item was not found"))?
    .decrypt(state)
}

async fn accessible_pantry_item_records_for_user(
    state: &AppState,
    user_id: Uuid,
) -> Result<Vec<PantryItemRecord>, AppError> {
    sqlx::query_as::<_, PantryItemRecord>(
        r#"
        SELECT
          id, user_id, household_id, food_id, visibility, status, expires_on,
          item_ciphertext, created_at, updated_at
        FROM pantry_items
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
        ORDER BY expires_on ASC NULLS LAST, updated_at DESC
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(AppError::from)
}

async fn update_pantry_private(
    state: &AppState,
    record: &PantryItemRecord,
    private: &PantryItemPrivateData,
) -> Result<(), AppError> {
    let item_ciphertext = state
        .crypto
        .encrypt_json(record.key_scope(), "pantry_items.item.v1", private)?;
    sqlx::query(
        r#"
        UPDATE pantry_items
        SET status = $1,
            item_ciphertext = $2,
            updated_at = now()
        WHERE id = $3
        "#,
    )
    .bind(&record.status)
    .bind(item_ciphertext)
    .bind(record.id)
    .execute(&state.pool)
    .await?;
    Ok(())
}

struct PantryWorkingItem {
    record: PantryItemRecord,
    private: PantryItemPrivateData,
}

pub fn pantry_availability_from_items(
    items: &[PantryItemDto],
    need: &PantryNeed,
    scale: f64,
) -> PantryIngredientAvailability {
    let requested_quantity = need.quantity.map(|quantity| quantity * scale);
    let mut pantry_item_ids = Vec::new();
    let mut available_quantity = 0.0;
    let mut has_quantity = false;

    for item in items {
        if item.status != "active" || !pantry_item_matches_need(item, need) {
            continue;
        }
        pantry_item_ids.push(item.id);
        if units_compatible(need.quantity_unit.as_deref(), item.quantity_unit.as_deref()) {
            if let Some(quantity) = item.quantity {
                available_quantity += quantity;
                has_quantity = true;
            }
        }
    }

    let has_item = !pantry_item_ids.is_empty();
    let has_enough = match requested_quantity {
        Some(quantity) => has_quantity && available_quantity + 0.000_001 >= quantity,
        None => has_item,
    };

    PantryIngredientAvailability {
        has_item,
        has_enough,
        available_quantity: has_quantity.then_some(available_quantity),
        pantry_item_ids,
    }
}

fn pantry_item_matches_need(item: &PantryItemDto, need: &PantryNeed) -> bool {
    if let (Some(left), Some(right)) = (item.food_id, need.food_id) {
        return left == right;
    }
    names_match(&item.name, &need.name)
}

fn pantry_private_matches_need(item: &PantryWorkingItem, need: &PantryNeed) -> bool {
    if let (Some(left), Some(right)) = (item.record.food_id, need.food_id) {
        return left == right;
    }
    names_match(&item.private.name, &need.name)
}

fn names_match(left: &str, right: &str) -> bool {
    let left = normalized_name(left);
    let right = normalized_name(right);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    left == right || (left.len() > 3 && right.contains(&left)) || (right.len() > 3 && left.contains(&right))
}

fn normalized_name(value: &str) -> String {
    value
        .chars()
        .filter_map(|ch| {
            if ch.is_ascii_alphanumeric() {
                Some(ch.to_ascii_lowercase())
            } else if ch.is_whitespace() || matches!(ch, '-' | '_' | '/') {
                Some(' ')
            } else {
                None
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn units_compatible(left: Option<&str>, right: Option<&str>) -> bool {
    let left = clean_optional(left).map(|value| value.to_lowercase());
    let right = clean_optional(right).map(|value| value.to_lowercase());
    match (left.as_deref(), right.as_deref()) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

fn days_until_date(date: NaiveDate, today: NaiveDate) -> i64 {
    date.signed_duration_since(today).num_days()
}

fn pantry_expiry_urgency(days_until_expiry: i64) -> &'static str {
    if days_until_expiry < 0 {
        "expired"
    } else if days_until_expiry == 0 {
        "today"
    } else if days_until_expiry <= 2 {
        "urgent"
    } else if days_until_expiry <= EXPIRING_SOON_DAYS {
        "soon"
    } else {
        "upcoming"
    }
}

fn pantry_score_status(score: i32) -> &'static str {
    if score >= 85 {
        "ready"
    } else if score >= 65 {
        "watch"
    } else if score >= 40 {
        "needs_attention"
    } else {
        "restock"
    }
}

async fn ensure_item_access(
    state: &AppState,
    user_id: Uuid,
    item_id: Uuid,
) -> Result<PantryItemAccessRecord, AppError> {
    let item = sqlx::query_as::<_, PantryItemAccessRecord>(
        r#"
        SELECT user_id, household_id, visibility
        FROM pantry_items
        WHERE id = $1
        "#,
    )
    .bind(item_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("pantry item was not found"))?;

    if item.user_id == user_id {
        return Ok(item);
    }
    if item.visibility == "household" {
        if let Some(household_id) = item.household_id {
            ensure_household_member(state, user_id, household_id).await?;
            return Ok(item);
        }
    }

    Err(AppError::not_found("pantry item was not found"))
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
    if matches!(value.as_str(), "active" | "depleted" | "archived") {
        Ok(value)
    } else {
        Err(AppError::bad_request(
            "status must be active, depleted, or archived",
        ))
    }
}

fn valid_quantity(value: Option<f64>, label: &str) -> Result<Option<f64>, AppError> {
    if let Some(value) = value {
        if value < 0.0 {
            return Err(AppError::bad_request(format!("{label} cannot be negative")));
        }
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, day).expect("valid test date")
    }

    fn pantry_item(
        name: &str,
        quantity: Option<f64>,
        low_stock_threshold: Option<f64>,
        expires_on: Option<NaiveDate>,
        storage_location: Option<&str>,
        status: &str,
    ) -> PantryItemDto {
        let now = Utc::now();
        let is_low_stock = match (quantity, low_stock_threshold) {
            (Some(quantity), Some(threshold)) => quantity <= threshold,
            _ => false,
        };

        PantryItemDto {
            id: Uuid::new_v4(),
            household_id: None,
            food_id: None,
            name: name.to_string(),
            quantity,
            quantity_unit: Some("serving".to_string()),
            storage_location: storage_location.map(ToOwned::to_owned),
            low_stock_threshold,
            expires_on,
            visibility: "private".to_string(),
            status: status.to_string(),
            notes: None,
            is_low_stock,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn pantry_score_is_empty_without_active_items() {
        let score = pantry_score_from_items(&[], date(2));

        assert_eq!(score.score, 0);
        assert_eq!(score.status, "empty");
        assert_eq!(score.active_item_count, 0);
        assert_eq!(score.reasons[0].label, "No active pantry items");
    }

    #[test]
    fn pantry_score_penalizes_expired_expiring_and_low_stock_items() {
        let items = vec![
            pantry_item("Yogurt", Some(1.0), Some(2.0), Some(date(1)), Some("fridge"), "active"),
            pantry_item("Spinach", Some(1.0), None, Some(date(4)), Some("fridge"), "active"),
            pantry_item("Rice", Some(10.0), Some(2.0), None, Some("pantry"), "active"),
            pantry_item("Archived oats", Some(1.0), Some(2.0), Some(date(1)), Some("pantry"), "archived"),
        ];

        let score = pantry_score_from_items(&items, date(2));

        assert_eq!(score.active_item_count, 3);
        assert_eq!(score.expired_count, 1);
        assert_eq!(score.expiring_soon_count, 1);
        assert_eq!(score.low_stock_count, 1);
        assert!(score.score < 75);
        assert!(score.next_actions.iter().any(|action| action.contains("expiring this week")));
    }

    #[test]
    fn expiring_items_include_expired_and_active_items_in_date_order() {
        let items = vec![
            pantry_item("Later", Some(1.0), None, Some(date(20)), Some("pantry"), "active"),
            pantry_item("Today", Some(1.0), None, Some(date(2)), Some("fridge"), "active"),
            pantry_item("Expired", Some(1.0), None, Some(date(1)), Some("fridge"), "active"),
            pantry_item("Archived", Some(1.0), None, Some(date(1)), Some("pantry"), "archived"),
        ];

        let expiring = expiring_pantry_items_from_items(&items, date(2), 7);

        assert_eq!(expiring.len(), 2);
        assert_eq!(expiring[0].item.name, "Expired");
        assert_eq!(expiring[0].urgency, "expired");
        assert_eq!(expiring[1].item.name, "Today");
        assert_eq!(expiring[1].urgency, "today");
    }
}
