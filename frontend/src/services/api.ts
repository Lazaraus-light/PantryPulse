import type {
  AccountImportResponse,
  AdminProviderStatusResponse,
  AdminSettings,
  AdminTemporaryPasswordResponse,
  AdminUsersResponse,
  AiStatus,
  AuthResponse,
  BarcodeLookupResponse,
  ConfirmDraftResponse,
  CreateInvitationResponse,
  CreateHealthBridgeTokenResponse,
  DailyGuidanceResponse,
  DailyHealthResponse,
  DailyMealsResponse,
  FederationStatus,
  ExpiringPantryItem,
  ExternalRecipeDetail,
  ExternalRecipeProvider,
  ExternalRecipeSummary,
  Food,
  FoodEntryDraft,
  Goal,
  Household,
  HouseholdAnalytics,
  HouseholdChallenge,
  HouseholdChallengeCheckin,
  HouseholdRecipe,
  HouseholdSharedMeal,
  HealthBridgeToken,
  HealthConsentStatus,
  HealthTrendsResponse,
  HealthProvider,
  HealthSample,
  Invitation,
  LeftoverLogResponse,
  MealLog,
  PlannedMeal,
  PlannedMealLogResponse,
  PlannedMealsShoppingListResponse,
  PantryItem,
  PantryScoreResponse,
  PasswordResetRequestResponse,
  PasswordUpdateResponse,
  RecipeLeftover,
  Recipe,
  ImportExternalRecipeResponse,
  RecipeLogResponse,
  RecipeSuggestion,
  RecipeShoppingListResponse,
  ShoppingList,
  SyncHealthResponse,
  User
} from "../types";

const API_BASE = import.meta.env.VITE_API_BASE_URL ?? "/api";
export const API_BASE_URL = API_BASE;

type JsonBody = Record<string, unknown>;

export class ApiError extends Error {
  status: number;

  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function request<T>(
  path: string,
  options: RequestInit = {},
  token?: string
): Promise<T> {
  const headers = new Headers(options.headers);
  headers.set("Accept", "application/json");

  if (options.body && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }

  const response = await fetch(`${API_BASE}${path}`, {
    ...options,
    headers
  });

  if (!response.ok) {
    const body = await response.json().catch(() => ({ error: response.statusText }));
    throw new ApiError(response.status, body.error ?? "Request failed");
  }

  if (response.status === 204) {
    return undefined as T;
  }

  return response.json() as Promise<T>;
}

function body(payload: JsonBody): string {
  return JSON.stringify(payload);
}

/** Health data is only sent over HTTPS, or to a server on this computer. */
function requireSecureConnection() {
  if (window.isSecureContext === false) {
    throw new Error(
      "Health data can only be sent over a secure connection. Open PantryPulse with https:// and try again."
    );
  }
}

/** SHA-256 for the Content-Digest header (RFC 9530), so the server can detect a damaged upload. */
async function contentDigest(content: string): Promise<string> {
  const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(content));
  return `sha-256=:${btoa(String.fromCharCode(...new Uint8Array(hash)))}:`;
}

