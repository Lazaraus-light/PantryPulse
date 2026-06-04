use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    api::{
        goals::{ensure_goal, GoalDto},
        meals::{daily_meals_for_user, DailyMealsResponse, MacroTotals},
        pantry::{accessible_pantry_items_for_user, expiring_pantry_items_from_items, ExpiringPantryItemDto},
        recipes::{recipe_suggestions_for_user, RecipeSuggestionDto},
    },
    auth::AuthenticatedUser,
    error::{AppError, ErrorResponse},
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/today", get(today_guidance))
}

#[derive(Clone, Debug, Deserialize, IntoParams, ToSchema)]
pub struct TodayGuidanceQuery {
    pub date: Option<NaiveDate>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GuidanceMacroBalance {
    pub consumed: f64,
    pub target: f64,
    pub remaining: f64,
    pub percent: f64,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GuidanceItemDto {
    pub title: String,
    pub detail: String,
    pub tone: String,
    pub action_label: String,
    pub action_target: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct GuidanceRecipeDto {
    pub recipe_id: Uuid,
    pub title: String,
    pub calories: f64,
    pub protein_g: f64,
    pub pantry_score: f64,
    pub goal_score: f64,
    pub total_score: f64,
    pub suggested_serving_multiplier: f64,
    pub missing_ingredient_count: usize,
    pub reason: String,
}

#[derive(Serialize, ToSchema)]
pub struct DailyGuidanceResponse {
    pub date: NaiveDate,
    pub summary: String,
    pub totals: MacroTotals,
    pub calories: GuidanceMacroBalance,
    pub protein_g: GuidanceMacroBalance,
    pub carbs_g: GuidanceMacroBalance,
    pub fat_g: GuidanceMacroBalance,
    pub fiber_g: GuidanceMacroBalance,
    pub items: Vec<GuidanceItemDto>,
    pub recipes: Vec<GuidanceRecipeDto>,
}

#[utoipa::path(
    get,
    path = "/api/guidance/today",
    tag = "guidance",
    params(TodayGuidanceQuery),
    responses((status = 200, body = DailyGuidanceResponse), (status = 401, body = ErrorResponse)),
    security(("bearer_auth" = []))
)]
pub async fn today_guidance(
    State(state): State<AppState>,
    auth: AuthenticatedUser,
    Query(query): Query<TodayGuidanceQuery>,
) -> Result<Json<DailyGuidanceResponse>, AppError> {
    let date = query.date.unwrap_or_else(|| Utc::now().date_naive());
    Ok(Json(daily_guidance_for_user(&state, auth.user.id, date).await?))
}

async fn daily_guidance_for_user(
    state: &AppState,
    user_id: Uuid,
    date: NaiveDate,
) -> Result<DailyGuidanceResponse, AppError> {
    let daily = daily_meals_for_user(state, user_id, date).await?;
    let goal = ensure_goal(state, user_id).await?;
    let pantry_items = accessible_pantry_items_for_user(state, user_id).await?;
    let expiring = expiring_pantry_items_from_items(&pantry_items, date, 7);
    let recipes = recipe_suggestions_for_user(state, user_id, 8).await?;

    Ok(build_daily_guidance_response(
        date,
        daily,
        goal,
        expiring,
        recipes,
    ))
}

fn build_daily_guidance_response(
    date: NaiveDate,
    daily: DailyMealsResponse,
    goal: GoalDto,
    expiring: Vec<ExpiringPantryItemDto>,
    recipe_suggestions: Vec<RecipeSuggestionDto>,
) -> DailyGuidanceResponse {
    let calories = macro_balance(daily.totals.calories, goal.target_calories);
    let protein_g = macro_balance(daily.totals.protein_g, goal.protein_g);
    let carbs_g = macro_balance(daily.totals.carbs_g, goal.carbs_g);
    let fat_g = macro_balance(daily.totals.fat_g, goal.fat_g);
    let fiber_g = macro_balance(daily.totals.fiber_g, goal.fiber_g);
    let recipes = guidance_recipes(recipe_suggestions, &calories, &protein_g);
    let mut items = Vec::new();

    if daily.meals.is_empty() {
        items.push(GuidanceItemDto {
            title: "Start with a meal".to_string(),
            detail: "Log something with protein so the rest of the day has a clear target.".to_string(),
            tone: "accent".to_string(),
            action_label: "Add meal".to_string(),
            action_target: "add".to_string(),
        });
    }

    if calories.remaining <= 0.0 {
        items.push(GuidanceItemDto {
            title: "Calorie target reached".to_string(),
            detail: "Keep the rest light or log only what you actually eat.".to_string(),
            tone: "warn".to_string(),
            action_label: "Review goals".to_string(),
            action_target: "goals".to_string(),
        });
    } else if protein_g.remaining >= 25.0 && calories.remaining >= 250.0 {
        items.push(GuidanceItemDto {
            title: "Protein is the main gap".to_string(),
            detail: format!(
                "{} g protein and {} kcal remain.",
                rounded(protein_g.remaining),
                rounded(calories.remaining)
            ),
            tone: "accent".to_string(),
            action_label: "Add meal".to_string(),
            action_target: "add".to_string(),
        });
    } else if calories.remaining < 250.0 {
        items.push(GuidanceItemDto {
            title: "Small finish".to_string(),
            detail: format!("About {} kcal remain for today.", rounded(calories.remaining)),
            tone: "neutral".to_string(),
            action_label: "Add snack".to_string(),
            action_target: "add".to_string(),
        });
    }

    if !expiring.is_empty() {
        let names = expiring
            .iter()
            .take(3)
            .map(|entry| entry.item.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        items.push(GuidanceItemDto {
            title: "Use what expires soon".to_string(),
            detail: format!("{names} should be used first."),
            tone: "warn".to_string(),
            action_label: "Cook from pantry".to_string(),
            action_target: "recipes".to_string(),
        });
    }

    if let Some(recipe) = recipes.first() {
        items.push(GuidanceItemDto {
            title: "Recipe fit".to_string(),
            detail: format!(
                "{} fits at {} kcal with {} missing item(s).",
                recipe.title,
                rounded(recipe.calories),
                recipe.missing_ingredient_count
            ),
            tone: if recipe.missing_ingredient_count == 0 { "good" } else { "neutral" }.to_string(),
            action_label: "View recipes".to_string(),
            action_target: "recipes".to_string(),
        });
    }

    if items.is_empty() {
        items.push(GuidanceItemDto {
            title: "Steady day".to_string(),
            detail: format!(
                "{} kcal and {} g protein remain.",
                rounded(calories.remaining),
                rounded(protein_g.remaining)
            ),
            tone: "good".to_string(),
            action_label: "Add meal".to_string(),
            action_target: "add".to_string(),
        });
    }

    let summary = guidance_summary(&daily, &calories, &protein_g, !expiring.is_empty());

    DailyGuidanceResponse {
        date,
        summary,
        totals: daily.totals,
        calories,
        protein_g,
        carbs_g,
        fat_g,
        fiber_g,
        items,
        recipes,
    }
}

fn macro_balance(consumed: f64, target: f64) -> GuidanceMacroBalance {
    let target = target.max(0.0);
    let consumed = consumed.max(0.0);
    GuidanceMacroBalance {
        consumed,
        target,
        remaining: (target - consumed).max(0.0),
        percent: if target > 0.0 {
            ((consumed / target) * 100.0).clamp(0.0, 999.0)
        } else {
            0.0
        },
    }
}

fn guidance_recipes(
    suggestions: Vec<RecipeSuggestionDto>,
    calories: &GuidanceMacroBalance,
    protein_g: &GuidanceMacroBalance,
) -> Vec<GuidanceRecipeDto> {
    let mut scored = suggestions
        .into_iter()
        .map(|suggestion| {
            let recipe = GuidanceRecipeDto {
                recipe_id: suggestion.recipe.id,
                title: suggestion.recipe.name,
                calories: suggestion.recipe.calories_per_serving * suggestion.suggested_serving_multiplier,
                protein_g: suggestion.recipe.protein_g * suggestion.suggested_serving_multiplier,
                pantry_score: suggestion.pantry_score,
                goal_score: suggestion.goal_score,
                total_score: suggestion.total_score,
                suggested_serving_multiplier: suggestion.suggested_serving_multiplier,
                missing_ingredient_count: suggestion.missing_ingredients.len(),
                reason: suggestion
                    .reasons
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "Fits current pantry and goal context.".to_string()),
            };
            let score = score_recipe_for_today(&recipe, calories, protein_g);
            (score, recipe)
        })
        .collect::<Vec<_>>();

    scored.sort_by(|left, right| right.0.partial_cmp(&left.0).unwrap_or(Ordering::Equal));
    scored.into_iter().map(|(_, recipe)| recipe).take(3).collect()
}

fn score_recipe_for_today(
    recipe: &GuidanceRecipeDto,
    calories: &GuidanceMacroBalance,
    protein_g: &GuidanceMacroBalance,
) -> f64 {
    let mut score = recipe.total_score;
    if calories.remaining > 0.0 {
        if recipe.calories <= calories.remaining * 1.1 {
            score += 15.0;
        } else {
            score -= ((recipe.calories - calories.remaining) / calories.remaining.max(1.0) * 25.0).min(30.0);
        }
    } else if recipe.calories > 250.0 {
        score -= 25.0;
    }

    if protein_g.remaining >= 25.0 && recipe.protein_g >= 20.0 {
        score += 10.0;
    }
    if recipe.missing_ingredient_count == 0 {
        score += 5.0;
    } else {
        score -= (recipe.missing_ingredient_count as f64 * 3.0).min(12.0);
    }
    score
}

fn guidance_summary(
    daily: &DailyMealsResponse,
    calories: &GuidanceMacroBalance,
    protein_g: &GuidanceMacroBalance,
    has_expiring_items: bool,
) -> String {
    if daily.meals.is_empty() {
        return "Start the day with a protein-forward meal.".to_string();
    }
    if calories.remaining <= 0.0 {
        return "Your calorie target is reached for today.".to_string();
    }
    if protein_g.remaining >= 25.0 {
        return "Choose a protein-forward meal that still fits today.".to_string();
    }
    if has_expiring_items {
        return "Use expiring pantry items before adding new groceries.".to_string();
    }
    format!(
        "{} kcal and {} g protein remain for today.",
        rounded(calories.remaining),
        rounded(protein_g.remaining)
    )
}

fn rounded(value: f64) -> i64 {
    value.round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;

    fn date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, 2).expect("valid test date")
    }

    fn goal() -> GoalDto {
        GoalDto {
            id: Uuid::new_v4(),
            target_calories: 2200.0,
            protein_g: 150.0,
            carbs_g: 220.0,
            fat_g: 70.0,
            fiber_g: 30.0,
            step_goal: 8000,
            goal_type: "maintenance".to_string(),
            activity_level: "moderate".to_string(),
            goal_pace_kg_per_week: 0.0,
            updated_at: DateTime::<Utc>::from_timestamp(1_780_000_000, 0).expect("valid time"),
        }
    }

    fn daily(consumed_calories: f64, consumed_protein: f64, meals: usize) -> DailyMealsResponse {
        DailyMealsResponse {
            date: date(),
            totals: MacroTotals {
                calories: consumed_calories,
                protein_g: consumed_protein,
                carbs_g: 0.0,
                fat_g: 0.0,
                fiber_g: 0.0,
            },
            meals: (0..meals)
                .map(|index| crate::api::meals::MealLogDto {
                    id: Uuid::new_v4(),
                    food_id: None,
                    meal_type: "lunch".to_string(),
                    logged_at: Utc::now(),
                    serving_multiplier: 1.0,
                    food_name_snapshot: format!("Meal {index}"),
                    calories: consumed_calories,
                    protein_g: consumed_protein,
                    carbs_g: 0.0,
                    fat_g: 0.0,
                    fiber_g: 0.0,
                    created_at: Utc::now(),
                })
                .collect(),
        }
    }

    #[test]
    fn guidance_starts_empty_days_with_add_action() {
        let response = build_daily_guidance_response(date(), daily(0.0, 0.0, 0), goal(), vec![], vec![]);

        assert_eq!(response.summary, "Start the day with a protein-forward meal.");
        assert_eq!(response.calories.remaining, 2200.0);
        assert_eq!(response.items[0].action_target, "add");
    }

    #[test]
    fn guidance_flags_protein_gap_when_calories_remain() {
        let response = build_daily_guidance_response(date(), daily(900.0, 60.0, 1), goal(), vec![], vec![]);

        assert!(response.summary.contains("protein-forward"));
        assert!(response
            .items
            .iter()
            .any(|item| item.title == "Protein is the main gap"));
    }
}
