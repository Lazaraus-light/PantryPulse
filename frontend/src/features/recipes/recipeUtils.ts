import type { ExternalRecipeDetail, PlannedMeal, Recipe, RecipeLeftover } from "../../types";
import { todayIso } from "../../utils/format";
import { emptyIngredient, type IngredientDraft, type LeftoverPromptDraft, type PlannedMealTotals, type RecipeDraft } from "./recipeTypes";

export function plannedMealTotals(plannedMeals: PlannedMeal[]): PlannedMealTotals {
  return plannedMeals.reduce(
    (totals, plannedMeal) => ({
      calories: totals.calories + plannedMeal.calories,
      protein_g: totals.protein_g + plannedMeal.protein_g,
      recipeCount: totals.recipeCount + (plannedMeal.recipe_id ? 1 : 0)
    }),
    { calories: 0, protein_g: 0, recipeCount: 0 }
  );
}

export function groupPlannedMealsByDate(plannedMeals: PlannedMeal[]) {
  const groups = new Map<string, PlannedMeal[]>();
  plannedMeals.forEach((plannedMeal) => {
    groups.set(plannedMeal.planned_date, [...(groups.get(plannedMeal.planned_date) ?? []), plannedMeal]);
  });
  for (const [date, meals] of groups) {
    groups.set(date, meals.sort((left, right) => mealTypeRank(left.meal_type) - mealTypeRank(right.meal_type)));
  }
  return groups;
}

export function weekStartFor(date: string) {
  const value = new Date(`${date}T12:00:00`);
  const day = value.getDay();
  const diff = day === 0 ? -6 : 1 - day;
  value.setDate(value.getDate() + diff);
  return value.toISOString().slice(0, 10);
}

export function datesForRange(startDate: string, days: number) {
  return Array.from({ length: days }, (_, index) => shiftIsoDate(startDate, index));
}

export function shiftIsoDate(date: string, days: number) {
  const value = new Date(`${date}T12:00:00`);
  value.setDate(value.getDate() + days);
  return value.toISOString().slice(0, 10);
}

export function formatShortDate(date: string) {
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric"
  }).format(new Date(`${date}T12:00:00`));
}

export function formatWeekday(date: string) {
  return new Intl.DateTimeFormat(undefined, {
    weekday: "short"
  }).format(new Date(`${date}T12:00:00`));
}

export function clampRepeatCount(value: number) {
  if (!Number.isFinite(value)) {
    return 1;
  }
  return Math.max(1, Math.min(7, Math.round(value)));
}

export function defaultRemainingServings(recipeServings: number, loggedServings: number) {
  if (!Number.isFinite(recipeServings) || !Number.isFinite(loggedServings)) {
    return 0;
  }
  return Math.max(0, Math.round((recipeServings - loggedServings) * 10) / 10);
}

export function defaultLeftoverExpiresOn(storageLocation: string) {
  const days = storageLocation === "freezer" ? 90 : storageLocation === "pantry" ? 14 : 3;
  return shiftIsoDate(todayIso(), days);
}

export function leftoverPromptFromRecipe(recipe: Recipe, servingCount: number, mealType: string): LeftoverPromptDraft {
  return {
    recipe_id: recipe.id,
    title: recipe.name,
    serving_count: Math.max(0.1, servingCount),
    storage_location: "fridge",
    expires_on: defaultLeftoverExpiresOn("fridge"),
    notes: `Saved after ${labelMealType(mealType).toLowerCase()} logging`
  };
}

export function leftoverPromptFromPlannedMeal(plannedMeal: PlannedMeal): LeftoverPromptDraft {
  return {
    recipe_id: plannedMeal.recipe_id ?? "",
    title: plannedMeal.title,
    serving_count: Math.max(0.1, plannedMeal.serving_multiplier),
    storage_location: "fridge",
    expires_on: defaultLeftoverExpiresOn("fridge"),
    notes: `Saved after logging ${formatShortDate(plannedMeal.planned_date)} ${labelMealType(plannedMeal.meal_type).toLowerCase()} plan`
  };
}

