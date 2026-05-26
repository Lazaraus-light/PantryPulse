import { useEffect, useMemo, useState } from "react";
import { api } from "../../services/api";
import type { DailyHealthResponse, DailyMealsResponse, Goal, User } from "../../types";
import { percent, round } from "../../utils/format";

type RangeOption = 7 | 30;

type DiaryProgressSummaryProps = {
  goal: Goal;
  selectedDate: string;
  token: string;
  user: User;
  refreshKey?: string | number;
  onError: (error: unknown) => void;
};

export type DiaryProgressDay = {
  date: string;
  meals: DailyMealsResponse;
  health: DailyHealthResponse;
};

export type DiaryProgressStats = {
  averageCalories: number;
  averageProtein: number;
  averageSteps: number;
  calorieDeltaAverage: number;
  caloriesPercentOfGoal: number;
  currentWeightKg?: number | null;
  endDate: string;
  expectedWeightChangeKg: number;
  firstWeightKg?: number | null;
  loggedMealDays: number;
  mealCount: number;
  proteinDaysOnTrack: number;
  proteinPercentOfGoal: number;
  rangeDays: number;
  startDate: string;
  stepsPercentOfGoal: number;
  totalActiveCalories: number;
  totalCalories: number;
  totalSleepMinutes: number;
  totalWorkoutMinutes: number;
  weightChangeKg?: number | null;
  weightSource: "health" | "profile" | "none";
  workoutDays: number;
};

