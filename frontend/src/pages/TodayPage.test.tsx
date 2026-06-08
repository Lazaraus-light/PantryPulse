import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { SetupTarget } from "../features/onboarding/SetupChecklist";
import type { DailyGuidanceResponse, DailyHealthResponse, DailyMealsResponse, Food, Goal, PlannedMeal, RecipeLeftover, User } from "../types";
import { TodayView } from "./TodayPage";

describe("TodayView quick actions", () => {
  it("routes empty-day users into the add flow", async () => {
    const actor = userEvent.setup();
    const onSetupNavigate = vi.fn();

    renderToday({ onSetupNavigate });

    await actor.click(screen.getByRole("button", { name: /add first meal/i }));

    expect(onSetupNavigate).toHaveBeenCalledWith({ screen: "add" });
  });

  it("logs favorite or recent foods again from Today", async () => {
    const actor = userEvent.setup();
    const onLogFood = vi.fn();
    const oats = food({ id: "food-1", name: "Oats", is_favorite: true });

    renderToday({ foods: [oats], onLogFood });

    const row = screen.getByText("Oats").closest("article");
    expect(row).not.toBeNull();
    await actor.click(within(row as HTMLElement).getByRole("button", { name: "Log" }));

    expect(onLogFood).toHaveBeenCalledWith(oats, expect.any(String));
  });

  it("routes goal-aware guidance actions into the matching workflow", async () => {
    const actor = userEvent.setup();
    const onSetupNavigate = vi.fn();

    renderToday({ onSetupNavigate });

    await actor.click(screen.getByRole("button", { name: /add meal/i }));

    expect(onSetupNavigate).toHaveBeenCalledWith({ screen: "add" });
  });

  it("logs a planned meal directly from Today", async () => {
    const actor = userEvent.setup();
    const onLogPlannedMeal = vi.fn();
    const plannedMeal = plannedMealFixture();

    renderToday({ plannedMeals: [plannedMeal], onLogPlannedMeal });

    const row = screen.getByText("Planned dinner").closest("article");
    expect(row).not.toBeNull();
    await actor.click(within(row as HTMLElement).getByRole("button", { name: "Log" }));

    expect(onLogPlannedMeal).toHaveBeenCalledWith(plannedMeal);
  });

  it("surfaces leftovers with a one-serving log action", async () => {
    const actor = userEvent.setup();
    const onLogLeftover = vi.fn();
    const leftover = leftoverFixture();

    renderToday({ leftovers: [leftover], onLogLeftover });

    const row = screen.getByText("Leftover soup").closest("article");
    expect(row).not.toBeNull();
    expect(within(row as HTMLElement).getByText(/1d left/i)).toBeInTheDocument();
    await actor.click(within(row as HTMLElement).getByRole("button", { name: /log 1/i }));

    expect(onLogLeftover).toHaveBeenCalledWith(leftover, expect.any(String), 1);
  });
});

function renderToday({
  foods = [],
  plannedMeals = [],
  leftovers = [],
  onLogFood = vi.fn(),
  onLogLeftover = vi.fn(),
  onLogPlannedMeal = vi.fn(),
  onSetupNavigate = vi.fn()
}: {
  foods?: Food[];
  plannedMeals?: PlannedMeal[];
  leftovers?: RecipeLeftover[];
  onLogFood?: (food: Food, mealType: string) => Promise<void>;
  onLogLeftover?: (leftover: RecipeLeftover, mealType: string, servings: number) => Promise<void>;
  onLogPlannedMeal?: (plannedMeal: PlannedMeal) => Promise<void>;
  onSetupNavigate?: (target: SetupTarget) => void;
} = {}) {
  render(
    <TodayView
      daily={daily()}
      foods={foods}
      guidance={guidance()}
      goal={goal()}
      healthDaily={healthDaily()}
      healthProviders={[]}
      households={[]}
      macroPercents={{ calories: 0, protein: 0, carbs: 0, fat: 0 }}
      plannedMeals={plannedMeals}
      leftovers={leftovers}
      user={user()}
      onCopyMeal={vi.fn()}
      onDeleteMeal={vi.fn()}
      onLogFood={onLogFood}
      onLogLeftover={onLogLeftover}
      onLogPlannedMeal={onLogPlannedMeal}
      onSetupNavigate={onSetupNavigate}
      onUpdateMeal={vi.fn()}
    />
  );
}

function daily(): DailyMealsResponse {
  return {
    date: "2026-05-21",
    totals: { calories: 0, protein_g: 0, carbs_g: 0, fat_g: 0, fiber_g: 0 },
    meals: []
  };
}

function guidance(): DailyGuidanceResponse {
  return {
    date: "2026-05-21",
    summary: "Start the day with a protein-forward meal.",
    totals: { calories: 0, protein_g: 0, carbs_g: 0, fat_g: 0, fiber_g: 0 },
    calories: { consumed: 0, target: 2200, remaining: 2200, percent: 0 },
    protein_g: { consumed: 0, target: 150, remaining: 150, percent: 0 },
    carbs_g: { consumed: 0, target: 220, remaining: 220, percent: 0 },
    fat_g: { consumed: 0, target: 70, remaining: 70, percent: 0 },
    fiber_g: { consumed: 0, target: 30, remaining: 30, percent: 0 },
    items: [{
      title: "Start with a meal",
      detail: "Log something with protein so the rest of the day has a clear target.",
      tone: "accent",
      action_label: "Add meal",
      action_target: "add"
    }],
    recipes: []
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

function goal(overrides: Partial<Goal> = {}): Goal {
  return {
    id: "goal-1",
    target_calories: 2200,
    protein_g: 150,
    carbs_g: 220,
    fat_g: 70,
    fiber_g: 30,
    step_goal: 8000,
    goal_type: "maintenance",
    activity_level: "moderate",
    goal_pace_kg_per_week: 0,
    updated_at: "2026-05-21T00:00:00Z",
    ...overrides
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

function plannedMealFixture(overrides: Partial<PlannedMeal> = {}): PlannedMeal {
  return {
    id: "plan-1",
    household_id: null,
    planned_date: "2026-05-21",
    meal_type: "dinner",
    food_id: null,
    recipe_id: "recipe-1",
    title: "Planned dinner",
    serving_multiplier: 1,
    notes: null,
    status: "planned",
    calories: 520,
    protein_g: 35,
    carbs_g: 55,
    fat_g: 16,
    fiber_g: 6,
    created_at: "2026-05-21T00:00:00Z",
    updated_at: "2026-05-21T00:00:00Z",
    ...overrides
  };
}

function leftoverFixture(overrides: Partial<RecipeLeftover> = {}): RecipeLeftover {
  return {
    id: "leftover-1",
    household_id: null,
    recipe_id: "recipe-1",
    title: "Leftover soup",
    remaining_servings: 2,
    original_servings: 3,
    storage_location: "fridge",
    expires_on: "2026-05-22",
    status: "active",
    notes: null,
    calories_per_serving: 240,
    protein_g: 18,
    carbs_g: 20,
    fat_g: 8,
    fiber_g: 4,
    created_at: "2026-05-21T00:00:00Z",
    updated_at: "2026-05-21T00:00:00Z",
    ...overrides
  };
}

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
