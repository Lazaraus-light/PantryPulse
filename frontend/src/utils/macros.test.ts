import { describe, expect, it } from "vitest";
import type { Goal } from "../types";
import {
  gramsFromMacroPercents,
  macroPercentTotal,
  macroPercentsFromGoal
} from "./macros";

describe("macro target conversions", () => {
  it("converts stored gram goals into calorie percentages", () => {
    expect(
      macroPercentsFromGoal(goal({
        target_calories: 2000,
        protein_g: 100,
        carbs_g: 250,
        fat_g: 66.7
      }))
    ).toEqual({
      protein: 20,
      carbs: 50,
      fat: 30
    });
  });

  it("scales macro grams from percentages when calories change", () => {
    expect(
      gramsFromMacroPercents(2400, {
        protein: 20,
        carbs: 50,
        fat: 30
      })
    ).toEqual({
      protein_g: 120,
      carbs_g: 300,
      fat_g: 80
    });
  });

  it("handles zero and negative calorie inputs safely", () => {
    expect(
      macroPercentsFromGoal(goal({
        target_calories: 0,
        protein_g: 140,
        carbs_g: 200,
        fat_g: 80
      }))
    ).toEqual({
      protein: 0,
      carbs: 0,
      fat: 0
    });

    expect(
      gramsFromMacroPercents(-100, {
        protein: 30,
        carbs: -20,
        fat: 40
      })
    ).toEqual({
      protein_g: 0,
      carbs_g: 0,
      fat_g: 0
    });
  });

  it("reports over-allocated macro percentage totals", () => {
    expect(macroPercentTotal({ protein: 35, carbs: 50, fat: 25 })).toBe(110);
  });
});

function goal(overrides: Partial<Goal>): Goal {
  return {
    id: "goal-1",
    target_calories: 2000,
    protein_g: 100,
    carbs_g: 250,
    fat_g: 66.7,
    fiber_g: 30,
    step_goal: 8000,
    goal_type: "maintenance",
    updated_at: "2026-05-15T00:00:00Z",
    ...overrides
  };
}