export function DiaryProgressSummary({
  goal,
  selectedDate,
  token,
  user,
  refreshKey,
  onError
}: DiaryProgressSummaryProps) {
  const [rangeDays, setRangeDays] = useState<RangeOption>(7);
  const [days, setDays] = useState<DiaryProgressDay[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    void loadRange();
  }, [token, selectedDate, rangeDays, refreshKey]);

  async function loadRange() {
    setLoading(true);
    try {
      const dates = datesForRange(selectedDate, rangeDays);
      const [meals, health] = await Promise.all([
        Promise.all(dates.map((date) => api.dailyMeals(token, date))),
        Promise.all(dates.map((date) => api.dailyHealth(token, date)))
      ]);
      setDays(dates.map((date, index) => ({ date, meals: meals[index], health: health[index] })));
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  const stats = useMemo(
    () => buildDiaryProgressStats(days, goal, user.weight_kg),
    [days, goal, user.weight_kg]
  );
  const story = useMemo(() => diaryProgressStory(stats, goal), [stats, goal]);

  return (
    <section className="panel diary-progress-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Progress</p>
          <h2>Goal trend</h2>
        </div>
        <select value={rangeDays} onChange={(event) => setRangeDays(Number(event.target.value) as RangeOption)} aria-label="Diary progress range">
          <option value={7}>7 days</option>
          <option value={30}>30 days</option>
        </select>
      </div>

      {loading && days.length === 0 ? (
        <p className="empty-state">Loading progress.</p>
      ) : (
        <>
          <div className="diary-progress-grid">
            <ProgressStatCard
              label="Calories"
              value={`${round(stats.averageCalories)} kcal`}
              meta={story.calories}
              percent={stats.caloriesPercentOfGoal}
            />
            <ProgressStatCard
              label="Meals logged"
              value={`${stats.loggedMealDays}/${stats.rangeDays} days`}
              meta={`${stats.mealCount} total entries`}
              percent={percent(stats.loggedMealDays, stats.rangeDays)}
            />
            <ProgressStatCard
              label="Protein"
              value={`${round(stats.averageProtein)} g`}
              meta={story.protein}
              percent={stats.proteinPercentOfGoal}
            />
            <ProgressStatCard
              label="Steps"
              value={`${round(stats.averageSteps)}`}
              meta={story.steps}
              percent={stats.stepsPercentOfGoal}
            />
            <ProgressStatCard
              label="Workout"
              value={`${round(stats.totalWorkoutMinutes)} min`}
              meta={story.workouts}
              percent={percent(stats.workoutDays, stats.rangeDays)}
            />
          </div>

          <article className="diary-goal-story">
            <div>
              <span>Weight path</span>
              <strong>{story.weight}</strong>
            </div>
            <small>{formatDate(stats.startDate)} - {formatDate(stats.endDate)}</small>
          </article>

          <div className="diary-range-bars" aria-label="Daily calorie progress">
            {days.map((day) => (
              <div className="diary-range-day" key={day.date}>
                <span
                  style={{ height: `${Math.max(8, Math.min(100, percent(day.meals.totals.calories, goal.target_calories)))}%` }}
                  title={`${formatDate(day.date)}: ${round(day.meals.totals.calories)} kcal`}
                />
                <small>{formatDate(day.date)}</small>
              </div>
            ))}
          </div>
        </>
      )}
    </section>
  );
}

function ProgressStatCard({
  label,
  meta,
  percent,
  value
}: {
  label: string;
  meta: string;
  percent: number;
  value: string;
}) {
  return (
    <article className="diary-progress-card">
      <span>{label}</span>
      <strong>{value}</strong>
      <small>{meta}</small>
      <div className="progress-track" aria-hidden="true">
        <span style={{ width: `${Math.max(0, Math.min(100, percent))}%` }} />
      </div>
    </article>
  );
}

export function buildDiaryProgressStats(
  days: DiaryProgressDay[],
  goal: Goal,
  profileWeightKg?: number | null
): DiaryProgressStats {
  const orderedDays = [...days].sort((left, right) => left.date.localeCompare(right.date));
  const rangeDays = Math.max(orderedDays.length, 1);
  const totalCalories = orderedDays.reduce((total, day) => total + day.meals.totals.calories, 0);
  const totalProtein = orderedDays.reduce((total, day) => total + day.meals.totals.protein_g, 0);
  const totalSteps = orderedDays.reduce((total, day) => total + day.health.totals.steps, 0);
  const totalWorkoutMinutes = orderedDays.reduce((total, day) => total + day.health.totals.workout_minutes, 0);
  const totalActiveCalories = orderedDays.reduce((total, day) => total + day.health.totals.calories_burned, 0);
  const totalSleepMinutes = orderedDays.reduce((total, day) => total + day.health.totals.sleep_minutes, 0);
  const mealCount = orderedDays.reduce((total, day) => total + day.meals.meals.length, 0);
  const loggedMealDays = orderedDays.filter((day) => day.meals.meals.length > 0).length;
  const proteinDaysOnTrack = goal.protein_g > 0
    ? orderedDays.filter((day) => day.meals.meals.length > 0 && percent(day.meals.totals.protein_g, goal.protein_g) >= 80).length
    : 0;
  const workoutDays = orderedDays.filter((day) => day.health.totals.workout_minutes > 0).length;
  const weights = orderedDays
    .map((day) => ({ date: day.date, weight: day.health.totals.latest_weight_kg }))
    .filter((point): point is { date: string; weight: number } => typeof point.weight === "number" && Number.isFinite(point.weight));
  const firstWeightKg = weights[0]?.weight ?? null;
  const latestHealthWeightKg = weights[weights.length - 1]?.weight ?? null;
  const hasProfileWeight = typeof profileWeightKg === "number" && Number.isFinite(profileWeightKg) && profileWeightKg > 0;
  const currentWeightKg = latestHealthWeightKg ?? (hasProfileWeight ? profileWeightKg : null);
  const weightSource = latestHealthWeightKg != null ? "health" : hasProfileWeight ? "profile" : "none";
  const expectedWeightChangeKg = (goal.goal_pace_kg_per_week ?? 0) * (rangeDays / 7);

  return {
    averageCalories: totalCalories / rangeDays,
    averageProtein: totalProtein / rangeDays,
    averageSteps: totalSteps / rangeDays,
    calorieDeltaAverage: (totalCalories / rangeDays) - goal.target_calories,
    caloriesPercentOfGoal: percent(totalCalories / rangeDays, goal.target_calories),
    currentWeightKg,
    endDate: orderedDays[orderedDays.length - 1]?.date ?? "",
    expectedWeightChangeKg,
    firstWeightKg,
    loggedMealDays,
    mealCount,
    proteinDaysOnTrack,
    proteinPercentOfGoal: percent(totalProtein / rangeDays, goal.protein_g),
    rangeDays,
    startDate: orderedDays[0]?.date ?? "",
    stepsPercentOfGoal: percent(totalSteps / rangeDays, goal.step_goal),
    totalActiveCalories,
    totalCalories,
    totalSleepMinutes,
    totalWorkoutMinutes,
    weightChangeKg: firstWeightKg != null && latestHealthWeightKg != null ? latestHealthWeightKg - firstWeightKg : null,
    weightSource,
    workoutDays
  };
}

export function diaryProgressStory(stats: DiaryProgressStats, goal: Goal) {
  const calorieDelta = round(stats.calorieDeltaAverage);
  const calories = stats.mealCount === 0
    ? "Log meals to compare against your target"
    : Math.abs(calorieDelta) <= 75
      ? "Near daily calorie target"
      : `${Math.abs(calorieDelta)} kcal/day ${calorieDelta > 0 ? "over" : "under"} target`;
  const steps = goal.step_goal > 0
    ? `${round(stats.stepsPercentOfGoal)}% of ${round(goal.step_goal)} step goal`
    : "No step goal set";
  const protein = goal.protein_g > 0 && stats.mealCount > 0
    ? `${stats.proteinDaysOnTrack} day${stats.proteinDaysOnTrack === 1 ? "" : "s"} near target`
    : "Log meals to compare protein";
  const workouts = stats.totalWorkoutMinutes > 0
    ? `${stats.workoutDays} active day${stats.workoutDays === 1 ? "" : "s"} in range`
    : "No workouts logged in range";

  return {
    calories,
    protein,
    steps,
    workouts,
    weight: weightProgressStatus(stats)
  };
}

function weightProgressStatus(stats: DiaryProgressStats) {
  if (stats.weightChangeKg == null) {
    if (stats.currentWeightKg != null) {
      return `${roundOne(stats.currentWeightKg)} kg from ${stats.weightSource === "profile" ? "profile" : "latest health data"}`;
    }
    return "Add weight in Profile or sync a provider";
  }

  const actualChange = stats.weightChangeKg;
  const expectedChange = stats.expectedWeightChangeKg;
  if (Math.abs(expectedChange) < 0.05) {
    return Math.abs(actualChange) <= 0.5 ? "Stable near maintenance" : `Changed ${formatSigned(actualChange)} kg`;
  }

  const movingTowardGoal = expectedChange < 0 ? actualChange < 0 : actualChange > 0;
  const tolerance = Math.max(0.2, Math.abs(expectedChange) * 0.4);
  if (movingTowardGoal && Math.abs(actualChange - expectedChange) <= tolerance) {
    return "On goal pace";
  }
  if (movingTowardGoal) {
    return "Moving toward goal";
  }
  return "Not moving toward goal";
}

export function datesForRange(endDate: string, rangeDays: number) {
  return Array.from({ length: rangeDays }, (_, index) => shiftDate(endDate, index - rangeDays + 1));
}

function shiftDate(date: string, days: number) {
  const next = new Date(`${date}T12:00:00`);
  next.setDate(next.getDate() + days);
  return next.toISOString().slice(0, 10);
}

function formatDate(date: string) {
  if (!date) {
    return "";
  }
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric"
  }).format(new Date(`${date}T12:00:00`));
}

function formatSigned(value: number) {
  const rounded = roundOne(value);
  return `${rounded > 0 ? "+" : ""}${rounded}`;
}

function roundOne(value: number) {
  return Math.round(value * 10) / 10;
}