export const api = {
  live: () => request<{ status: string }>("/health/live"),
  federationStatus: () => request<FederationStatus>("/federation/status"),
  invitations: (token: string) => request<Invitation[]>("/auth/invitations", {}, token),
  createInvitation: (token: string, payload: JsonBody) =>
    request<CreateInvitationResponse>("/auth/invitations", {
      method: "POST",
      body: body(payload)
    }, token),
  revokeInvitation: (token: string, invitationId: string) =>
    request<void>(`/auth/invitations/${invitationId}`, { method: "DELETE" }, token),
  register: (payload: JsonBody) =>
    request<AuthResponse>("/auth/register", {
      method: "POST",
      body: body(payload)
    }),
  login: (payload: JsonBody) =>
    request<AuthResponse>("/auth/login", {
      method: "POST",
      body: body(payload)
    }),
  logout: (token: string) =>
    request<void>("/auth/logout", {
      method: "POST"
    }, token),
  changePassword: (token: string, payload: JsonBody) =>
    request<PasswordUpdateResponse>("/auth/password/change", {
      method: "POST",
      body: body(payload)
    }, token),
  requestPasswordReset: (payload: JsonBody) =>
    request<PasswordResetRequestResponse>("/auth/password/reset/request", {
      method: "POST",
      body: body(payload)
    }),
  confirmPasswordReset: (payload: JsonBody) =>
    request<PasswordUpdateResponse>("/auth/password/reset/confirm", {
      method: "POST",
      body: body(payload)
    }),
  me: (token: string) => request<User>("/auth/me", {}, token),
  updateProfile: async (token: string, payload: JsonBody) => {
    requireSecureConnection();
    return request<User>("/auth/me", {
      method: "PATCH",
      body: body(payload)
    }, token);
  },
  exportAccount: (token: string) => request<unknown>("/account/export", {}, token),
  healthConsent: (token: string) => request<HealthConsentStatus>("/account/health-consent", {}, token),
  setHealthConsent: (token: string, consent: boolean) =>
    request<HealthConsentStatus>("/account/health-consent", {
      method: "PUT",
      body: body({ consent })
    }, token),
  importAccount: async (token: string, payload: JsonBody) => {
    requireSecureConnection();
    return request<AccountImportResponse>("/account/import", {
      method: "POST",
      body: body(payload)
    }, token);
  },
  deleteAccount: (token: string, payload: JsonBody) =>
    request<void>("/account", {
      method: "DELETE",
      body: body(payload)
    }, token),
  listFoods: (token: string, q = "", limit?: number) => {
    const params = new URLSearchParams();
    if (q) {
      params.set("q", q);
    }
    if (limit) {
      params.set("limit", String(limit));
    }
    const suffix = params.toString();
    return request<Food[]>(`/foods${suffix ? `?${suffix}` : ""}`, {}, token);
  },
  findFoodByBarcode: (token: string, barcode: string) =>
    request<Food>(`/foods/barcode/${encodeURIComponent(barcode)}`, {}, token),
  lookupBarcode: (token: string, barcode: string) =>
    request<BarcodeLookupResponse>(
      `/foods/barcode/${encodeURIComponent(barcode)}/lookup`,
      {},
      token
    ),
  createFood: (token: string, payload: JsonBody) =>
    request<Food>("/foods", {
      method: "POST",
      body: body(payload)
    }, token),
  shareFood: (token: string, foodId: string, payload: JsonBody) =>
    request<Food>(`/foods/${foodId}/share`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  setFoodFavorite: (token: string, foodId: string, favorite: boolean) =>
    request<Food>(`/foods/${foodId}/favorite`, {
      method: "PATCH",
      body: body({ favorite })
    }, token),
  createMealLog: (token: string, payload: JsonBody) =>
    request<MealLog>("/meals", {
      method: "POST",
      body: body(payload)
    }, token),
  updateMealLog: (token: string, mealId: string, payload: JsonBody) =>
    request<MealLog>(`/meals/${mealId}`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  copyMealLog: (token: string, mealId: string, payload: JsonBody) =>
    request<MealLog>(`/meals/${mealId}/copy`, {
      method: "POST",
      body: body(payload)
    }, token),
  dailyMeals: (token: string, date?: string) =>
    request<DailyMealsResponse>(
      `/meals/daily${date ? `?date=${encodeURIComponent(date)}` : ""}`,
      {},
      token
    ),
  todayGuidance: (token: string, date?: string) =>
    request<DailyGuidanceResponse>(
      `/guidance/today${date ? `?date=${encodeURIComponent(date)}` : ""}`,
      {},
      token
    ),
  deleteMeal: (token: string, mealId: string) =>
    request<void>(`/meals/${mealId}`, { method: "DELETE" }, token),
  leftovers: (token: string) => request<RecipeLeftover[]>("/leftovers", {}, token),
  createLeftover: (token: string, payload: JsonBody) =>
    request<RecipeLeftover>("/leftovers", {
      method: "POST",
      body: body(payload)
    }, token),
  updateLeftover: (token: string, leftoverId: string, payload: JsonBody) =>
    request<RecipeLeftover>(`/leftovers/${leftoverId}`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  deleteLeftover: (token: string, leftoverId: string) =>
    request<void>(`/leftovers/${leftoverId}`, { method: "DELETE" }, token),
  logLeftover: (token: string, leftoverId: string, payload: JsonBody) =>
    request<LeftoverLogResponse>(`/leftovers/${leftoverId}/log`, {
      method: "POST",
      body: body(payload)
    }, token),
  mealPlans: (token: string, startDate: string, endDate: string) =>
    request<PlannedMeal[]>(
      `/meal-plans?start_date=${encodeURIComponent(startDate)}&end_date=${encodeURIComponent(endDate)}`,
      {},
      token
    ),
  createPlannedMeal: (token: string, payload: JsonBody) =>
    request<PlannedMeal>("/meal-plans", {
      method: "POST",
      body: body(payload)
    }, token),
  updatePlannedMeal: (token: string, plannedMealId: string, payload: JsonBody) =>
    request<PlannedMeal>(`/meal-plans/${plannedMealId}`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  deletePlannedMeal: (token: string, plannedMealId: string) =>
    request<void>(`/meal-plans/${plannedMealId}`, { method: "DELETE" }, token),
  logPlannedMeal: (token: string, plannedMealId: string) =>
    request<PlannedMealLogResponse>(`/meal-plans/${plannedMealId}/log`, {
      method: "POST"
    }, token),
  createMealPlanShoppingList: (token: string, payload: JsonBody) =>
    request<PlannedMealsShoppingListResponse>("/meal-plans/shopping-list", {
      method: "POST",
      body: body(payload)
    }, token),
  getGoal: (token: string) => request<Goal>("/goals/current", {}, token),
  updateGoal: (token: string, payload: JsonBody) =>
    request<Goal>("/goals/current", {
      method: "PUT",
      body: body(payload)
    }, token),
  healthProviders: (token: string) =>
    request<HealthProvider[]>("/health/providers", {}, token),
  dailyHealth: (token: string, date?: string) =>
    request<DailyHealthResponse>(
      `/health/daily${date ? `?date=${encodeURIComponent(date)}` : ""}`,
      {},
      token
    ),
  healthTrends: (token: string, days = 30) =>
    request<HealthTrendsResponse>(
      `/health/trends?days=${encodeURIComponent(String(days))}`,
      {},
      token
    ),
  createHealthSample: async (token: string, payload: JsonBody) => {
    requireSecureConnection();
    const content = body(payload);
    return request<HealthSample>("/health/samples", {
      method: "POST",
      headers: { "Content-Digest": await contentDigest(content) },
      body: content
    }, token);
  },
  syncHealthProvider: (token: string, providerId: string) =>
    request<SyncHealthResponse>("/health/sync", {
      method: "POST",
      body: body({ provider_id: providerId })
    }, token),
  healthBridgeTokens: (token: string) =>
    request<HealthBridgeToken[]>("/health/bridge-tokens", {}, token),
  createHealthBridgeToken: (token: string, payload: JsonBody) =>
    request<CreateHealthBridgeTokenResponse>("/health/bridge-tokens", {
      method: "POST",
      body: body(payload)
    }, token),
  revokeHealthBridgeToken: (token: string, tokenId: string) =>
    request<void>(`/health/bridge-tokens/${tokenId}`, { method: "DELETE" }, token),
  ocrDrafts: (token: string) =>
    request<FoodEntryDraft[]>("/ocr/drafts", {}, token),
  createOcrDraft: (token: string, payload: JsonBody) =>
    request<FoodEntryDraft>("/ocr/drafts", {
      method: "POST",
      body: body(payload)
    }, token),
  confirmDraft: (token: string, draftId: string, payload: JsonBody) =>
    request<ConfirmDraftResponse>(`/ocr/drafts/${draftId}/confirm`, {
      method: "POST",
      body: body(payload)
    }, token),
  aiStatus: (token: string) => request<AiStatus>("/ai/status", {}, token),
  createAiDraft: (token: string, payload: JsonBody) =>
    request<FoodEntryDraft>("/ai/food-drafts", {
      method: "POST",
      body: body(payload)
    }, token),
  households: (token: string) => request<Household[]>("/households", {}, token),
  createHousehold: (token: string, payload: JsonBody) =>
    request<Household>("/households", {
      method: "POST",
      body: body(payload)
    }, token),
  householdAnalytics: (token: string, householdId: string, date?: string) =>
    request<HouseholdAnalytics>(
      `/households/${householdId}/analytics${date ? `?date=${encodeURIComponent(date)}` : ""}`,
      {},
      token
    ),
  householdSharedMeals: (token: string, householdId: string, date?: string) =>
    request<HouseholdSharedMeal[]>(
      `/households/${householdId}/shared-meals${date ? `?date=${encodeURIComponent(date)}` : ""}`,
      {},
      token
    ),
  createHouseholdSharedMeal: (token: string, householdId: string, payload: JsonBody) =>
    request<HouseholdSharedMeal>(`/households/${householdId}/shared-meals`, {
      method: "POST",
      body: body(payload)
    }, token),
  householdRecipes: (token: string, householdId: string) =>
    request<HouseholdRecipe[]>(`/households/${householdId}/recipes`, {}, token),
  createHouseholdRecipe: (token: string, householdId: string, payload: JsonBody) =>
    request<HouseholdRecipe>(`/households/${householdId}/recipes`, {
      method: "POST",
      body: body(payload)
    }, token),
  householdChallenges: (token: string, householdId: string) =>
    request<HouseholdChallenge[]>(`/households/${householdId}/challenges`, {}, token),
  createHouseholdChallenge: (token: string, householdId: string, payload: JsonBody) =>
    request<HouseholdChallenge>(`/households/${householdId}/challenges`, {
      method: "POST",
      body: body(payload)
    }, token),
  createHouseholdChallengeCheckin: (
    token: string,
    householdId: string,
    challengeId: string,
    payload: JsonBody
  ) =>
    request<HouseholdChallengeCheckin>(
      `/households/${householdId}/challenges/${challengeId}/checkins`,
      {
        method: "POST",
        body: body(payload)
      },
      token
    ),
  shoppingLists: (token: string) =>
    request<ShoppingList[]>("/shopping-lists", {}, token),
  createShoppingList: (token: string, payload: JsonBody) =>
    request<ShoppingList>("/shopping-lists", {
      method: "POST",
      body: body(payload)
    }, token),
  getShoppingList: (token: string, listId: string) =>
    request<ShoppingList>(`/shopping-lists/${listId}`, {}, token),
  updateShoppingList: (token: string, listId: string, payload: JsonBody) =>
    request<ShoppingList>(`/shopping-lists/${listId}`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  deleteShoppingList: (token: string, listId: string) =>
    request<void>(`/shopping-lists/${listId}`, { method: "DELETE" }, token),
  createShoppingListItem: (token: string, listId: string, payload: JsonBody) =>
    request<ShoppingList>(`/shopping-lists/${listId}/items`, {
      method: "POST",
      body: body(payload)
    }, token),
  updateShoppingListItem: (token: string, listId: string, itemId: string, payload: JsonBody) =>
    request<ShoppingList>(`/shopping-lists/${listId}/items/${itemId}`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  deleteShoppingListItem: (token: string, listId: string, itemId: string) =>
    request<ShoppingList>(`/shopping-lists/${listId}/items/${itemId}`, {
      method: "DELETE"
    }, token),
  moveShoppingListItemToPantry: (token: string, listId: string, itemId: string, payload: JsonBody) =>
    request<ShoppingList>(`/shopping-lists/${listId}/items/${itemId}/move-to-pantry`, {
      method: "POST",
      body: body(payload)
    }, token),
  pantryItems: (token: string) =>
    request<PantryItem[]>("/pantry", {}, token),
  pantryScore: (token: string) =>
    request<PantryScoreResponse>("/pantry/score", {}, token),
  expiringPantryItems: (token: string, days = 7) =>
    request<ExpiringPantryItem[]>(
      `/pantry/expiring-soon?days=${encodeURIComponent(String(days))}`,
      {},
      token
    ),
  createPantryItem: (token: string, payload: JsonBody) =>
    request<PantryItem>("/pantry", {
      method: "POST",
      body: body(payload)
    }, token),
  updatePantryItem: (token: string, itemId: string, payload: JsonBody) =>
    request<PantryItem>(`/pantry/${itemId}`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  deletePantryItem: (token: string, itemId: string) =>
    request<void>(`/pantry/${itemId}`, { method: "DELETE" }, token),
  recipes: (token: string) =>
    request<Recipe[]>("/recipes", {}, token),
  recipeSuggestions: (token: string) =>
    request<RecipeSuggestion[]>("/recipes/suggestions", {}, token),
  createRecipe: (token: string, payload: JsonBody) =>
    request<Recipe>("/recipes", {
      method: "POST",
      body: body(payload)
    }, token),
  updateRecipe: (token: string, recipeId: string, payload: JsonBody) =>
    request<Recipe>(`/recipes/${recipeId}`, {
      method: "PATCH",
      body: body(payload)
    }, token),
  deleteRecipe: (token: string, recipeId: string) =>
    request<void>(`/recipes/${recipeId}`, { method: "DELETE" }, token),
  logRecipeMeal: (token: string, recipeId: string, payload: JsonBody) =>
    request<RecipeLogResponse>(`/recipes/${recipeId}/log`, {
      method: "POST",
      body: body(payload)
    }, token),
  addMissingRecipeIngredientsToShoppingList: (token: string, recipeId: string, payload: JsonBody) =>
    request<RecipeShoppingListResponse>(`/recipes/${recipeId}/add-missing-to-shopping-list`, {
      method: "POST",
      body: body(payload)
    }, token),
  externalRecipeProviders: (token: string) =>
    request<ExternalRecipeProvider[]>("/recipes/external/providers", {}, token),
  searchExternalRecipes: (token: string, provider: string, q: string) =>
    request<ExternalRecipeSummary[]>(
      `/recipes/external/search?provider=${encodeURIComponent(provider)}&q=${encodeURIComponent(q)}`,
      {},
      token
    ),
  externalRecipe: (token: string, provider: string, externalId: string) =>
    request<ExternalRecipeDetail>(
      `/recipes/external/${encodeURIComponent(provider)}/${encodeURIComponent(externalId)}`,
      {},
      token
    ),
  importExternalRecipe: (token: string, provider: string, externalId: string, payload: JsonBody) =>
    request<ImportExternalRecipeResponse>(
      `/recipes/external/${encodeURIComponent(provider)}/${encodeURIComponent(externalId)}/import`,
      {
        method: "POST",
        body: body(payload)
      },
      token
    ),
  adminSettings: (token: string) =>
    request<AdminSettings>("/admin/settings", {}, token),
  adminProviderStatus: (token: string) =>
    request<AdminProviderStatusResponse>("/admin/provider-status", {}, token),
  adminUsers: (token: string, q = "", limit = 50) => {
    const params = new URLSearchParams();
    if (q.trim()) {
      params.set("q", q.trim());
    }
    params.set("limit", String(limit));
    return request<AdminUsersResponse>(`/admin/users?${params.toString()}`, {}, token);
  },
  generateAdminTemporaryPassword: (token: string, userId: string) =>
    request<AdminTemporaryPasswordResponse>(
      `/admin/users/${encodeURIComponent(userId)}/temporary-password`,
      { method: "POST" },
      token
    )
};
