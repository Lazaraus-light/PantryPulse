import type { User } from "../types";
import type { MacroPercentTargets } from "./macros";

const caloriesPerKg = 7700;

export const activityLevelOptions = [
  { value: "sedentary", label: "Sedentary", factor: 1.2 },
  { value: "light", label: "Lightly active", factor: 1.375 },
  { value: "moderate", label: "Moderately active", factor: 1.55 },
  { value: "active", label: "Active", factor: 1.725 },
  { value: "very_active", label: "Very active", factor: 1.9 }
];

export type GoalTargetEstimate = {
  bmrCalories: number;
  maintenanceCalories: number;
  targetCalories: number;
  macroPercents: MacroPercentTargets;
  basis: string;
  bmi?: number;
  bmiCategory?: string;
};

export type ProfileMetricEstimate = {
  age?: number;
  bmi?: number;
  bmiCategory?: string;
  bmrCalories?: number;
  bmrBasis?: string;
};

export function estimateGoalTargets({
  activityLevel,
  goalPaceKgPerWeek,
  goalType,
  user
}: {
  activityLevel: string;
  goalPaceKgPerWeek: number;
  goalType: string;
  user: User;
}): GoalTargetEstimate | null {
  const weightKg = positiveNumber(user.weight_kg);
  if (!weightKg) {
    return null;
  }

  const profileEstimate = estimateProfileMetrics(user);
  const activityFactor = activityLevelOptions.find((option) => option.value === activityLevel)?.factor ?? 1.55;
  const bmr = profileEstimate.bmrCalories ?? fallbackRestingEstimate(weightKg, positiveNumber(user.height_cm));
  const maintenanceCalories = roundToNearest(bmr * activityFactor, 25);
  const targetCalories = Math.max(
    1200,
    roundToNearest(maintenanceCalories + (goalPaceKgPerWeek * caloriesPerKg / 7), 25)
  );

  return {
    bmrCalories: roundToNearest(bmr, 1),
    maintenanceCalories,
    targetCalories,
    macroPercents: macroPercentsForGoalType(goalType),
    basis: profileEstimate.bmrBasis ?? "Weight estimate",
    bmi: profileEstimate.bmi,
    bmiCategory: profileEstimate.bmiCategory
  };
}

export function estimateProfileMetrics(user: User): ProfileMetricEstimate {
  const weightKg = positiveNumber(user.weight_kg);
  const heightCm = positiveNumber(user.height_cm);
  const bodyFatPercent = rangeNumber(user.body_fat_percent, 0, 80);
  const age = ageFromBirthYear(user.birth_year);
  const sex = normalizedSex(user.sex_for_bmr);
  const bmi = weightKg && heightCm ? roundToNearest(weightKg / ((heightCm / 100) ** 2), 0.1) : undefined;

  if (!weightKg) {
    return {
      age,
      bmi,
      bmiCategory: bmi == null ? undefined : bmiCategory(bmi)
    };
  }

  if (heightCm && age && sex) {
    const bmr = 10 * weightKg + 6.25 * heightCm - 5 * age + (sex === "male" ? 5 : -161);
    return {
      age,
      bmi,
      bmiCategory: bmi == null ? undefined : bmiCategory(bmi),
      bmrCalories: roundToNearest(bmr, 1),
      bmrBasis: "Mifflin-St Jeor BMR from profile"
    };
  }

  if (bodyFatPercent != null) {
    const leanMassKg = weightKg * (1 - bodyFatPercent / 100);
    return {
      age,
      bmi,
      bmiCategory: bmi == null ? undefined : bmiCategory(bmi),
      bmrCalories: roundToNearest(370 + 21.6 * leanMassKg, 1),
      bmrBasis: "Katch-McArdle BMR from body fat"
    };
  }

  if (heightCm) {
    return {
      age,
      bmi,
      bmiCategory: bmi == null ? undefined : bmiCategory(bmi),
      bmrCalories: roundToNearest(fallbackRestingEstimate(weightKg, heightCm), 1),
      bmrBasis: "Weight and height BMR fallback"
    };
  }

  return {
    age,
    bmrCalories: roundToNearest(fallbackRestingEstimate(weightKg, null), 1),
    bmrBasis: "Weight-only BMR fallback"
  };
}

export function macroPercentsForGoalType(goalType: string): MacroPercentTargets {
  switch (goalType) {
    case "weight_loss":
      return { protein: 30, carbs: 40, fat: 30 };
    case "muscle_gain":
      return { protein: 30, carbs: 45, fat: 25 };
    case "weight_gain":
      return { protein: 25, carbs: 50, fat: 25 };
    default:
      return { protein: 25, carbs: 45, fat: 30 };
  }
}

export function defaultPaceForGoalType(goalType: string) {
  switch (goalType) {
    case "weight_loss":
      return -0.5;
    case "weight_gain":
    case "muscle_gain":
      return 0.25;
    default:
      return 0;
  }
}

export function goalPaceOptions(goalType: string) {
  if (goalType === "weight_loss") {
    return [
      { value: -0.25, label: "Lose 0.25 kg/week" },
      { value: -0.5, label: "Lose 0.5 kg/week" },
      { value: -0.75, label: "Lose 0.75 kg/week" },
      { value: -1, label: "Lose 1 kg/week" }
    ];
  }
  if (goalType === "weight_gain" || goalType === "muscle_gain") {
    return [
      { value: 0.25, label: "Gain 0.25 kg/week" },
      { value: 0.5, label: "Gain 0.5 kg/week" }
    ];
  }
  return [{ value: 0, label: "Maintain weight" }];
}

function fallbackRestingEstimate(weightKg: number, heightCm: number | null) {
  if (!heightCm) {
    return weightKg * 22;
  }
  const heightM = heightCm / 100;
  const bmi = weightKg / (heightM * heightM);
  if (bmi >= 30) {
    return weightKg * 20;
  }
  if (bmi < 18.5) {
    return weightKg * 24;
  }
  return weightKg * 22;
}

function positiveNumber(value?: number | null) {
  return typeof value === "number" && Number.isFinite(value) && value > 0 ? value : null;
}

function rangeNumber(value: number | null | undefined, min: number, max: number) {
  return typeof value === "number" && Number.isFinite(value) && value >= min && value <= max ? value : null;
}

function roundToNearest(value: number, increment: number) {
  return Math.round(value / increment) * increment;
}

function ageFromBirthYear(value?: number | null) {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return undefined;
  }
  const age = new Date().getFullYear() - value;
  return age >= 13 && age <= 120 ? age : undefined;
}

function normalizedSex(value?: string | null) {
  const normalized = value?.trim().toLowerCase();
  return normalized === "male" || normalized === "female" ? normalized : null;
}

function bmiCategory(value: number) {
  if (value < 18.5) {
    return "underweight";
  }
  if (value < 25) {
    return "healthy range";
  }
  if (value < 30) {
    return "overweight";
  }
  return "obesity range";
}
