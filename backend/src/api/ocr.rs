use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    api::foods::{create_food_for_user, CreateFoodRequest, FoodDto},
    auth::AuthenticatedUser,
    crypto::KeyScope,
    error::{AppError, ErrorResponse},
    rate_limit::enforce_rate_limit,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/drafts", get(list_drafts).post(create_draft))
        .route("/drafts/{draft_id}/confirm", post(confirm_draft))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateOcrDraftRequest {
    pub raw_text: String,
    pub image_reference: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct ConfirmDraftRequest {
    pub food: Option<CreateFoodRequest>,
    pub visibility: Option<String>,
    pub household_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct FoodEntryDraftDto {
    pub id: Uuid,
    pub source: String,
    pub status: String,
    pub raw_text: String,
    pub image_reference: Option<String>,
    pub parsed_food: CreateFoodRequest,
    pub warnings: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct ConfirmDraftResponse {
    pub draft: FoodEntryDraftDto,
    pub food: FoodDto,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct FoodEntryDraftPrivateData {
    pub raw_text: String,
    pub image_reference: Option<String>,
    pub parsed_food: CreateFoodRequest,
    pub warnings: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct EncryptedDraftRecord {
    id: Uuid,
    source: String,
    status: String,
    draft_ciphertext: Vec<u8>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl EncryptedDraftRecord {
    fn decrypt(self, state: &AppState) -> Result<FoodEntryDraftDto, AppError> {
        let private: FoodEntryDraftPrivateData = state
            .crypto
            .decrypt_json("food_entry_drafts.v1", &self.draft_ciphertext)?;

        Ok(FoodEntryDraftDto {
            id: self.id,
            source: self.source,
            status: self.status,
            raw_text: private.raw_text,
            image_reference: private.image_reference,
            parsed_food: private.parsed_food,
            warnings: private.warnings,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/ocr/drafts",
    tag = "ocr",
    responses((status = 200, body = [FoodEntryDraftDto]), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn list_drafts(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<Vec<FoodEntryDraftDto>>, AppError> {
    let rows = sqlx::query_as::<_, EncryptedDraftRecord>(
        r#"
        SELECT id, source, status, draft_ciphertext, created_at, updated_at
        FROM food_entry_drafts
        WHERE user_id = $1
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(auth.user.id)
    .fetch_all(&state.pool)
    .await?;

    let drafts = rows
        .into_iter()
        .map(|row| row.decrypt(&state))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Json(drafts))
}

#[utoipa::path(
    post,
    path = "/api/ocr/drafts",
    tag = "ocr",
    request_body = CreateOcrDraftRequest,
    responses((status = 200, body = FoodEntryDraftDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_draft(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateOcrDraftRequest>,
) -> Result<Json<FoodEntryDraftDto>, AppError> {
    enforce_rate_limit(
        &state,
        "ocr.drafts.create.user",
        &auth.user.id.to_string(),
        state.config.ocr_draft_rate_limit_attempts,
    )
    .await?;

    if !state.config.features.ocr_enabled {
        return Err(AppError::forbidden("OCR is disabled"));
    }

    let raw_text = payload.raw_text.trim();
    if raw_text.is_empty() {
        return Err(AppError::bad_request("OCR text is required"));
    }

    let private = build_draft_private_data(raw_text, payload.image_reference, "ocr");
    let draft = insert_draft(&state, auth.user.id, "ocr", &private).await?;
    Ok(Json(draft))
}

#[utoipa::path(
    post,
    path = "/api/ocr/drafts/{draft_id}/confirm",
    tag = "ocr",
    request_body = ConfirmDraftRequest,
    responses((status = 200, body = ConfirmDraftResponse), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 404, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn confirm_draft(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Path(draft_id): Path<Uuid>,
    Json(payload): Json<ConfirmDraftRequest>,
) -> Result<Json<ConfirmDraftResponse>, AppError> {
    let draft = load_draft(&state, auth.user.id, draft_id).await?;
    if draft.status != "pending" {
        return Err(AppError::bad_request("draft has already been reviewed"));
    }

    let ConfirmDraftRequest {
        food,
        visibility,
        household_id,
    } = payload;
    let visibility = visibility
        .unwrap_or_else(|| "local".to_string())
        .trim()
        .to_lowercase();
    if visibility == "instance" {
        auth.require_admin()?;
    }

    let food_payload = food.unwrap_or_else(|| draft.parsed_food.clone());
    let food = create_food_for_user(
        &state,
        auth.user.id,
        food_payload,
        &visibility,
        household_id,
    )
    .await?;

    set_draft_status(&state, auth.user.id, draft_id, "confirmed").await?;
    let confirmed_draft = load_draft(&state, auth.user.id, draft_id).await?;

    Ok(Json(ConfirmDraftResponse {
        draft: confirmed_draft,
        food,
    }))
}

pub async fn create_ai_draft(
    state: &AppState,
    user_id: Uuid,
    input_text: &str,
) -> Result<FoodEntryDraftDto, AppError> {
    let private = build_draft_private_data(input_text, None, "ai");
    insert_draft(state, user_id, "ai", &private).await
}

fn build_draft_private_data(
    raw_text: &str,
    image_reference: Option<String>,
    source: &str,
) -> FoodEntryDraftPrivateData {
    let (parsed_food, mut warnings) = parse_food_text(raw_text);
    if source == "ai" {
        warnings.push("AI output requires user confirmation before saving.".to_string());
    }

    FoodEntryDraftPrivateData {
        raw_text: raw_text.to_string(),
        image_reference,
        parsed_food,
        warnings,
    }
}

async fn insert_draft(
    state: &AppState,
    user_id: Uuid,
    source: &str,
    private: &FoodEntryDraftPrivateData,
) -> Result<FoodEntryDraftDto, AppError> {
    let draft_ciphertext = state
        .crypto
        .encrypt_json(KeyScope::User(user_id), "food_entry_drafts.v1", private)?;

    sqlx::query_as::<_, EncryptedDraftRecord>(
        r#"
        INSERT INTO food_entry_drafts (id, user_id, source, status, draft_ciphertext)
        VALUES ($1, $2, $3, 'pending', $4)
        RETURNING id, source, status, draft_ciphertext, created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(source)
    .bind(draft_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(state)
}

async fn load_draft(
    state: &AppState,
    user_id: Uuid,
    draft_id: Uuid,
) -> Result<FoodEntryDraftDto, AppError> {
    sqlx::query_as::<_, EncryptedDraftRecord>(
        r#"
        SELECT id, source, status, draft_ciphertext, created_at, updated_at
        FROM food_entry_drafts
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(draft_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("draft was not found"))?
    .decrypt(state)
}

async fn set_draft_status(
    state: &AppState,
    user_id: Uuid,
    draft_id: Uuid,
    status: &str,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        UPDATE food_entry_drafts
        SET status = $1, updated_at = now()
        WHERE id = $2 AND user_id = $3
        "#,
    )
    .bind(status)
    .bind(draft_id)
    .bind(user_id)
    .execute(&state.pool)
    .await?;

    Ok(())
}

fn parse_food_text(raw_text: &str) -> (CreateFoodRequest, Vec<String>) {
    let lines = raw_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let mut warnings = Vec::new();

    let name = lines
        .iter()
        .find(|line| !looks_like_nutrition_line(line))
        .map(|line| (*line).to_string())
        .unwrap_or_else(|| {
            warnings.push("Food name was not detected.".to_string());
            "Scanned food".to_string()
        });

    let calories = number_for(&lines, &["calories", "energy", "kcal"]).unwrap_or_else(|| {
        warnings.push("Calories were not detected.".to_string());
        0.0
    });
    let protein = number_for(&lines, &["protein"]).unwrap_or(0.0);
    let carbs = number_for(&lines, &["carbohydrate", "carbs"]).unwrap_or(0.0);
    let sugar = number_for(&lines, &["sugar", "sugars"]).unwrap_or(0.0);
    let fat = number_for(&lines, &["total fat", "fat"]).unwrap_or(0.0);
    let fiber = number_for(&lines, &["fiber", "fibre"]).unwrap_or(0.0);
    let sodium = number_for(&lines, &["sodium", "salt"]).unwrap_or(0.0);
    let (serving_size_amount, serving_size_unit) =
        serving_size(&lines).unwrap_or((1.0, "serving".to_string()));

    (
        CreateFoodRequest {
            barcode: None,
            name,
            brand: None,
            serving_size_amount,
            serving_size_unit,
            calories_per_serving: calories,
            protein_g: protein,
            carbs_g: carbs,
            fat_g: fat,
            fiber_g: Some(fiber),
            sugar_g: Some(sugar),
            sodium_mg: Some(sodium),
        },
        warnings,
    )
}

fn looks_like_nutrition_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    [
        "calorie",
        "energy",
        "protein",
        "carbohydrate",
        "carbs",
        "fat",
        "fiber",
        "fibre",
        "sugar",
        "sodium",
        "salt",
        "serving",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn number_for(lines: &[&str], labels: &[&str]) -> Option<f64> {
    lines.iter().find_map(|line| {
        let lower = line.to_lowercase();
        if labels.iter().any(|label| lower.contains(label)) {
            first_number(line)
        } else {
            None
        }
    })
}

fn serving_size(lines: &[&str]) -> Option<(f64, String)> {
    let line = lines
        .iter()
        .find(|line| line.to_lowercase().contains("serving"))?;
    let amount = first_number(line)?;
    let unit = line
        .split_whitespace()
        .skip_while(|part| first_number(part).is_none())
        .skip(1)
        .next()
        .map(|unit| unit.trim_matches(|ch: char| !ch.is_ascii_alphabetic()))
        .filter(|unit| !unit.is_empty())
        .unwrap_or("serving")
        .to_string();

    Some((amount, unit))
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
