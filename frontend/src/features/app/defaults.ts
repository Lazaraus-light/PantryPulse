import type { DailyGuidanceResponse, DailyHealthResponse, DailyMealsResponse, FoodDraftPayload, Goal } from "../../types";
import { todayIso } from "../../utils/format";

export const emptyDaily: DailyMealsResponse = {
  date: todayIso(),
  totals: { calories: 0, protein_g: 0, carbs_g: 0, fat_g: 0, fiber_g: 0 },
  meals: []
};

export const emptyGuidance: DailyGuidanceResponse = {
  date: todayIso(),
  summary: "",
  totals: { calories: 0, protein_g: 0, carbs_g: 0, fat_g: 0, fiber_g: 0 },
  calories: { consumed: 0, target: 0, remaining: 0, percent: 0 },
  protein_g: { consumed: 0, target: 0, remaining: 0, percent: 0 },
  carbs_g: { consumed: 0, target: 0, remaining: 0, percent: 0 },
  fat_g: { consumed: 0, target: 0, remaining: 0, percent: 0 },
  fiber_g: { consumed: 0, target: 0, remaining: 0, percent: 0 },
  items: [],
  recipes: []
};

export const defaultGoal: Goal = {
  id: "",
  target_calories: 2200,
  protein_g: 150,
  carbs_g: 220,
  fat_g: 70,
  fiber_g: 30,
  step_goal: 8000,
  goal_type: "maintenance",
  activity_level: "moderate",
  goal_pace_kg_per_week: 0,
  updated_at: ""
};

export const emptyHealth: DailyHealthResponse = {
  date: todayIso(),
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

export const defaultDraftFood: FoodDraftPayload = {
  barcode: null,
  name: "",
  brand: null,
  serving_size_amount: 1,
  serving_size_unit: "serving",
  calories_per_serving: 0,
  protein_g: 0,
  carbs_g: 0,
  fat_g: 0,
  fiber_g: 0,
  sugar_g: 0,
  sodium_mg: 0
};
