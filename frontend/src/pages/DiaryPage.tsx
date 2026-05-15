import { ArrowLeft, ArrowRight, Copy, RefreshCw, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { MacroRing } from "../components/ui";
import { emptyDaily } from "../features/app/defaults";
import { api } from "../services/api";
import type { DailyMealsResponse, Goal, MealLog } from "../types";
import { formatTime, percent, round, todayIso } from "../utils/format";
import { macroPercentsFromGoal } from "../utils/macros";

const mealTypeOrder = ["breakfast", "lunch", "dinner", "snack"];

export function DiaryPage({
  goal,
  token,
  onChanged,
  onError
}: {
  goal: Goal;
  token: string;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [selectedDate, setSelectedDate] = useState(todayIso());
  const [daily, setDaily] = useState<DailyMealsResponse>(emptyDaily);
  const [loading, setLoading] = useState(false);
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

  useEffect(() => {
    void loadDay(selectedDate);
  }, [selectedDate, token]);

  async function loadDay(date: string) {
    setLoading(true);
    try {
      setDaily(await api.dailyMeals(token, date));
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function deleteMeal(mealId: string) {
    try {
      await api.deleteMeal(token, mealId);
      await loadDay(selectedDate);
      await onChanged("Meal removed.");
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
          <button className="icon-button" onClick={() => setSelectedDate(shiftDate(selectedDate, -1))} type="button" aria-label="Previous day">
            <ArrowLeft size={18} />
          </button>
          <input
            aria-label="Diary date"
            type="date"
            value={selectedDate}
            onChange={(event) => setSelectedDate(event.target.value || todayIso())}
          />
          <button className="icon-button" onClick={() => setSelectedDate(shiftDate(selectedDate, 1))} type="button" aria-label="Next day">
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

      <section className="panel">
        <div className="section-heading">
          <h2>Timeline</h2>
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
                      <button className="icon-button" type="button" disabled aria-label="Copy meal">
                        <Copy size={17} />
                      </button>
                      <button className="icon-button danger" onClick={() => void deleteMeal(meal.id)} type="button" aria-label={`Delete ${meal.food_name_snapshot}`}>
                        <Trash2 size={17} />
                      </button>
                    </article>
                  ))}
                </div>
              </section>
            ))}
          </div>
        )}
      </section>
    </section>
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
