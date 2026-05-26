import { ArrowLeft, ArrowRight, Copy, Pencil, RefreshCw, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { MacroRing, MetricCard } from "../components/ui";
import { emptyDaily, emptyHealth } from "../features/app/defaults";
import { DiaryProgressSummary } from "../features/diary/DiaryProgressSummary";
import { HealthTrendsPanel } from "../features/health/HealthTrendsPanel";
import { MealLogEditor, type MealLogEditPayload } from "../features/meals/MealLogEditor";
import { api } from "../services/api";
import type { DailyHealthResponse, DailyMealsResponse, Food, Goal, HealthSample, MealLog, User } from "../types";
import { confirmAction } from "../utils/confirm";
import { dateFromIsoDateTime, defaultUnitForKind, formatTime, loggedAtForDate, percent, round, todayIso } from "../utils/format";
import { groupHealthEntries, standaloneEntries, workoutEntries, type HealthActivityEntry, type StandaloneHealthEntry } from "../utils/healthEntries";
import { macroPercentsFromGoal } from "../utils/macros";

const mealTypeOrder = ["breakfast", "lunch", "dinner", "snack"];

export function DiaryPage({
  foods,
  goal,
  selectedDate,
  token,
  user,
  onSelectedDateChange,
  onChanged,
  onError
}: {
  foods: Food[];
  goal: Goal;
  selectedDate: string;
  token: string;
  user: User;
  onSelectedDateChange: (date: string) => void;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [daily, setDaily] = useState<DailyMealsResponse>(emptyDaily);
  const [dailyHealth, setDailyHealth] = useState<DailyHealthResponse>(emptyHealth);
  const [loading, setLoading] = useState(false);
  const [editingMealId, setEditingMealId] = useState("");
  const targetMacroPercents = macroPercentsFromGoal(goal);

  const macroPercents = useMemo(
    () => ({
      calories: percent(daily.totals.calories, goal.target_calories),
      protein: percent(daily.totals.protein_g, goal.protein_g),
      carbs: percent(daily.totals.carbs_g, goal.carbs_g),
      fat: percent(daily.totals.fat_g, goal.fat_g)
    }),
    [daily, goal]
  );

  const mealGroups = useMemo(() => groupMeals(daily.meals), [daily.meals]);
  const healthEntries = useMemo(
    () => groupHealthEntries(dailyHealth.samples),
    [dailyHealth.samples]
  );
  const workoutHealthEntries = useMemo(() => workoutEntries(healthEntries), [healthEntries]);
  const otherHealthEntries = useMemo(() => standaloneEntries(healthEntries), [healthEntries]);
  const progressRefreshKey = useMemo(
    () => [
      selectedDate,
      daily.meals.length,
      daily.totals.calories,
      daily.totals.protein_g,
      dailyHealth.samples.length,
      dailyHealth.totals.steps,
      dailyHealth.totals.workout_minutes
    ].join(":"),
    [daily, dailyHealth, selectedDate]
  );

  useEffect(() => {
    void loadDay(selectedDate);
  }, [selectedDate, token]);

  async function loadDay(date: string) {
    setLoading(true);
    try {
      const [dailyMeals, health] = await Promise.all([
        api.dailyMeals(token, date),
        api.dailyHealth(token, date)
      ]);
      setDaily(dailyMeals);
      setDailyHealth(health);
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function deleteMeal(mealId: string) {
    if (!confirmAction("Remove this meal from the diary?")) {
      return;
    }
    try {
      await api.deleteMeal(token, mealId);
      await loadDay(selectedDate);
      await onChanged("Meal removed.");
    } catch (error) {
      onError(error);
    }
  }

  async function copyMeal(meal: MealLog) {
    try {
      await api.copyMealLog(token, meal.id, {
        meal_type: meal.meal_type,
        logged_at: loggedAtForDate(selectedDate),
        pull_from_pantry: true
      });
      await loadDay(selectedDate);
      await onChanged("Meal copied.");
    } catch (error) {
      onError(error);
    }
  }

  async function updateMeal(meal: MealLog, payload: MealLogEditPayload) {
    try {
      const updated = await api.updateMealLog(token, meal.id, payload);
      const nextDate = dateFromIsoDateTime(updated.logged_at);
      setEditingMealId("");
      if (nextDate !== selectedDate) {
        onSelectedDateChange(nextDate);
      } else {
        await loadDay(selectedDate);
      }
      await onChanged("Meal updated.");
    } catch (error) {
      onError(error);
    }
  }

  return (
    <section className="view-stack">
      <section className="panel diary-header">
        <div>
          <p className="eyebrow">Daily log</p>
          <h2>{formatDiaryDate(selectedDate)}</h2>
        </div>
        <div className="diary-actions">
          <button className="icon-button" onClick={() => onSelectedDateChange(shiftDate(selectedDate, -1))} type="button" aria-label="Previous day">
            <ArrowLeft size={18} />
          </button>
          <input
            aria-label="Diary date"
            type="date"
            value={selectedDate}
            onChange={(event) => onSelectedDateChange(event.target.value || todayIso())}
          />
          <button className="icon-button" onClick={() => onSelectedDateChange(shiftDate(selectedDate, 1))} type="button" aria-label="Next day">
            <ArrowRight size={18} />
          </button>
          <button className="icon-button" onClick={() => void loadDay(selectedDate)} type="button" aria-label="Refresh diary">
            <RefreshCw size={18} />
          </button>
        </div>
      </section>

      <div className="macro-grid">
        <MacroRing label="Calories" value={daily.totals.calories} target={goal.target_calories} percent={macroPercents.calories} unit="kcal" />
        <MacroRing label="Protein" percent={macroPercents.protein} detail={`${round(targetMacroPercents.protein)}% calories`} />
        <MacroRing label="Carbs" percent={macroPercents.carbs} detail={`${round(targetMacroPercents.carbs)}% calories`} />
        <MacroRing label="Fat" percent={macroPercents.fat} detail={`${round(targetMacroPercents.fat)}% calories`} />
      </div>

      <div className="macro-grid">
        <MetricCard label="Steps" value={dailyHealth.totals.steps} unit="steps" />
        <MetricCard label="Burned" value={dailyHealth.totals.calories_burned} unit="kcal" />
        <MetricCard label="Workout" value={dailyHealth.totals.workout_minutes} unit="min" />
        <MetricCard label="Sleep" value={dailyHealth.totals.sleep_minutes} unit="min" />
      </div>

      <DiaryProgressSummary
        goal={goal}
        refreshKey={progressRefreshKey}
        selectedDate={selectedDate}
        token={token}
        user={user}
        onError={onError}
      />

      <HealthTrendsPanel
        compact
        goal={goal}
        refreshKey={selectedDate}
        token={token}
        user={user}
        onError={onError}
      />

      <section className="panel">
        <div className="section-heading">
          <h2>Meal history</h2>
          <span>{loading ? "loading" : `${daily.meals.length} entries`}</span>
        </div>
        {mealGroups.length === 0 ? (
          <p className="empty-state">No meals logged for this day.</p>
        ) : (
          <div className="diary-groups">
            {mealGroups.map((group) => (
              <section className="diary-group" key={group.mealType}>
                <div className="diary-group-heading">
                  <h3>{labelMealType(group.mealType)}</h3>
                  <span>{round(sumCalories(group.meals))} kcal</span>
                </div>
                <div className="meal-list">
                  {group.meals.map((meal) => (
                    <article className="meal-row diary-entry" key={meal.id}>
                      <div>
                        <strong>{meal.food_name_snapshot}</strong>
                        <span>{formatTime(meal.logged_at)} · {round(meal.serving_multiplier * 100) / 100} serving</span>
                      </div>
                      <div className="meal-macros">
                        <strong>{round(meal.calories)} kcal</strong>
                        <span>{round(meal.protein_g)}p / {round(meal.carbs_g)}c / {round(meal.fat_g)}f</span>
                      </div>
                      <button className="icon-button" type="button" onClick={() => void copyMeal(meal)} aria-label={`Copy ${meal.food_name_snapshot}`}>
                        <Copy size={17} />
                      </button>
                      <button className="icon-button" type="button" onClick={() => setEditingMealId(meal.id)} aria-label={`Edit ${meal.food_name_snapshot}`}>
                        <Pencil size={17} />
                      </button>
                      <button className="icon-button danger" onClick={() => void deleteMeal(meal.id)} type="button" aria-label={`Delete ${meal.food_name_snapshot}`}>
                        <Trash2 size={17} />
                      </button>
                      {editingMealId === meal.id ? (
                        <MealLogEditor
                          foods={foods}
                          meal={meal}
                          onCancel={() => setEditingMealId("")}
                          onSave={(payload) => updateMeal(meal, payload)}
                        />
                      ) : null}
                    </article>
                  ))}
                </div>
              </section>
            ))}
          </div>
        )}
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Workout history</h2>
          <span>{loading ? "loading" : `${workoutHealthEntries.length} entries`}</span>
        </div>
        <div className="meal-list">
          {workoutHealthEntries.length === 0 ? (
            <p className="empty-state">No workouts logged for this day.</p>
          ) : (
            workoutHealthEntries.map((entry) => <ActivityEntryRow entry={entry} key={entry.id} />)
          )}
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Health samples</h2>
          <span>{loading ? "loading" : `${otherHealthEntries.length} entries`}</span>
        </div>
        <div className="meal-list">
          {otherHealthEntries.length === 0 ? (
            <p className="empty-state">No other health samples for this day.</p>
          ) : (
            otherHealthEntries.map((entry) => <HealthSampleRow entry={entry} key={entry.id} />)
          )}
        </div>
      </section>
    </section>
  );
}

function ActivityEntryRow({ entry }: { entry: HealthActivityEntry }) {
  return (
    <article className="meal-row health-entry-row">
      <div>
        <strong>{entry.label}</strong>
        <span>{entry.provider_id} · {formatTime(entry.recorded_at)}{entry.notes ? ` · ${entry.notes}` : ""}</span>
      </div>
      <div className="meal-macros health-entry-metrics">
        {entry.minutes ? <strong>{round(entry.minutes.value)} min</strong> : null}
        {entry.steps ? <span>{round(entry.steps.value)} steps</span> : null}
        {entry.calories ? <span>{round(entry.calories.value)} kcal</span> : null}
        {entry.distance ? <span>{entry.distance} {entry.distance_unit}</span> : null}
      </div>
    </article>
  );
}

function HealthSampleRow({ entry }: { entry: StandaloneHealthEntry }) {
  const sample = entry.sample;
  return (
    <article className="meal-row health-entry-row">
      <div>
        <strong>{labelHealthSample(sample)}</strong>
        <span>{sample.provider_id} · {formatTime(sample.recorded_at)}{sample.metadata.notes ? ` · ${sample.metadata.notes}` : ""}</span>
      </div>
      <div className="meal-macros">
        <strong>{round(sample.value)} {sample.unit || defaultUnitForKind(sample.kind)}</strong>
        {sample.metadata.distance ? <span>{sample.metadata.distance} {sample.metadata.distance_unit}</span> : null}
      </div>
    </article>
  );
}

function groupMeals(meals: MealLog[]) {
  const groups = new Map<string, MealLog[]>();
  meals.forEach((meal) => {
    const key = meal.meal_type.toLowerCase();
    groups.set(key, [...(groups.get(key) ?? []), meal]);
  });

  return [...groups.entries()]
    .map(([mealType, groupMeals]) => ({
      mealType,
      meals: groupMeals.sort((left, right) => right.logged_at.localeCompare(left.logged_at))
    }))
    .sort((left, right) => mealTypeRank(left.mealType) - mealTypeRank(right.mealType));
}

function mealTypeRank(mealType: string) {
  const index = mealTypeOrder.indexOf(mealType);
  return index === -1 ? mealTypeOrder.length : index;
}

function labelMealType(mealType: string) {
  return mealType.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function labelHealthKind(kind: string) {
  return kind.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function labelHealthSample(sample: HealthSample) {
  if (sample.kind === "workout_minutes" && sample.metadata.activity_label) {
    return sample.metadata.activity_label;
  }
  return labelHealthKind(sample.kind);
}

function sumCalories(meals: MealLog[]) {
  return meals.reduce((total, meal) => total + meal.calories, 0);
}

function shiftDate(date: string, days: number) {
  const next = new Date(`${date}T12:00:00`);
  next.setDate(next.getDate() + days);
  return next.toISOString().slice(0, 10);
}

function formatDiaryDate(date: string) {
  return new Intl.DateTimeFormat(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric"
  }).format(new Date(`${date}T12:00:00`));
}
