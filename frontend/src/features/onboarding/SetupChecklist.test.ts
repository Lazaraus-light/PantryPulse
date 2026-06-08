import { describe, expect, it } from "vitest";
import type { DailyHealthResponse, DailyMealsResponse, Food, Goal, HealthProvider, Household, User } from "../../types";
import { buildSetupChecklistItems } from "./SetupChecklist";

describe("buildSetupChecklistItems", () => {
  it("keeps essential setup incomplete for a new user", () => {
    const items = buildSetupChecklistItems({
      daily: daily(),
      foods: [],
      goal: goal({ id: "", target_calories: 0 }),
      healthDaily: healthDaily(),
      healthProviders: [],
      households: [],
      user: user()
    });

    expect(items.filter((item) => !item.optional && item.completed)).toHaveLength(0);
    expect(items.find((item) => item.id === "profile")?.target).toEqual({ screen: "settings", tab: "profile" });
    expect(items.find((item) => item.id === "first-food")?.target).toEqual({ screen: "add" });
  });

  it("marks setup progress from existing profile, goals, foods, health, and household state", () => {
    const items = buildSetupChecklistItems({
      daily: daily(),
      foods: [food()],
      goal: goal(),
      healthDaily: healthDaily(),
      healthProviders: [healthProvider({ status: "connected" })],
      households: [household()],
      user: user({
        weight_kg: 82,
        height_cm: 181,
        birth_year: 1990,
        sex_for_bmr: "male"
      })
    });

    expect(items.find((item) => item.id === "profile")?.completed).toBe(true);
    expect(items.find((item) => item.id === "goals")?.completed).toBe(true);
    expect(items.find((item) => item.id === "first-food")?.completed).toBe(true);
    expect(items.find((item) => item.id === "health")?.completed).toBe(true);
    expect(items.find((item) => item.id === "household")?.completed).toBe(true);
  });

  it("keeps goals incomplete while they still match the generated defaults", () => {
    const items = buildSetupChecklistItems({
      daily: daily(),
      foods: [food()],
      goal: goal({
        target_calories: 2200,
        protein_g: 150,
        carbs_g: 220,
        fat_g: 70,
        fiber_g: 30,
        step_goal: 8000,
        goal_type: "maintenance",
        activity_level: "moderate",
        goal_pace_kg_per_week: 0
      }),
      healthDaily: healthDaily(),
      healthProviders: [],
      households: [],
      user: user({
        weight_kg: 82,
        height_cm: 181,
        birth_year: 1990,
        sex_for_bmr: "male"
      })
    });

    expect(items.find((item) => item.id === "goals")?.completed).toBe(false);
  });
});

function user(overrides: Partial<User> = {}): User {
  return {
    id: "user-1",
    email: "member@example.com",
    display_name: "Member",
    is_admin: false,
    must_change_password: false,
    ...overrides
  };
}

function goal(overrides: Partial<Goal> = {}): Goal {
  return {
    id: "goal-1",
    target_calories: 2200,
    protein_g: 140,
    carbs_g: 248,
    fat_g: 73,
    fiber_g: 30,
    step_goal: 8000,
    goal_type: "maintenance",
    activity_level: "moderate",
    goal_pace_kg_per_week: 0,
    updated_at: "2026-05-21T00:00:00Z",
    ...overrides
  };
}

function daily(): DailyMealsResponse {
  return {
    date: "2026-05-21",
    totals: { calories: 0, protein_g: 0, carbs_g: 0, fat_g: 0, fiber_g: 0 },
    meals: []
  };
}

function healthDaily(): DailyHealthResponse {
  return {
    date: "2026-05-21",
    totals: {
      steps: 0,
      calories_burned: 0,
      workout_minutes: 0,
      sleep_minutes: 0,
      latest_weight_kg: null,
      latest_body_fat_percent: null
    },
    samples: []
  };
}

function food(overrides: Partial<Food> = {}): Food {
  return {
    id: "food-1",
    name: "Oats",
    brand: null,
    barcode: null,
    serving_size_amount: 100,
    serving_size_unit: "g",
    calories_per_serving: 389,
    protein_g: 17,
    carbs_g: 66,
    fat_g: 7,
    fiber_g: 10,
    sugar_g: 1,
    sodium_mg: 2,
    source: "local",
    visibility: "private",
    is_favorite: false,
    ...overrides
  };
}

function healthProvider(overrides: Partial<HealthProvider> = {}): HealthProvider {
  return {
    id: "samsung_health",
    display_name: "Samsung Health",
    enabled: true,
    configured: true,
    status: "not connected",
    connection_mode: "bridge",
    supports_sync: false,
    capabilities: [],
    privacy_note: "Bridge provider",
    last_synced_at: null,
    ...overrides
  };
}

function household(overrides: Partial<Household> = {}): Household {
  return {
    id: "household-1",
    name: "Home",
    role: "owner",
    created_at: "2026-05-21T00:00:00Z",
    ...overrides
  };
}
