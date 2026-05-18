use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    api::ocr::{create_ai_draft, FoodEntryDraftDto},
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    rate_limit::enforce_rate_limit,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/status", get(status))
        .route("/food-drafts", post(create_food_draft))
}

#[derive(Serialize, ToSchema)]
pub struct AiStatusResponse {
    pub enabled: bool,
    pub provider_mode: String,
    pub custom_endpoint_configured: bool,
    pub auto_save_allowed: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateAiFoodDraftRequest {
    pub input_text: String,
}

#[utoipa::path(
    get,
    path = "/api/ai/status",
    tag = "ai",
    responses((status = 200, body = AiStatusResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn status(
    State(state): State<AppState>,
    _auth: AuthenticatedUser,
) -> Json<AiStatusResponse> {
    Json(AiStatusResponse {
        enabled: state.config.features.ai_assist_enabled,
        provider_mode: state.config.ai_provider_mode.clone(),
        custom_endpoint_configured: state.config.ai_provider_endpoint.is_some(),
        auto_save_allowed: false,
    })
}

#[utoipa::path(
    post,
    path = "/api/ai/food-drafts",
    tag = "ai",
    request_body = CreateAiFoodDraftRequest,
    responses((status = 200, body = FoodEntryDraftDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 429, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn create_food_draft(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<CreateAiFoodDraftRequest>,
) -> Result<Json<FoodEntryDraftDto>, AppError> {
    enforce_rate_limit(
        &state,
        "ai.food_drafts.create.user",
        &auth.user.id.to_string(),
        state.config.ai_draft_rate_limit_attempts,
    )
    .await?;

    if !state.config.features.ai_assist_enabled {
        return Err(AppError::forbidden("AI assist is disabled"));
    }
    if state.config.ai_provider_mode == "disabled" {
        return Err(AppError::forbidden("AI provider mode is disabled"));
    }
    if !matches!(state.config.ai_provider_mode.as_str(), "local" | "custom") {
        return Err(AppError::bad_request(
            "configured AI provider mode is not implemented yet",
        ));
    }

    let input_text = payload.input_text.trim();
    if input_text.is_empty() {
        return Err(AppError::bad_request("AI input text is required"));
    }

    let draft = create_ai_draft(&state, auth.user.id, input_text).await?;
    Ok(Json(draft))
}
