import { describe, expect, it } from "vitest";
import {
  canUseGramAmount,
  defaultMealAmountState,
  mealAmountPreview,
  servingMultiplierForAmount
} from "./MealAmountControls";

const gramFood = {
  serving_size_amount: 50,
  serving_size_unit: "g",
  calories_per_serving: 190,
  protein_g: 6.5,
  carbs_g: 33.5,
  fat_g: 3.5,
  fiber_g: 5
};

describe("meal amount controls", () => {
  it("converts grams into serving multiplier from the nutrition label serving size", () => {
    const multiplier = servingMultiplierForAmount(gramFood, {
      mealType: "snack",
      loggedDate: "2026-05-19",
      mode: "grams",
      servings: 1,
      grams: 75
    });

    expect(multiplier).toBe(1.5);
  });

  it("previews macros for entered grams", () => {
    const preview = mealAmountPreview(gramFood, {
      mealType: "snack",
      loggedDate: "2026-05-19",
      mode: "grams",
      servings: 1,
      grams: 75
    });

    expect(preview.calories).toBe(285);
    expect(preview.protein_g).toBe(9.75);
    expect(preview.carbs_g).toBe(50.25);
    expect(preview.fat_g).toBe(5.25);
  });

  it("disables grams for non-gram serving units", () => {
    const servingFood = { ...gramFood, serving_size_amount: 1, serving_size_unit: "serving" };

    expect(canUseGramAmount(servingFood)).toBe(false);
    expect(defaultMealAmountState(servingFood).grams).toBe(100);
    expect(servingMultiplierForAmount(servingFood, {
      mealType: "snack",
      loggedDate: "2026-05-19",
      mode: "grams",
      servings: 2,
      grams: 75
    })).toBe(2);
  });
});
