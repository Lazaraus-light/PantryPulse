pub mod admin;
pub mod ai;
pub mod auth;
pub mod federation;
pub mod foods;
pub mod goals;
pub mod health;
pub mod households;
pub mod meals;
pub mod ocr;

use axum::{routing::get, Json, Router};
use utoipa::OpenApi;

use crate::{
    auth::UserDto,
    error::ErrorResponse,
    state::AppState,
};

#[derive(OpenApi)]
#[openapi(
    paths(
        health::live,
        health::ready,
        health::list_providers,
        health::daily_summary,
        health::create_sample,
        health::sync_provider,
        ocr::list_drafts,
        ocr::create_draft,
        ocr::confirm_draft,
        ai::status,
        ai::create_food_draft,
        households::list_households,
        households::create_household,
        households::household_analytics,
        households::list_shared_meals,
        households::create_shared_meal,
        households::list_recipes,
        households::create_recipe,
        households::list_challenges,
        households::create_challenge,
        households::create_challenge_checkin,
        auth::register,
        auth::login,
        auth::me,
        foods::list_foods,
        foods::create_food,
        foods::find_by_barcode,
        foods::lookup_barcode,
        foods::set_favorite,
        foods::share_food,
        meals::list_daily_meals,
        meals::create_meal_log,
        meals::delete_meal_log,
        goals::get_current_goal,
        goals::upsert_current_goal,
        admin::get_settings,
        admin::patch_settings,
        federation::status
    ),
    components(
        schemas(
            ErrorResponse,
            UserDto,
            health::HealthResponse,
            health::ReadyResponse,
            health::HealthProviderResponse,
            health::HealthSampleDto,
            health::HealthDailyTotals,
            health::DailyHealthResponse,
            health::CreateHealthSampleRequest,
            health::SyncHealthProviderRequest,
            health::SyncHealthProviderResponse,
            ocr::FoodEntryDraftDto,
            ocr::CreateOcrDraftRequest,
            ocr::ConfirmDraftRequest,
            ocr::ConfirmDraftResponse,
            ai::AiStatusResponse,
            ai::CreateAiFoodDraftRequest,
            households::HouseholdDto,
            households::CreateHouseholdRequest,
            households::HouseholdDateQuery,
            households::HouseholdMacroTotals,
            households::HouseholdAnalyticsResponse,
            households::CreateSharedMealRequest,
            households::HouseholdSharedMealDto,
            households::CreateRecipeRequest,
            households::HouseholdRecipeDto,
            households::CreateChallengeRequest,
            households::CreateChallengeCheckinRequest,
            households::HouseholdChallengeDto,
            households::HouseholdChallengeCheckinDto,
            auth::RegisterRequest,
            auth::LoginRequest,
            auth::AuthResponse,
            foods::FoodDto,
            foods::CreateFoodRequest,
            foods::BarcodeLookupResponse,
            foods::FavoriteFoodRequest,
            foods::ShareFoodRequest,
            meals::MealLogDto,
            meals::CreateMealLogRequest,
            meals::DailyMealsResponse,
            meals::MacroTotals,
            goals::GoalDto,
            goals::UpsertGoalRequest,
            admin::AdminSettingsResponse,
            admin::PatchSettingsRequest,
            federation::FederationStatusResponse
        )
    ),
    tags(
        (name = "health", description = "Liveness and readiness"),
        (name = "ocr", description = "Nutrition label OCR review drafts"),
        (name = "ai", description = "Optional AI-assisted food entry drafts"),
        (name = "households", description = "Household membership and sharing"),
        (name = "auth", description = "Email/password authentication"),
        (name = "foods", description = "Food search and local food creation"),
        (name = "meals", description = "Food logging"),
        (name = "goals", description = "Nutrition and habit goals"),
        (name = "admin", description = "Runtime admin configuration"),
        (name = "federation", description = "Opt-in federation status")
    )
)]
struct ApiDoc;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/docs/openapi.json", get(openapi_json))
        .nest("/api/health", health::router())
        .nest("/api/ocr", ocr::router())
        .nest("/api/ai", ai::router())
        .nest("/api/households", households::router())
        .nest("/api/auth", auth::router())
        .nest("/api/foods", foods::router())
        .nest("/api/meals", meals::router())
        .nest("/api/goals", goals::router())
        .nest("/api/admin", admin::router())
        .nest("/api/federation", federation::router())
}

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}
