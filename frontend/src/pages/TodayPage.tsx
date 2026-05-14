import { MacroRing } from "../components/ui";
import type { DailyMealsResponse, Goal } from "../types";
import { formatTime, round } from "../utils/format";
import { macroPercentsFromGoal } from "../utils/macros";

export function TodayView({
  daily,
  goal,
  macroPercents,
  onDeleteMeal
}: {
  daily: DailyMealsResponse;
  goal: Goal;
  macroPercents: Record<string, number>;
  onDeleteMeal: (mealId: string) => Promise<void>;
}) {
  const targetMacroPercents = macroPercentsFromGoal(goal);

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
                <button className="text-button" onClick={() => onDeleteMeal(meal.id)} type="button">
                  Remove
                </button>
              </article>
            ))
          )}
        </div>
      </section>
    </section>
  );
}
