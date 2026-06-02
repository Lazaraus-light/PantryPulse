import { todayIso } from "../../utils/format";

export type IngredientDraft = {
  food_id: string;
  name: string;
  quantity: string;
  quantity_unit: string;
  notes: string;
};

export type RecipeDraft = {
  name: string;
  description: string;
  servings: number;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  visibility: "private" | "household";
  household_id: string;
  instructions: string;
  ingredients: IngredientDraft[];
};

export type PlannerDraft = {
  planned_date: string;
  meal_type: string;
  source: "recipe" | "food";
  source_id: string;
  serving_multiplier: number;
  repeat_count: number;
  notes: string;
};

export type LeftoverPromptDraft = {
  recipe_id: string;
  title: string;
  serving_count: number;
  storage_location: string;
  expires_on: string;
  notes: string;
};

export type PlannedMealTotals = {
  calories: number;
  protein_g: number;
  recipeCount: number;
};

export const emptyIngredient: IngredientDraft = {
  food_id: "",
  name: "",
  quantity: "",
  quantity_unit: "",
  notes: ""
};

export const emptyRecipeDraft: RecipeDraft = {
  name: "",
  description: "",
  servings: 4,
  calories_per_serving: 0,
  protein_g: 0,
  carbs_g: 0,
  fat_g: 0,
  fiber_g: 0,
  visibility: "private",
  household_id: "",
  instructions: "",
  ingredients: [{ ...emptyIngredient }]
};

export const emptyPlannerDraft = (date = todayIso()): PlannerDraft => ({
  planned_date: date,
  meal_type: "dinner",
  source: "recipe",
  source_id: "",
  serving_multiplier: 1,
  repeat_count: 1,
  notes: ""
});
