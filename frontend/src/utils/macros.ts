import type { Goal } from "../types";

const proteinCaloriesPerGram = 4;
const carbsCaloriesPerGram = 4;
const fatCaloriesPerGram = 9;

export type MacroPercentTargets = {
  protein: number;
  carbs: number;
  fat: number;
};

export function macroPercentsFromGoal(goal: Goal): MacroPercentTargets {
  return {
    protein: percentFromGrams(goal.protein_g, goal.target_calories, proteinCaloriesPerGram),
    carbs: percentFromGrams(goal.carbs_g, goal.target_calories, carbsCaloriesPerGram),
    fat: percentFromGrams(goal.fat_g, goal.target_calories, fatCaloriesPerGram)
  };
}

export function gramsFromMacroPercents(
  calories: number,
  targets: MacroPercentTargets
) {
  return {
    protein_g: gramsFromPercent(calories, targets.protein, proteinCaloriesPerGram),
    carbs_g: gramsFromPercent(calories, targets.carbs, carbsCaloriesPerGram),
    fat_g: gramsFromPercent(calories, targets.fat, fatCaloriesPerGram)
  };
}

export function macroPercentTotal(targets: MacroPercentTargets) {
  return targets.protein + targets.carbs + targets.fat;
}

function percentFromGrams(grams: number, calories: number, caloriesPerGram: number) {
  if (calories <= 0) {
    return 0;
  }
  return roundOne((grams * caloriesPerGram / calories) * 100);
}

function gramsFromPercent(calories: number, percent: number, caloriesPerGram: number) {
  return roundOne((Math.max(calories, 0) * Math.max(percent, 0) / 100) / caloriesPerGram);
}

function roundOne(value: number) {
  return Math.round(value * 10) / 10;
}
