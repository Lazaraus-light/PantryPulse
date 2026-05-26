import { describe, expect, it } from "vitest";
import type { DailyHealthResponse, DailyMealsResponse, Goal, MealLog } from "../../types";
import { buildDiaryProgressStats, datesForRange, diaryProgressStory, type DiaryProgressDay } from "./DiaryProgressSummary";

describe("DiaryProgressSummary helpers", () => {
  it("builds weekly progress from meals, activity, and health weight", () => {
    const stats = buildDiaryProgressStats(
      [
        day("2026-05-19", { calories: 1800, protein: 130, meals: 2, steps: 4000, workoutMinutes: 30, weightKg: 80 }),
        day("2026-05-20", { calories: 2200, protein: 150, meals: 3, steps: 8000, workoutMinutes: 0 }),
        day("2026-05-21", { calories: 2000, protein: 120, meals: 2, steps: 6000, workoutMinutes: 45, weightKg: 79.4 })
      ],
      goal({ goal_pace_kg_per_week: -0.5 }),
      81
    );

    expect(stats.averageCalories).toBe(2000);
    expect(stats.averageProtein).toBeCloseTo(133.33);
    expect(stats.proteinDaysOnTrack).toBe(3);
    expect(stats.loggedMealDays).toBe(3);
    expect(stats.mealCount).toBe(7);
    expect(stats.averageSteps).toBe(6000);
    expect(stats.totalWorkoutMinutes).toBe(75);
    expect(stats.workoutDays).toBe(2);
    expect(stats.currentWeightKg).toBe(79.4);
    expect(stats.weightSource).toBe("health");
    expect(stats.weightChangeKg).toBeCloseTo(-0.6);
  });

  it("uses profile weight when no health weight exists", () => {
    const stats = buildDiaryProgressStats(
      [day("2026-05-21", { calories: 0, protein: 0, meals: 0, steps: 0, workoutMinutes: 0 })],
      goal(),
      82.5
    );
    const story = diaryProgressStory(stats, goal());

    expect(stats.currentWeightKg).toBe(82.5);
    expect(stats.weightSource).toBe("profile");
    expect(story.weight).toContain("profile");
  });

  it("returns dates ending on the selected diary date", () => {
    expect(datesForRange("2026-05-21", 3)).toEqual([
      "2026-05-19",
      "2026-05-20",
      "2026-05-21"
    ]);
  });
});

function day(
  date: string,
  {
    calories,
    protein,
    meals,
    steps,
    workoutMinutes,
    weightKg
  }: {
    calories: number;
    protein: number;
    meals: number;
    steps: number;
    workoutMinutes: number;
    weightKg?: number;
  }
): DiaryProgressDay {
  return {
    date,
    meals: dailyMeals(date, calories, protein, meals),
    health: dailyHealth(date, steps, workoutMinutes, weightKg)
  };
}

function dailyMeals(date: string, calories: number, protein: number, meals: number): DailyMealsResponse {
  return {
    date,
    totals: { calories, protein_g: protein, carbs_g: 0, fat_g: 0, fiber_g: 0 },
    meals: Array.from({ length: meals }, (_, index) => mealLog({ id: `${date}-${index}` }))
  };
}

function dailyHealth(date: string, steps: number, workoutMinutes: number, weightKg?: number): DailyHealthResponse {
  return {
    date,
    totals: {
      steps,
      calories_burned: 0,
      workout_minutes: workoutMinutes,
      sleep_minutes: 0,
      latest_weight_kg: weightKg ?? null,
      latest_body_fat_percent: null
    },
    samples: []
  };
}

function mealLog(overrides: Partial<MealLog> = {}): MealLog {
  return {
    id: "meal-1",
    food_id: "food-1",
    meal_type: "breakfast",
    logged_at: "2026-05-21T08:00:00Z",
    serving_multiplier: 1,
    food_name_snapshot: "Oats",
    calories: 100,
    protein_g: 5,
    carbs_g: 10,
    fat_g: 3,
    fiber_g: 2,
    ...overrides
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
    goal_type: "weight_loss",
    activity_level: "moderate",
    goal_pace_kg_per_week: -0.5,
    updated_at: "2026-05-21T00:00:00Z",
    ...overrides
  };
}