export function groupLeftoversByStorage(leftovers: RecipeLeftover[]) {
  const order = ["fridge", "freezer", "pantry", "other"];
  const groups = new Map<string, RecipeLeftover[]>();
  leftovers.forEach((leftover) => {
    const storageLocation = order.includes(leftover.storage_location) ? leftover.storage_location : "other";
    groups.set(storageLocation, [...(groups.get(storageLocation) ?? []), leftover]);
  });
  return order
    .filter((storageLocation) => groups.has(storageLocation))
    .map((storageLocation) => {
      const groupLeftovers = [...(groups.get(storageLocation) ?? [])].sort(sortLeftoversByExpiry);
      return {
        storageLocation,
        leftovers: groupLeftovers,
        servings: groupLeftovers.reduce((total, leftover) => total + leftover.remaining_servings, 0)
      };
    });
}

export function leftoverExpiryTone(leftover: RecipeLeftover): "good" | "warn" | "neutral" {
  if (!leftover.expires_on) {
    return leftover.storage_location === "freezer" ? "neutral" : "warn";
  }
  const days = daysUntil(leftover.expires_on);
  if (days < 0 || (leftover.storage_location !== "freezer" && days <= 2)) {
    return "warn";
  }
  if (leftover.storage_location === "freezer") {
    return "neutral";
  }
  return "good";
}

export function leftoverExpiryLabel(leftover: RecipeLeftover) {
  if (!leftover.expires_on) {
    return leftover.storage_location === "freezer" ? "frozen" : "no date";
  }
  const days = daysUntil(leftover.expires_on);
  if (days < 0) {
    return "overdue";
  }
  if (days === 0) {
    return "use today";
  }
  if (leftover.storage_location === "freezer") {
    return "frozen";
  }
  if (days <= 2) {
    return `${days}d left`;
  }
  return "stored";
}

export function formatLeftoverExpiry(leftover: RecipeLeftover) {
  if (!leftover.expires_on) {
    return leftover.storage_location === "freezer" ? "frozen, no use-by date" : "use-by date missing";
  }
  const days = daysUntil(leftover.expires_on);
  if (days < 0) {
    return `expired ${formatShortDate(leftover.expires_on)}`;
  }
  if (days === 0) {
    return "use by today";
  }
  return `use by ${formatShortDate(leftover.expires_on)}`;
}

