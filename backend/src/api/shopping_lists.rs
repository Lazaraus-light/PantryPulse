use axum::{
    extract::{Path, State},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    api::{
        foods::accessible_food,
        pantry::{create_pantry_item_for_user, CreatePantryItemRequest},
    },
    auth::AuthenticatedUser,
    crypto::KeyScope,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_shopping_lists).post(create_shopping_list))
        .route(
            "/{list_id}",
            get(get_shopping_list)
                .patch(update_shopping_list)
                .delete(delete_shopping_list),
        )
        .route("/{list_id}/items", post(create_shopping_list_item))
        .route(
            "/{list_id}/items/{item_id}/move-to-pantry",
            post(move_shopping_list_item_to_pantry),
        )
        .route(
            "/{list_id}/items/{item_id}",
            patch(update_shopping_list_item).delete(delete_shopping_list_item),
        )
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateShoppingListRequest {
    pub name: String,
    pub household_id: Option<Uuid>,
    pub visibility: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateShoppingListRequest {
    pub name: Option<String>,
    pub household_id: Option<Uuid>,
    pub visibility: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateShoppingListItemRequest {
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub source: Option<String>,
    pub pantry_item_id: Option<Uuid>,
    pub recipe_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateShoppingListItemRequest {
    pub name: Option<String>,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub checked: Option<bool>,
    pub source: Option<String>,
    pub pantry_item_id: Option<Uuid>,
    pub recipe_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveShoppingListItemToPantryRequest {
    pub storage_location: Option<String>,
    pub low_stock_threshold: Option<f64>,
    pub expires_on: Option<NaiveDate>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShoppingListDto {
    pub id: Uuid,
    pub household_id: Option<Uuid>,
    pub name: String,
    pub status: String,
    pub visibility: String,
    pub items: Vec<ShoppingListItemDto>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShoppingListItemDto {
    pub id: Uuid,
    pub shopping_list_id: Uuid,
    pub food_id: Option<Uuid>,
    pub name: String,
    pub quantity: Option<f64>,
    pub quantity_unit: Option<String>,
    pub checked: bool,
    pub source: String,
    pub pantry_item_id: Option<Uuid>,
    pub recipe_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Serialize)]
struct ShoppingListPrivateData {
    name: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct ShoppingListItemPrivateData {
    name: String,
    quantity: Option<f64>,
    quantity_unit: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ShoppingListRecord {
    id: Uuid,
    household_id: Option<Uuid>,
    list_ciphertext: Vec<u8>,
    status: String,
    visibility: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct ShoppingListItemRecord {
    id: Uuid,
    shopping_list_id: Uuid,
    food_id: Option<Uuid>,
    checked: bool,
    source: String,
    pantry_item_id: Option<Uuid>,
    recipe_id: Option<Uuid>,
    item_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct ShoppingListAccessRecord {
    user_id: Uuid,
    household_id: Option<Uuid>,
    visibility: String,
}

impl ShoppingListAccessRecord {
    fn key_scope(&self) -> KeyScope {
        KeyScope::shared(self.user_id, &self.visibility, self.household_id)
    }
}

impl ShoppingListRecord {
    async fn decrypt_with_items(self, state: &AppState) -> Result<ShoppingListDto, AppError> {
        let private: ShoppingListPrivateData = state
            .crypto
            .decrypt_json("shopping_lists.list.v1", &self.list_ciphertext)?;
        let items = list_items_for_list(state, self.id).await?;

        Ok(ShoppingListDto {
            id: self.id,
            household_id: self.household_id,
            name: private.name,
            status: self.status,
            visibility: self.visibility,
            items,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

impl ShoppingListItemRecord {
    fn decrypt(self, state: &AppState) -> Result<ShoppingListItemDto, AppError> {
        let private: ShoppingListItemPrivateData = state
            .crypto
            .decrypt_json("shopping_lists.item.v1", &self.item_ciphertext)?;

        Ok(ShoppingListItemDto {
            id: self.id,
            shopping_list_id: self.shopping_list_id,
            food_id: self.food_id,
            name: private.name,
            quantity: private.quantity,
            quantity_unit: private.quantity_unit,
            checked: self.checked,
            source: self.source,
            pantry_item_id: self.pantry_item_id,
            recipe_id: self.recipe_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/shopping-lists",
    tag = "shopping-lists",
    responses((status = 200, body = [ShoppingListDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_shopping_lists(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<ShoppingListDto>>, AppError> {
    let rows = sqlx::query_as::<_, ShoppingListRecord>(
        r#"
        SELECT id, household_id, list_ciphertext, status, visibility, created_at, updated_at
        FROM shopping_lists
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
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;

    let mut lists = Vec::with_capacity(rows.len());
    for row in rows {
        lists.push(row.decrypt_with_items(&state).await?);
    }

    Ok(Json(lists))
}

#[utoipa::path(
    post,
    path = "/api/shopping-lists",
    tag = "shopping-lists",
    request_body = CreateShoppingListRequest,
    responses((status = 200, body = ShoppingListDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_shopping_list(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateShoppingListRequest>,
) -> Result<Json<ShoppingListDto>, AppError> {
    Ok(Json(
        create_shopping_list_for_user(&state, auth.user.id, payload).await?,
    ))
}

pub async fn create_shopping_list_for_user(
    state: &AppState,
    user_id: Uuid,
    payload: CreateShoppingListRequest,
) -> Result<ShoppingListDto, AppError> {
    let name = clean_required(&payload.name, "list name")?;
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
    let private = ShoppingListPrivateData { name };
    let list_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::shared(user_id, &visibility, household_id), "shopping_lists.list.v1", &private)?;

    let row = sqlx::query_as::<_, ShoppingListRecord>(
        r#"
        INSERT INTO shopping_lists (
          id, user_id, household_id, visibility, status, list_ciphertext
        )
        VALUES ($1, $2, $3, $4, 'active', $5)
        RETURNING id, household_id, list_ciphertext, status, visibility, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(household_id)
    .bind(visibility)
    .bind(list_ciphertext)
    .fetch_one(&state.pool)
    .await?;

    row.decrypt_with_items(state).await
}

#[utoipa::path(
    get,
    path = "/api/shopping-lists/{list_id}",
    tag = "shopping-lists",
    responses((status = 200, body = ShoppingListDto), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_shopping_list(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(list_id): Path<Uuid>,
) -> Result<Json<ShoppingListDto>, AppError> {
    ensure_list_access(&state, auth.user.id, list_id).await?;
    Ok(Json(fetch_list(&state, list_id).await?))
}

#[utoipa::path(
    patch,
    path = "/api/shopping-lists/{list_id}",
    tag = "shopping-lists",
    request_body = UpdateShoppingListRequest,
    responses((status = 200, body = ShoppingListDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_shopping_list(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(list_id): Path<Uuid>,
    Json(payload): Json<UpdateShoppingListRequest>,
) -> Result<Json<ShoppingListDto>, AppError> {
    let access = ensure_list_access(&state, auth.user.id, list_id).await?;
    ensure_list_owner(&access, auth.user.id)?;
    let current = fetch_list(&state, list_id).await?;
    let name = payload
        .name
        .as_deref()
        .map(|value| clean_required(value, "list name"))
        .transpose()?
        .unwrap_or(current.name);
    let visibility = payload
        .visibility
        .as_deref()
        .map(clean_visibility)
        .transpose()?
        .unwrap_or(current.visibility);
    let status = payload
        .status
        .as_deref()
        .map(clean_status)
        .transpose()?
        .unwrap_or(current.status);
    let household_id = household_id_for_visibility(
        &state,
        auth.user.id,
        &visibility,
        payload.household_id.or(current.household_id),
    )
    .await?;
    let private = ShoppingListPrivateData { name };
    let key_scope = KeyScope::shared(access.user_id, &visibility, household_id);
    let list_ciphertext = state
        .crypto
        .encrypt_json(key_scope, "shopping_lists.list.v1", &private)?;

    let mut tx = state.pool.begin().await?;
    sqlx::query(
        r#"
        UPDATE shopping_lists
        SET household_id = $1,
            visibility = $2,
            status = $3,
            list_ciphertext = $4,
            updated_at = now()
        WHERE id = $5
        "#,
    )
    .bind(household_id)
    .bind(visibility)
    .bind(status)
    .bind(list_ciphertext)
    .bind(list_id)
    .execute(&mut *tx)
    .await?;
    if key_scope != access.key_scope() {
        // The items are protected with the same key as their list.
        let items: Vec<(Uuid, Vec<u8>)> = sqlx::query_as(
            "SELECT id, item_ciphertext FROM shopping_list_items WHERE shopping_list_id = $1 FOR UPDATE",
        )
        .bind(list_id)
        .fetch_all(&mut *tx)
        .await?;
        for (item_id, item_ciphertext) in items {
            sqlx::query("UPDATE shopping_list_items SET item_ciphertext = $2 WHERE id = $1")
                .bind(item_id)
                .bind(state.crypto.reencrypt(key_scope, "shopping_lists.item.v1", &item_ciphertext)?)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;

    Ok(Json(fetch_list(&state, list_id).await?))
}

#[utoipa::path(
    delete,
    path = "/api/shopping-lists/{list_id}",
    tag = "shopping-lists",
    responses((status = 204), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_shopping_list(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(list_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    let access = ensure_list_access(&state, auth.user.id, list_id).await?;
    ensure_list_owner(&access, auth.user.id)?;
    sqlx::query("DELETE FROM shopping_lists WHERE id = $1")
        .bind(list_id)
        .execute(&state.pool)
        .await?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/shopping-lists/{list_id}/items",
    tag = "shopping-lists",
    request_body = CreateShoppingListItemRequest,
    responses((status = 200, body = ShoppingListDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_shopping_list_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(list_id): Path<Uuid>,
    Json(payload): Json<CreateShoppingListItemRequest>,
) -> Result<Json<ShoppingListDto>, AppError> {
    Ok(Json(
        add_shopping_list_item_for_user(&state, auth.user.id, list_id, payload).await?,
    ))
}

pub async fn add_shopping_list_item_for_user(
    state: &AppState,
    user_id: Uuid,
    list_id: Uuid,
    payload: CreateShoppingListItemRequest,
) -> Result<ShoppingListDto, AppError> {
    let access = ensure_list_access(state, user_id, list_id).await?;
    if let Some(food_id) = payload.food_id {
        accessible_food(state, user_id, food_id).await?;
    }
    let item_ciphertext = item_ciphertext(
        state,
        &access,
        ShoppingListItemPrivateData {
            name: clean_required(&payload.name, "item name")?,
            quantity: valid_quantity(payload.quantity)?,
            quantity_unit: clean_optional(payload.quantity_unit.as_deref()),
        },
    )?;
    let source = clean_source(payload.source.as_deref())?;

    sqlx::query(
        r#"
        INSERT INTO shopping_list_items (
          id, shopping_list_id, food_id, checked, source, pantry_item_id, recipe_id, item_ciphertext
        )
        VALUES ($1, $2, $3, false, $4, $5, $6, $7)
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(list_id)
    .bind(payload.food_id)
    .bind(source)
    .bind(payload.pantry_item_id)
    .bind(payload.recipe_id)
    .bind(item_ciphertext)
    .execute(&state.pool)
    .await?;
    touch_list(state, list_id).await?;

    fetch_list(state, list_id).await
}

pub async fn shopping_list_for_user(
    state: &AppState,
    user_id: Uuid,
    list_id: Uuid,
) -> Result<ShoppingListDto, AppError> {
    ensure_list_access(state, user_id, list_id).await?;
    fetch_list(state, list_id).await
}

#[utoipa::path(
    patch,
    path = "/api/shopping-lists/{list_id}/items/{item_id}",
    tag = "shopping-lists",
    request_body = UpdateShoppingListItemRequest,
    responses((status = 200, body = ShoppingListDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn update_shopping_list_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path((list_id, item_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<UpdateShoppingListItemRequest>,
) -> Result<Json<ShoppingListDto>, AppError> {
    let access = ensure_list_access(&state, auth.user.id, list_id).await?;
    let current = fetch_item(&state, list_id, item_id).await?;
    if let Some(food_id) = current.food_id {
        accessible_food(&state, auth.user.id, food_id).await?;
    }
    let item_ciphertext = item_ciphertext(
        &state,
        &access,
        ShoppingListItemPrivateData {
            name: payload
                .name
                .as_deref()
                .map(|value| clean_required(value, "item name"))
                .transpose()?
                .unwrap_or(current.name),
            quantity: valid_quantity(payload.quantity)?.or(current.quantity),
            quantity_unit: payload
                .quantity_unit
                .as_deref()
                .map(|value| clean_optional(Some(value)))
                .unwrap_or(current.quantity_unit),
        },
    )?;
    let source = payload
        .source
        .as_deref()
        .map(|value| clean_source(Some(value)))
        .transpose()?
        .unwrap_or(current.source);

    sqlx::query(
        r#"
        UPDATE shopping_list_items
        SET checked = $1,
            source = $2,
            pantry_item_id = $3,
            recipe_id = $4,
            item_ciphertext = $5,
            updated_at = now()
        WHERE id = $6 AND shopping_list_id = $7
        "#,
    )
    .bind(payload.checked.unwrap_or(current.checked))
    .bind(source)
    .bind(payload.pantry_item_id.or(current.pantry_item_id))
    .bind(payload.recipe_id.or(current.recipe_id))
    .bind(item_ciphertext)
    .bind(item_id)
    .bind(list_id)
    .execute(&state.pool)
    .await?;
    touch_list(&state, list_id).await?;

    Ok(Json(fetch_list(&state, list_id).await?))
}

#[utoipa::path(
    delete,
    path = "/api/shopping-lists/{list_id}/items/{item_id}",
    tag = "shopping-lists",
    responses((status = 200, body = ShoppingListDto), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn delete_shopping_list_item(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path((list_id, item_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ShoppingListDto>, AppError> {
    ensure_list_access(&state, auth.user.id, list_id).await?;
    let result = sqlx::query(
        r#"
        DELETE FROM shopping_list_items
        WHERE id = $1 AND shopping_list_id = $2
        "#,
    )
    .bind(item_id)
    .bind(list_id)
    .execute(&state.pool)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::not_found("shopping list item was not found"));
    }
    touch_list(&state, list_id).await?;

    Ok(Json(fetch_list(&state, list_id).await?))
}

#[utoipa::path(
    post,
    path = "/api/shopping-lists/{list_id}/items/{item_id}/move-to-pantry",
    tag = "shopping-lists",
    request_body = MoveShoppingListItemToPantryRequest,
    responses((status = 200, body = ShoppingListDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn move_shopping_list_item_to_pantry(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path((list_id, item_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<MoveShoppingListItemToPantryRequest>,
) -> Result<Json<ShoppingListDto>, AppError> {
    let access = ensure_list_access(&state, auth.user.id, list_id).await?;
    let item = fetch_item(&state, list_id, item_id).await?;
    let household_id = if access.visibility == "household" {
        access.household_id
    } else {
        None
    };
    let visibility = if household_id.is_some() {
        "household"
    } else {
        "private"
    };
    let pantry_item = create_pantry_item_for_user(
        &state,
        auth.user.id,
        CreatePantryItemRequest {
            food_id: item.food_id,
            name: item.name,
            quantity: item.quantity,
            quantity_unit: item.quantity_unit,
            storage_location: payload.storage_location,
            low_stock_threshold: payload.low_stock_threshold,
            expires_on: payload.expires_on,
            household_id,
            visibility: Some(visibility.to_string()),
            notes: payload.notes,
        },
    )
    .await?;

    sqlx::query(
        r#"
        UPDATE shopping_list_items
        SET checked = true,
            source = 'pantry',
            pantry_item_id = $1,
            updated_at = now()
        WHERE id = $2 AND shopping_list_id = $3
        "#,
    )
    .bind(pantry_item.id)
    .bind(item_id)
    .bind(list_id)
    .execute(&state.pool)
    .await?;
    touch_list(&state, list_id).await?;

    Ok(Json(fetch_list(&state, list_id).await?))
}

async fn fetch_list(state: &AppState, list_id: Uuid) -> Result<ShoppingListDto, AppError> {
    sqlx::query_as::<_, ShoppingListRecord>(
        r#"
        SELECT id, household_id, list_ciphertext, status, visibility, created_at, updated_at
        FROM shopping_lists
        WHERE id = $1
        "#,
    )
    .bind(list_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("shopping list was not found"))?
    .decrypt_with_items(state)
    .await
}

async fn fetch_item(
    state: &AppState,
    list_id: Uuid,
    item_id: Uuid,
) -> Result<ShoppingListItemDto, AppError> {
    sqlx::query_as::<_, ShoppingListItemRecord>(
        r#"
        SELECT
          id, shopping_list_id, food_id, checked, source, pantry_item_id,
          recipe_id, item_ciphertext, created_at, updated_at
        FROM shopping_list_items
        WHERE id = $1 AND shopping_list_id = $2
        "#,
    )
    .bind(item_id)
    .bind(list_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("shopping list item was not found"))?
    .decrypt(state)
}

async fn list_items_for_list(
    state: &AppState,
    list_id: Uuid,
) -> Result<Vec<ShoppingListItemDto>, AppError> {
    let rows = sqlx::query_as::<_, ShoppingListItemRecord>(
        r#"
        SELECT
          id, shopping_list_id, food_id, checked, source, pantry_item_id,
          recipe_id, item_ciphertext, created_at, updated_at
        FROM shopping_list_items
        WHERE shopping_list_id = $1
        ORDER BY checked ASC, updated_at DESC
        "#,
    )
    .bind(list_id)
    .fetch_all(&state.pool)
    .await?;

    rows.into_iter()
        .map(|row| row.decrypt(state))
        .collect::<Result<Vec<_>, _>>()
}

async fn ensure_list_access(
    state: &AppState,
    user_id: Uuid,
    list_id: Uuid,
) -> Result<ShoppingListAccessRecord, AppError> {
    let list = sqlx::query_as::<_, ShoppingListAccessRecord>(
        r#"
        SELECT user_id, household_id, visibility
        FROM shopping_lists
        WHERE id = $1
        "#,
    )
    .bind(list_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("shopping list was not found"))?;

    if list.user_id == user_id {
        return Ok(list);
    }

    if list.visibility == "household" {
        if let Some(household_id) = list.household_id {
            ensure_household_member(state, user_id, household_id).await?;
            return Ok(list);
        }
    }

    Err(AppError::not_found("shopping list was not found"))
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

async fn touch_list(state: &AppState, list_id: Uuid) -> Result<(), AppError> {
    sqlx::query("UPDATE shopping_lists SET updated_at = now() WHERE id = $1")
        .bind(list_id)
        .execute(&state.pool)
        .await?;
    Ok(())
}

fn item_ciphertext(
    state: &AppState,
    list: &ShoppingListAccessRecord,
    private: ShoppingListItemPrivateData,
) -> Result<Vec<u8>, AppError> {
    Ok(state
        .crypto
        .encrypt_json(list.key_scope(), "shopping_lists.item.v1", &private)?)
}

fn clean_required(value: &str, label: &str) -> Result<String, AppError> {
    let value = value.trim();
    if value.is_empty() {
        Err(AppError::bad_request(format!("{label} is required")))
    } else {
        Ok(value.to_string())
    }
}

fn ensure_list_owner(access: &ShoppingListAccessRecord, user_id: Uuid) -> Result<(), AppError> {
    if access.user_id == user_id {
        Ok(())
    } else {
        Err(AppError::forbidden("shopping list owner access is required"))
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
    if matches!(value.as_str(), "active" | "archived") {
        Ok(value)
    } else {
        Err(AppError::bad_request("status must be active or archived"))
    }
}

fn clean_source(value: Option<&str>) -> Result<String, AppError> {
    let value = value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("manual")
        .to_lowercase();
    if matches!(value.as_str(), "manual" | "food" | "recipe" | "pantry") {
        Ok(value)
    } else {
        Err(AppError::bad_request(
            "source must be manual, food, recipe, or pantry",
        ))
    }
}

fn valid_quantity(value: Option<f64>) -> Result<Option<f64>, AppError> {
    if let Some(value) = value {
        if value < 0.0 {
            return Err(AppError::bad_request("quantity cannot be negative"));
        }
    }
    Ok(value)
}
