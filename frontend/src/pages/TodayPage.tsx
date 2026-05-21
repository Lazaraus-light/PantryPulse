import { Copy, Pencil } from "lucide-react";
import { MacroRing } from "../components/ui";
import { MealLogEditor, type MealLogEditPayload } from "../features/meals/MealLogEditor";
import { useState } from "react";
import type { DailyMealsResponse, Food, Goal, MealLog } from "../types";
import { confirmAction } from "../utils/confirm";
import { formatTime, round } from "../utils/format";
import { macroPercentsFromGoal } from "../utils/macros";

export function TodayView({
  daily,
  foods,
  goal,
  macroPercents,
  onCopyMeal,
  onDeleteMeal,
  onUpdateMeal
}: {
  daily: DailyMealsResponse;
  foods: Food[];
  goal: Goal;
  macroPercents: Record<string, number>;
  onCopyMeal: (meal: MealLog) => Promise<void>;
  onDeleteMeal: (mealId: string) => Promise<void>;
  onUpdateMeal: (meal: MealLog, payload: MealLogEditPayload) => Promise<void>;
}) {
  const targetMacroPercents = macroPercentsFromGoal(goal);
  const [editingMealId, setEditingMealId] = useState("");

  return (
    <section className="view-stack">
      <div className="macro-grid">
        <MacroRing label="Calories" value={daily.totals.calories} target={goal.target_calories} percent={macroPercents.calories} unit="kcal" />
        <MacroRing label="Protein" percent={macroPercents.protein} detail={`${round(targetMacroPercents.protein)}% calories`} />
        <MacroRing label="Carbs" percent={macroPercents.carbs} detail={`${round(targetMacroPercents.carbs)}% calories`} />
        <MacroRing label="Fat" percent={macroPercents.fat} detail={`${round(targetMacroPercents.fat)}% calories`} />
      </div>

      <section className="panel">
        <div className="section-heading">
          <h2>Logged meals</h2>
          <span>{daily.date}</span>
        </div>
        <div className="meal-list">
          {daily.meals.length === 0 ? (
            <p className="empty-state">No meals logged today.</p>
          ) : (
            daily.meals.map((meal) => (
              <article className="meal-row" key={meal.id}>
                <div>
                  <strong>{meal.food_name_snapshot}</strong>
                  <span>{meal.meal_type} · {formatTime(meal.logged_at)}</span>
                </div>
                <div className="meal-macros">
                  <strong>{round(meal.calories)} kcal</strong>
                  <span>{round(meal.protein_g)}p / {round(meal.carbs_g)}c / {round(meal.fat_g)}f</span>
                </div>
                <button
                  className="text-button"
                  onClick={() => {
                    if (confirmAction(`Remove ${meal.food_name_snapshot} from today's log?`)) {
                      void onDeleteMeal(meal.id);
                    }
                  }}
                  type="button"
                >
                  Remove
                </button>
                <button className="icon-button" onClick={() => void onCopyMeal(meal)} type="button" aria-label={`Copy ${meal.food_name_snapshot}`}>
                  <Copy size={17} />
                </button>
                <button className="icon-button" onClick={() => setEditingMealId(meal.id)} type="button" aria-label={`Edit ${meal.food_name_snapshot}`}>
                  <Pencil size={17} />
                </button>
                {editingMealId === meal.id ? (
                  <MealLogEditor
                    foods={foods}
                    meal={meal}
                    onCancel={() => setEditingMealId("")}
                    onSave={async (payload) => {
                      await onUpdateMeal(meal, payload);
                      setEditingMealId("");
                    }}
                  />
                ) : null}
              </article>
            ))
          )}
        </div>
      </section>
    </section>
  );
}
