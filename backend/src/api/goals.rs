use axum::{
    extract::State,
    routing::get,
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/current", get(get_current_goal).put(upsert_current_goal))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GoalDto {
    pub id: Uuid,
    pub target_calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub step_goal: i32,
    pub goal_type: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Serialize)]
struct GoalPrivateData {
    target_calories: f64,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    fiber_g: f64,
    step_goal: i32,
    goal_type: String,
}

impl Default for GoalPrivateData {
    fn default() -> Self {
        Self {
            target_calories: 2200.0,
            protein_g: 150.0,
            carbs_g: 220.0,
            fat_g: 70.0,
            fiber_g: 30.0,
            step_goal: 8000,
            goal_type: "maintenance".to_string(),
        }
    }
}

#[derive(sqlx::FromRow)]
struct EncryptedGoalRecord {
    id: Uuid,
    goal_ciphertext: Vec<u8>,
    updated_at: DateTime<Utc>,
}

impl EncryptedGoalRecord {
    fn decrypt(self, state: &AppState) -> Result<GoalDto, AppError> {
        let private: GoalPrivateData =
            state.crypto.decrypt_json("goals.current.v1", &self.goal_ciphertext)?;

        Ok(GoalDto {
            id: self.id,
            target_calories: private.target_calories,
            protein_g: private.protein_g,
            carbs_g: private.carbs_g,
            fat_g: private.fat_g,
            fiber_g: private.fiber_g,
            step_goal: private.step_goal,
            goal_type: private.goal_type,
            updated_at: self.updated_at,
        })
    }
}

#[derive(Deserialize, ToSchema)]
pub struct UpsertGoalRequest {
    pub target_calories: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub step_goal: i32,
    pub goal_type: String,
}

#[utoipa::path(
    get,
    path = "/api/goals/current",
    tag = "goals",
    responses((status = 200, body = GoalDto), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn get_current_goal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
) -> Result<Json<GoalDto>, AppError> {
    let goal = ensure_goal(&state, auth.user.id).await?;
    Ok(Json(goal))
}

#[utoipa::path(
    put,
    path = "/api/goals/current",
    tag = "goals",
    request_body = UpsertGoalRequest,
    responses((status = 200, body = GoalDto), (status = 400, body = ErrorResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn upsert_current_goal(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Json(payload): Json<UpsertGoalRequest>,
) -> Result<Json<GoalDto>, AppError> {
    validate_goal(&payload)?;
    let private = GoalPrivateData {
        target_calories: payload.target_calories,
        protein_g: payload.protein_g,
        carbs_g: payload.carbs_g,
        fat_g: payload.fat_g,
        fiber_g: payload.fiber_g,
        step_goal: payload.step_goal,
        goal_type: payload.goal_type.trim().to_string(),
    };
    let goal_ciphertext = state.crypto.encrypt_json("goals.current.v1", &private)?;

    let goal = sqlx::query_as::<_, EncryptedGoalRecord>(
        r#"
        INSERT INTO goals (id, user_id, goal_ciphertext)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_id) DO UPDATE SET
            goal_ciphertext = EXCLUDED.goal_ciphertext,
            updated_at = now()
        RETURNING id, goal_ciphertext, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(auth.user.id)
    .bind(goal_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(&state)?;

    Ok(Json(goal))
}

pub(crate) async fn ensure_goal(state: &AppState, user_id: Uuid) -> Result<GoalDto, AppError> {
    if let Some(goal) = sqlx::query_as::<_, EncryptedGoalRecord>(
        r#"
        SELECT id, goal_ciphertext, updated_at
        FROM goals
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    {
        return goal.decrypt(state);
    }

    let private = GoalPrivateData::default();
    let goal_ciphertext = state.crypto.encrypt_json("goals.current.v1", &private)?;

    sqlx::query_as::<_, EncryptedGoalRecord>(
        r#"
        INSERT INTO goals (id, user_id, goal_ciphertext)
        VALUES ($1, $2, $3)
        RETURNING id, goal_ciphertext, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(goal_ciphertext)
    .fetch_one(&state.pool)
    .await?
    .decrypt(state)
}

fn validate_goal(payload: &UpsertGoalRequest) -> Result<(), AppError> {
    if payload.target_calories <= 0.0 {
        return Err(AppError::bad_request("calorie target must be greater than zero"));
    }
    if payload.step_goal < 0 {
        return Err(AppError::bad_request("step goal cannot be negative"));
    }
    if payload.goal_type.trim().is_empty() {
        return Err(AppError::bad_request("goal type is required"));
    }
    Ok(())
}