export function labelMealType(mealType: string) {
  return mealType.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export function labelStorageLocation(storageLocation: string) {
  return storageLocation.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export function formatServings(value: number): string {
  const rounded = Math.round(value * 100) / 100;
  return `${rounded} ${rounded === 1 ? "serving" : "servings"}`;
}

export function formatKcal(value: number): string {
  return `${Math.round(value)} kcal`;
}

export function formatPerServingKcal(value: number): string {
  return value > 0 ? `about ${formatKcal(value)} / serving` : "calorie estimate missing";
}

export function formatScore(value: number): number {
  return Math.round(value);
}

export function recipeDraftPayload(draft: RecipeDraft): Record<string, unknown> {
  return {
    name: draft.name,
    description: draft.description || null,
    servings: draft.servings,
    calories_per_serving: draft.calories_per_serving,
    protein_g: draft.protein_g,
    carbs_g: draft.carbs_g,
    fat_g: draft.fat_g,
    fiber_g: draft.fiber_g,
    visibility: draft.visibility,
    household_id: draft.visibility === "household" ? draft.household_id || null : null,
    ingredients: draft.ingredients
      .filter((ingredient) => ingredient.name.trim())
      .map((ingredient) => ({
        food_id: ingredient.food_id || null,
        name: ingredient.name,
        quantity: ingredient.quantity ? Number(ingredient.quantity) : null,
        quantity_unit: ingredient.quantity_unit || null,
        notes: ingredient.notes || null
      })),
    instructions: draft.instructions
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean)
  };
}

export function recipeToDraft(recipe: Recipe): RecipeDraft {
  return {
    name: recipe.name,
    description: recipe.description ?? "",
    servings: recipe.servings,
    calories_per_serving: recipe.calories_per_serving,
    protein_g: recipe.protein_g,
    carbs_g: recipe.carbs_g,
    fat_g: recipe.fat_g,
    fiber_g: recipe.fiber_g,
    visibility: recipe.visibility === "household" ? "household" : "private",
    household_id: recipe.household_id ?? "",
    instructions: recipe.instructions.join("\n"),
    ingredients: recipe.ingredients.length
      ? recipe.ingredients.map((ingredient) => ({
          food_id: ingredient.food_id ?? "",
          name: ingredient.name,
          quantity: ingredient.quantity?.toString() ?? "",
          quantity_unit: ingredient.quantity_unit ?? "",
          notes: ingredient.notes ?? ""
        }))
      : [{ ...emptyIngredient }]
  };
}

export function externalRecipeToDraft(detail: ExternalRecipeDetail): RecipeDraft {
  return {
    name: detail.name,
    description: "",
    servings: 1,
    calories_per_serving: 0,
    protein_g: 0,
    carbs_g: 0,
    fat_g: 0,
    fiber_g: 0,
    visibility: "private",
    household_id: "",
    instructions: detail.instructions.join("\n"),
    ingredients: detail.ingredients.length
      ? detail.ingredients.map((ingredient) => {
          const [quantity, quantityUnit] = parseExternalMeasure(ingredient.measure);
          return {
            food_id: "",
            name: ingredient.name,
            quantity,
            quantity_unit: quantityUnit,
            notes: ingredient.measure ?? ""
          };
        })
      : [{ ...emptyIngredient }]
  };
}

export function updateIngredientDraft(draft: RecipeDraft, index: number, ingredient: IngredientDraft): RecipeDraft {
  return {
    ...draft,
    ingredients: draft.ingredients.map((entry, entryIndex) =>
      entryIndex === index ? ingredient : entry
    )
  };
}

export function removeIngredientDraft(draft: RecipeDraft, index: number): RecipeDraft {
  const ingredients = draft.ingredients.filter((_, entryIndex) => entryIndex !== index);
  return {
    ...draft,
    ingredients: ingredients.length ? ingredients : [{ ...emptyIngredient }]
  };
}

function sortLeftoversByExpiry(left: RecipeLeftover, right: RecipeLeftover) {
  const leftExpiry = left.expires_on ?? "9999-12-31";
  const rightExpiry = right.expires_on ?? "9999-12-31";
  return leftExpiry.localeCompare(rightExpiry) || left.title.localeCompare(right.title);
}

function daysUntil(date: string) {
  const start = new Date(`${todayIso()}T12:00:00`);
  const end = new Date(`${date}T12:00:00`);
  return Math.round((end.getTime() - start.getTime()) / 86_400_000);
}

function mealTypeRank(mealType: string) {
  const order = ["breakfast", "lunch", "dinner", "snack"];
  const index = order.indexOf(mealType);
  return index === -1 ? order.length : index;
}

function parseExternalMeasure(measure?: string | null): [string, string] {
  const value = measure?.trim();
  if (!value) {
    return ["", ""];
  }
  const [first, ...rest] = value.split(/\s+/);
  const quantity = parseQuantity(first);
  if (quantity != null) {
    return [String(quantity), rest.join(" ")];
  }

  const match = first.match(/^(\d+(?:\.\d+)?)(.*)$/);
  if (match) {
    return [match[1], [match[2], ...rest].join(" ").trim()];
  }
  return ["", value];
}

function parseQuantity(value: string): number | null {
  if (value.includes("/")) {
    const [left, right] = value.split("/");
    const numerator = Number(left);
    const denominator = Number(right);
    if (denominator > 0 && Number.isFinite(numerator)) {
      return Math.round((numerator / denominator) * 100) / 100;
    }
  }
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : null;
}
