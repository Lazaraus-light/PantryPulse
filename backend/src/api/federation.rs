use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;
use utoipa::ToSchema;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/status", get(status))
}

#[derive(Serialize, ToSchema)]
pub struct FederationStatusResponse {
    pub enabled: bool,
    pub private_by_default: bool,
    pub shared_data_classes: Vec<String>,
    pub never_shared_automatically: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/api/federation/status",
    tag = "federation",
    responses((status = 200, body = FederationStatusResponse))
)]
pub async fn status(State(state): State<AppState>) -> Json<FederationStatusResponse> {
    Json(FederationStatusResponse {
        enabled: state.config.features.federation_enabled,
        private_by_default: true,
        shared_data_classes: vec![
            "goal_completion".to_string(),
            "workout_completion".to_string(),
            "weekly_summaries".to_string(),
            "challenge_progress".to_string(),
        ],
        never_shared_automatically: vec![
            "raw_food_logs".to_string(),
            "exact_body_weight".to_string(),
            "private_notes".to_string(),
            "api_tokens".to_string(),
        ],
    })
}

