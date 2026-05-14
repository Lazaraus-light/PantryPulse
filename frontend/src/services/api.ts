import type {
  AdminSettings,
  AiStatus,
  AuthResponse,
  BarcodeLookupResponse,
  ConfirmDraftResponse,
  DailyHealthResponse,
  DailyMealsResponse,
  FederationStatus,
  Food,
  FoodEntryDraft,
  Goal,
  Household,
  HouseholdAnalytics,
  HouseholdChallenge,
  HouseholdChallengeCheckin,
  HouseholdRecipe,
  HouseholdSharedMeal,
  HealthProvider,
  HealthSample,
  MealLog,
  SyncHealthResponse,
  User
} from "../types";

const API_BASE = import.meta.env.VITE_API_BASE_URL ?? "/api";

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

export const api = {
  live: () => request<{ status: string }>("/health/live"),
  federationStatus: () => request<FederationStatus>("/federation/status"),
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
  me: (token: string) => request<User>("/auth/me", {}, token),
  listFoods: (token: string, q = "") =>
    request<Food[]>(`/foods?q=${encodeURIComponent(q)}`, {}, token),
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
  dailyMeals: (token: string, date?: string) =>
    request<DailyMealsResponse>(
      `/meals/daily${date ? `?date=${encodeURIComponent(date)}` : ""}`,
      {},
      token
    ),
  deleteMeal: (token: string, mealId: string) =>
    request<void>(`/meals/${mealId}`, { method: "DELETE" }, token),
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
  createHealthSample: (token: string, payload: JsonBody) =>
    request<HealthSample>("/health/samples", {
      method: "POST",
      body: body(payload)
    }, token),
  syncHealthProvider: (token: string, providerId: string) =>
    request<SyncHealthResponse>("/health/sync", {
      method: "POST",
      body: body({ provider_id: providerId })
    }, token),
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
  adminSettings: (token: string) =>
    request<AdminSettings>("/admin/settings", {}, token)
};
