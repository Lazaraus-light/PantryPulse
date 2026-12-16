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
    crypto::KeyScope,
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
    pub activity_level: String,
    pub goal_pace_kg_per_week: f64,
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
    #[serde(default = "default_activity_level")]
    activity_level: String,
    #[serde(default)]
    goal_pace_kg_per_week: f64,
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
            activity_level: default_activity_level(),
            goal_pace_kg_per_week: 0.0,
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
            activity_level: normalize_activity_level(&private.activity_level),
            goal_pace_kg_per_week: private.goal_pace_kg_per_week,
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
    pub activity_level: Option<String>,
    pub goal_pace_kg_per_week: Option<f64>,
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
    let activity_level = payload
        .activity_level
        .as_deref()
        .map(normalize_activity_level)
        .unwrap_or_else(default_activity_level);
    let private = GoalPrivateData {
        target_calories: payload.target_calories,
        protein_g: payload.protein_g,
        carbs_g: payload.carbs_g,
        fat_g: payload.fat_g,
        fiber_g: payload.fiber_g,
        step_goal: payload.step_goal,
        goal_type: payload.goal_type.trim().to_string(),
        activity_level,
        goal_pace_kg_per_week: payload.goal_pace_kg_per_week.unwrap_or(0.0),
    };
    let goal_ciphertext = state.crypto.encrypt_json(KeyScope::User(auth.user.id), "goals.current.v1", &private)?;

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

/// The user's goal. A new user gets the default one.
pub(crate) async fn ensure_goal(state: &AppState, user_id: Uuid) -> Result<GoalDto, AppError> {
    if let Some(goal) = find_goal(state, user_id).await? {
        return goal.decrypt(state);
    }

    // The app sends several requests at once after the first sign-in, so another
    // one may have stored a goal since the check above. Keep that goal.
    let private = GoalPrivateData::default();
    let goal_ciphertext = state.crypto.encrypt_json(KeyScope::User(user_id), "goals.current.v1", &private)?;
    sqlx::query(
        r#"
        INSERT INTO goals (id, user_id, goal_ciphertext)
        VALUES ($1, $2, $3)
        ON CONFLICT (user_id) DO NOTHING
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .bind(goal_ciphertext)
    .execute(&state.pool)
    .await?;

    find_goal(state, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("goal was not found"))?
        .decrypt(state)
}

async fn find_goal(state: &AppState, user_id: Uuid) -> Result<Option<EncryptedGoalRecord>, AppError> {
    let goal = sqlx::query_as::<_, EncryptedGoalRecord>(
        r#"
        SELECT id, goal_ciphertext, updated_at
        FROM goals
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?;
    Ok(goal)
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
    if let Some(activity_level) = payload.activity_level.as_deref() {
        if !is_supported_activity_level(activity_level) {
            return Err(AppError::bad_request("activity level is not supported"));
        }
    }
    if let Some(goal_pace) = payload.goal_pace_kg_per_week {
        if !goal_pace.is_finite() || !(-1.0..=1.0).contains(&goal_pace) {
            return Err(AppError::bad_request(
                "goal pace must be between -1 and 1 kg per week",
            ));
        }
    }
    Ok(())
}

fn default_activity_level() -> String {
    "moderate".to_string()
}

fn normalize_activity_level(value: &str) -> String {
    let normalized = value.trim().to_lowercase();
    if is_supported_activity_level(&normalized) {
        normalized
    } else {
        default_activity_level()
    }
}

fn is_supported_activity_level(value: &str) -> bool {
    matches!(
        value.trim().to_lowercase().as_str(),
        "sedentary" | "light" | "moderate" | "active" | "very_active"
    )
}

#[cfg(test)]
mod tests {
    use tokio::task::JoinSet;

    use super::*;
    use crate::test_support::{delete_test_user, insert_test_user, integration_state};

    #[tokio::test(flavor = "multi_thread")]
    async fn simultaneous_first_requests_share_one_default_goal() {
        let Some(state) = integration_state().await else {
            return;
        };

        // Several rounds, because a single one can miss the race.
        for _ in 0..10 {
            let user = insert_test_user(&state, "first-goal").await;
            let mut requests = JoinSet::new();
            for _ in 0..5 {
                let state = state.clone();
                requests.spawn(async move { ensure_goal(&state, user.id).await });
            }

            let goals = requests.join_all().await;
            let ids: Vec<Uuid> =
                goals.into_iter().map(|goal| goal.expect("every request should get the goal").id).collect();
            assert!(ids.iter().all(|id| *id == ids[0]), "all requests should get the same goal");

            delete_test_user(&state, user.id).await;
        }
    }
}
