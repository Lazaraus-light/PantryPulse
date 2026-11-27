pub mod account;
pub mod admin;
pub mod ai;
pub mod auth;
pub mod federation;
pub mod foods;
pub mod guidance;
pub mod goals;
pub mod health;
pub mod households;
pub mod leftovers;
pub mod meal_plans;
pub mod meals;
pub mod ocr;
pub mod pantry;
pub mod recipes;
pub mod shopping_lists;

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
        health::health_trends,
        health::create_sample,
        health::list_bridge_tokens,
        health::create_bridge_token,
        health::revoke_bridge_token,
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
        account::export_account,
        account::import_account,
        account::get_health_consent,
        account::update_health_consent,
        account::delete_account,
        auth::altcha_challenge,
        auth::list_invitations,
        auth::create_invitation,
        auth::revoke_invitation,
        auth::register,
        auth::login,
        auth::logout,
        auth::change_password,
        auth::request_password_reset,
        auth::confirm_password_reset,
        auth::me,
        auth::update_profile,
        foods::list_foods,
        foods::create_food,
        foods::find_by_barcode,
        foods::lookup_barcode,
        foods::set_favorite,
        foods::share_food,
        guidance::today_guidance,
        leftovers::list_leftovers,
        leftovers::create_leftover,
        leftovers::update_leftover,
        leftovers::delete_leftover,
        leftovers::log_leftover,
        meal_plans::list_planned_meals,
        meal_plans::create_planned_meal,
        meal_plans::update_planned_meal,
        meal_plans::delete_planned_meal,
        meal_plans::log_planned_meal,
        meal_plans::create_shopping_list_from_plan,
        meals::list_daily_meals,
        meals::create_meal_log,
        meals::update_meal_log,
        meals::copy_meal_log,
        meals::delete_meal_log,
        pantry::list_pantry_items,
        pantry::pantry_score,
        pantry::expiring_soon_pantry_items,
        pantry::create_pantry_item,
        pantry::get_pantry_item,
        pantry::update_pantry_item,
        pantry::delete_pantry_item,
        recipes::list_recipes,
        recipes::suggest_recipes,
        recipes::create_recipe,
        recipes::get_recipe,
        recipes::update_recipe,
        recipes::delete_recipe,
        recipes::log_recipe_meal,
        recipes::add_missing_ingredients_to_shopping_list,
        recipes::list_external_recipe_providers,
        recipes::search_external_recipes,
        recipes::get_external_recipe,
        recipes::import_external_recipe,
        shopping_lists::list_shopping_lists,
        shopping_lists::create_shopping_list,
        shopping_lists::get_shopping_list,
        shopping_lists::update_shopping_list,
        shopping_lists::delete_shopping_list,
        shopping_lists::create_shopping_list_item,
        shopping_lists::update_shopping_list_item,
        shopping_lists::delete_shopping_list_item,
        shopping_lists::move_shopping_list_item_to_pantry,
        goals::get_current_goal,
        goals::upsert_current_goal,
        admin::get_settings,
        admin::patch_settings,
        admin::provider_status,
        admin::list_users,
        admin::generate_user_temporary_password,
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
            health::HealthTrendPoint,
            health::HealthTrendMetricSummary,
            health::HealthTrendsResponse,
            health::CreateHealthSampleRequest,
            health::SyncHealthProviderRequest,
            health::SyncHealthProviderResponse,
            health::HealthBridgeTokenDto,
            health::CreateHealthBridgeTokenRequest,
            health::CreateHealthBridgeTokenResponse,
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
            account::DeleteAccountRequest,
            crate::health_consent::HealthConsentStatus,
            crate::health_consent::UpdateHealthConsentRequest,
            account::ImportAccountRequest,
            account::ImportAccountResponse,
            auth::AltchaChallengeResponse,
            auth::CreateInvitationRequest,
            auth::CreateInvitationResponse,
            auth::InvitationDto,
            auth::RegisterRequest,
            auth::LoginRequest,
            auth::ChangePasswordRequest,
            auth::PasswordResetRequest,
            auth::PasswordResetRequestResponse,
            auth::PasswordResetConfirmRequest,
            auth::PasswordUpdateResponse,
            auth::UpdateProfileRequest,
            auth::AuthResponse,
            foods::FoodDto,
            foods::CreateFoodRequest,
            foods::BarcodeLookupResponse,
            foods::FavoriteFoodRequest,
            foods::ShareFoodRequest,
            guidance::TodayGuidanceQuery,
            guidance::GuidanceMacroBalance,
            guidance::GuidanceItemDto,
            guidance::GuidanceRecipeDto,
            guidance::DailyGuidanceResponse,
            leftovers::CreateLeftoverRequest,
            leftovers::UpdateLeftoverRequest,
            leftovers::LogLeftoverRequest,
            leftovers::RecipeLeftoverDto,
            leftovers::LeftoverLogResponse,
            meal_plans::MealPlanRangeQuery,
            meal_plans::CreatePlannedMealRequest,
            meal_plans::UpdatePlannedMealRequest,
            meal_plans::PlannedMealsShoppingListRequest,
            meal_plans::PlannedMealDto,
            meal_plans::PlannedMealLogResponse,
            meal_plans::PlannedMealsShoppingListResponse,
            meals::MealLogDto,
            meals::CreateMealLogRequest,
            meals::UpdateMealLogRequest,
            meals::CopyMealLogRequest,
            meals::DailyMealsResponse,
            meals::MacroTotals,
            pantry::PantryItemDto,
            pantry::PantryScoreReasonDto,
            pantry::PantryScoreResponse,
            pantry::ExpiringPantryItemDto,
            pantry::ExpiringSoonQuery,
            pantry::CreatePantryItemRequest,
            pantry::UpdatePantryItemRequest,
            pantry::PantryIngredientAvailability,
            pantry::PantryConsumptionDto,
            recipes::RecipeIngredientInput,
            recipes::CreateUserRecipeRequest,
            recipes::UpdateUserRecipeRequest,
            recipes::LogRecipeMealRequest,
            recipes::AddMissingIngredientsRequest,
            recipes::ExternalRecipeSearchQuery,
            recipes::ImportExternalRecipeRequest,
            recipes::ExternalRecipeProviderDto,
            recipes::ExternalRecipeSummaryDto,
            recipes::ExternalRecipeIngredientDto,
            recipes::ExternalRecipeDetailDto,
            recipes::ImportExternalRecipeResponse,
            recipes::RecipeIngredientDto,
            recipes::RecipePantryMatchDto,
            recipes::RecipeDto,
            recipes::RecipeLogResponse,
            recipes::MissingIngredientDto,
            recipes::RecipeShoppingListResponse,
            recipes::RecipeSuggestionDto,
            shopping_lists::ShoppingListDto,
            shopping_lists::ShoppingListItemDto,
            shopping_lists::CreateShoppingListRequest,
            shopping_lists::UpdateShoppingListRequest,
            shopping_lists::CreateShoppingListItemRequest,
            shopping_lists::UpdateShoppingListItemRequest,
            shopping_lists::MoveShoppingListItemToPantryRequest,
            goals::GoalDto,
            goals::UpsertGoalRequest,
            admin::AdminSettingsResponse,
            admin::AdminProviderStatusResponse,
            admin::AdminProviderStatusDto,
            admin::AdminUsersQuery,
            admin::AdminUserDto,
            admin::AdminUsersResponse,
            admin::AdminTemporaryPasswordResponse,
            admin::PatchSettingsRequest,
            federation::FederationStatusResponse
        )
    ),
    tags(
        (name = "health", description = "Liveness and readiness"),
        (name = "account", description = "User account export and deletion"),
        (name = "ocr", description = "Nutrition label OCR review drafts"),
        (name = "ai", description = "Optional AI-assisted food entry drafts"),
        (name = "households", description = "Household membership and sharing"),
        (name = "auth", description = "Email/password authentication"),
        (name = "foods", description = "Food search and local food creation"),
        (name = "guidance", description = "Goal-aware daily guidance"),
        (name = "leftovers", description = "Recipe leftover tracking and leftover meal logging"),
        (name = "meal-plans", description = "Weekly meal planning and planned-meal shopping list generation"),
        (name = "meals", description = "Food logging"),
        (name = "pantry", description = "Private and household pantry inventory"),
        (name = "recipes", description = "Private and household recipes with pantry matching"),
        (name = "shopping-lists", description = "Private and household shopping lists"),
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
        .nest("/api/account", account::router())
        .nest("/api/ocr", ocr::router())
        .nest("/api/ai", ai::router())
        .nest("/api/households", households::router())
        .nest("/api/auth", auth::router())
        .nest("/api/foods", foods::router())
        .nest("/api/guidance", guidance::router())
        .nest("/api/leftovers", leftovers::router())
        .nest("/api/meal-plans", meal_plans::router())
        .nest("/api/meals", meals::router())
        .nest("/api/pantry", pantry::router())
        .nest("/api/recipes", recipes::router())
        .nest("/api/shopping-lists", shopping_lists::router())
        .nest("/api/goals", goals::router())
        .nest("/api/admin", admin::router())
        .nest("/api/federation", federation::router())
}

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[cfg(test)]
mod tests {
    #[test]
    fn router_builds_without_invalid_route_syntax() {
        // axum panics while building the router on invalid paths (for example
        // the pre-0.8 `/:id` parameter syntax), so constructing it is the test.
        let _router = super::router();
    }
}
