import { Activity, CalendarDays, Copy, PackageCheck, Pencil, Plus, ScanBarcode, Sparkles, Target, Utensils } from "lucide-react";
import { MacroRing, StatusPill } from "../components/ui";
import { MealLogEditor, type MealLogEditPayload } from "../features/meals/MealLogEditor";
import { SetupChecklist, type SetupTarget } from "../features/onboarding/SetupChecklist";
import { useState } from "react";
import type { DailyGuidanceResponse, DailyHealthResponse, DailyMealsResponse, Food, Goal, GuidanceItem, HealthProvider, Household, MealLog, PlannedMeal, RecipeLeftover, User } from "../types";
import { confirmAction } from "../utils/confirm";
import { formatTime, round } from "../utils/format";
import { macroPercentsFromGoal } from "../utils/macros";

export function TodayView({
  daily,
  foods,
  guidance,
  goal,
  healthDaily,
  healthProviders,
  households,
  macroPercents,
  plannedMeals,
  leftovers,
  user,
  onCopyMeal,
  onDeleteMeal,
  onLogFood,
  onLogLeftover,
  onLogPlannedMeal,
  onSetupNavigate,
  onUpdateMeal
}: {
  daily: DailyMealsResponse;
  foods: Food[];
  guidance: DailyGuidanceResponse;
  goal: Goal;
  healthDaily: DailyHealthResponse;
  healthProviders: HealthProvider[];
  households: Household[];
  macroPercents: Record<string, number>;
  plannedMeals: PlannedMeal[];
  leftovers: RecipeLeftover[];
  user: User;
  onCopyMeal: (meal: MealLog) => Promise<void>;
  onDeleteMeal: (mealId: string) => Promise<void>;
  onLogFood: (food: Food, mealType: string) => Promise<void>;
  onLogLeftover: (leftover: RecipeLeftover, mealType: string, servings: number) => Promise<void>;
  onLogPlannedMeal: (plannedMeal: PlannedMeal) => Promise<void>;
  onSetupNavigate: (target: SetupTarget) => void;
  onUpdateMeal: (meal: MealLog, payload: MealLogEditPayload) => Promise<void>;
}) {
  const targetMacroPercents = macroPercentsFromGoal(goal);
  const [editingMealId, setEditingMealId] = useState("");
  const logAgainFoods = logAgainCandidates(foods);
  const healthConnected = healthProviders.some((provider) => provider.status === "connected" || Boolean(provider.last_synced_at));

  return (
    <section className="view-stack">
      <div className="macro-grid">
        <MacroRing label="Calories" value={daily.totals.calories} target={goal.target_calories} percent={macroPercents.calories} unit="kcal" />
        <MacroRing label="Protein" percent={macroPercents.protein} detail={`${round(targetMacroPercents.protein)}% calories`} />
        <MacroRing label="Carbs" percent={macroPercents.carbs} detail={`${round(targetMacroPercents.carbs)}% calories`} />
        <MacroRing label="Fat" percent={macroPercents.fat} detail={`${round(targetMacroPercents.fat)}% calories`} />
      </div>

      <SetupChecklist
        daily={daily}
        foods={foods}
        goal={goal}
        healthDaily={healthDaily}
        healthProviders={healthProviders}
        households={households}
        user={user}
        onNavigate={onSetupNavigate}
      />

      <TodayGuidancePanel
        guidance={guidance}
        onNavigate={onSetupNavigate}
      />

      <section className="panel today-actions-panel">
        <div className="section-heading">
          <h2>Next action</h2>
          <span>{daily.meals.length ? "keep momentum" : "start today"}</span>
        </div>
        <div className="today-action-grid">
          <button className="primary-button" onClick={() => onSetupNavigate({ screen: "add" })} type="button">
            <Plus size={18} />
            {daily.meals.length ? "Add meal" : "Add first meal"}
          </button>
          <button className="secondary-button" onClick={() => onSetupNavigate({ screen: "add" })} type="button">
            <ScanBarcode size={18} />
            Scan barcode
          </button>
          <button className="secondary-button" onClick={() => onSetupNavigate({ screen: "settings", tab: "recipes" })} type="button">
            <Utensils size={18} />
            Cook from pantry
          </button>
          {!healthConnected ? (
            <button className="secondary-button" onClick={() => onSetupNavigate({ screen: "health" })} type="button">
              <Activity size={18} />
              Connect health
            </button>
          ) : null}
        </div>
      </section>

      <TodayPlanPanel
        plannedMeals={plannedMeals}
        onLogPlannedMeal={onLogPlannedMeal}
        onPlanNavigate={() => onSetupNavigate({ screen: "settings", tab: "recipes" })}
      />

      <TodayLeftoversPanel
        referenceDate={daily.date}
        leftovers={leftovers}
        onLogLeftover={onLogLeftover}
        onRecipeNavigate={() => onSetupNavigate({ screen: "settings", tab: "recipes" })}
      />

      <section className="panel">
        <div className="section-heading">
          <h2>Log again</h2>
          <span>{logAgainFoods.length ? `${logAgainFoods.length} shortcuts` : "recent foods"}</span>
        </div>
        {logAgainFoods.length ? (
          <div className="meal-list">
            {logAgainFoods.map((food) => (
              <article className="meal-row today-log-again-row" key={food.id}>
                <div>
                  <strong>{food.name}</strong>
                  <span>{food.brand || food.serving_size_unit} · {round(food.calories_per_serving)} kcal</span>
                </div>
                <div className="meal-macros">
                  <strong>{round(food.protein_g)}p / {round(food.carbs_g)}c / {round(food.fat_g)}f</strong>
                  <span>{food.is_favorite ? "usual" : "recent"}</span>
                </div>
                <button className="secondary-button compact-button" onClick={() => void onLogFood(food, defaultMealType())} type="button">
                  <Plus size={15} />
                  Log
                </button>
              </article>
            ))}
          </div>
        ) : (
          <p className="empty-state">Saved foods will appear here after you add or scan them.</p>
        )}
      </section>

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

function TodayGuidancePanel({
  guidance,
  onNavigate
}: {
  guidance: DailyGuidanceResponse;
  onNavigate: (target: SetupTarget) => void;
}) {
  const items = guidance.items.slice(0, 3);
  const recipes = guidance.recipes.slice(0, 2);

  return (
    <section className="panel today-guidance-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Today</p>
          <h2>What fits today?</h2>
        </div>
        <StatusPill label={guidance.date} tone="neutral" icon={<Sparkles size={14} />} />
      </div>
      <p className="today-guidance-summary">{guidance.summary || "Log a meal to unlock today's guidance."}</p>
      <div className="guidance-balance-grid">
        <article>
          <span>Calories left</span>
          <strong>{round(guidance.calories.remaining)}</strong>
          <small>{round(guidance.calories.percent)}% used</small>
        </article>
        <article>
          <span>Protein left</span>
          <strong>{round(guidance.protein_g.remaining)} g</strong>
          <small>{round(guidance.protein_g.percent)}% used</small>
        </article>
      </div>
      {items.length ? (
        <div className="guidance-item-list">
          {items.map((item) => (
            <GuidanceItemRow
              item={item}
              key={`${item.title}-${item.detail}`}
              onNavigate={() => onNavigate(guidanceTarget(item.action_target))}
            />
          ))}
        </div>
      ) : null}
      {recipes.length ? (
        <div className="guidance-recipe-list">
          {recipes.map((recipe) => (
            <article className="guidance-recipe-row" key={recipe.recipe_id}>
              <div>
                <strong>{recipe.title}</strong>
                <span>{round(recipe.calories)} kcal · {round(recipe.protein_g)} g protein · {recipe.missing_ingredient_count} missing</span>
              </div>
              <button className="secondary-button compact-button" type="button" onClick={() => onNavigate({ screen: "settings", tab: "recipes" })}>
                <Utensils size={15} />
                Recipes
              </button>
            </article>
          ))}
        </div>
      ) : null}
    </section>
  );
}

function GuidanceItemRow({
  item,
  onNavigate
}: {
  item: GuidanceItem;
  onNavigate: () => void;
}) {
  return (
    <article className="guidance-item-row">
      <Target size={17} />
      <div>
        <StatusPill label={item.title} tone={statusTone(item.tone)} />
        <span>{item.detail}</span>
      </div>
      <button className="secondary-button compact-button" type="button" onClick={onNavigate}>
        {item.action_label}
      </button>
    </article>
  );
}

function statusTone(tone: string): "good" | "warn" | "neutral" | "accent" {
  if (tone === "good" || tone === "warn" || tone === "neutral" || tone === "accent") {
    return tone;
  }
  return "neutral";
}

function guidanceTarget(target: string): SetupTarget {
  if (target === "recipes") {
    return { screen: "settings", tab: "recipes" };
  }
  if (target === "pantry") {
    return { screen: "settings", tab: "pantry" };
  }
  if (target === "goals") {
    return { screen: "settings", tab: "goals" };
  }
  if (target === "health") {
    return { screen: "health" };
  }
  return { screen: "add" };
}

function TodayPlanPanel({
  plannedMeals,
  onLogPlannedMeal,
  onPlanNavigate
}: {
  plannedMeals: PlannedMeal[];
  onLogPlannedMeal: (plannedMeal: PlannedMeal) => Promise<void>;
  onPlanNavigate: () => void;
}) {
  const actionableMeals = plannedMeals
    .filter((plannedMeal) => plannedMeal.status === "planned")
    .sort((left, right) => mealTypeRank(left.meal_type) - mealTypeRank(right.meal_type));

  return (
    <section className="panel today-plan-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Meal plan</p>
          <h2>Planned today</h2>
        </div>
        <StatusPill label={`${actionableMeals.length} ready`} tone={actionableMeals.length ? "accent" : "neutral"} icon={<CalendarDays size={14} />} />
      </div>
      {actionableMeals.length ? (
        <div className="today-plan-list">
          {actionableMeals.map((plannedMeal) => (
            <article className="today-plan-row" key={plannedMeal.id}>
              <div>
                <span>{labelMealType(plannedMeal.meal_type)} · {round(plannedMeal.calories)} kcal</span>
                <strong>{plannedMeal.title}</strong>
                {plannedMeal.notes ? <small>{plannedMeal.notes}</small> : null}
              </div>
              <button className="secondary-button compact-button" type="button" onClick={() => void onLogPlannedMeal(plannedMeal)}>
                <Utensils size={15} />
                Log
              </button>
            </article>
          ))}
        </div>
      ) : (
        <div className="today-empty-action">
          <p className="empty-state">No meals planned for today.</p>
          <button className="secondary-button compact-button" type="button" onClick={onPlanNavigate}>
            <Plus size={15} />
            Plan meals
          </button>
        </div>
      )}
    </section>
  );
}

function TodayLeftoversPanel({
  referenceDate,
  leftovers,
  onLogLeftover,
  onRecipeNavigate
}: {
  referenceDate: string;
  leftovers: RecipeLeftover[];
  onLogLeftover: (leftover: RecipeLeftover, mealType: string, servings: number) => Promise<void>;
  onRecipeNavigate: () => void;
}) {
  const readyLeftovers = sortLeftoversForToday(leftovers, referenceDate).slice(0, 4);

  return (
    <section className="panel today-leftovers-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Leftovers</p>
          <h2>Ready meals</h2>
        </div>
        <StatusPill label={`${readyLeftovers.length} available`} tone={readyLeftovers.length ? "good" : "neutral"} icon={<PackageCheck size={14} />} />
      </div>
      {readyLeftovers.length ? (
        <div className="today-plan-list">
          {readyLeftovers.map((leftover) => {
            const selectedServings = Math.min(1, leftover.remaining_servings);
            return (
              <article className="today-plan-row" key={leftover.id}>
                <div>
                  <span>{labelStorageLocation(leftover.storage_location)} · {formatServings(leftover.remaining_servings)} left</span>
                  <strong>{leftover.title}</strong>
                  <small>{round(leftover.calories_per_serving)} kcal / serving · {formatLeftoverStatus(leftover, referenceDate)}</small>
                </div>
                <button
                  className="secondary-button compact-button"
                  type="button"
                  onClick={() => void onLogLeftover(leftover, defaultMealType(), selectedServings)}
                >
                  <Utensils size={15} />
                  Log 1
                </button>
              </article>
            );
          })}
        </div>
      ) : (
        <div className="today-empty-action">
          <p className="empty-state">Saved leftovers will appear here for quick logging.</p>
          <button className="secondary-button compact-button" type="button" onClick={onRecipeNavigate}>
            <Utensils size={15} />
            Recipes
          </button>
        </div>
      )}
    </section>
  );
}

function logAgainCandidates(foods: Food[]) {
  const favorites = foods.filter((food) => food.is_favorite);
  const recent = foods.filter((food) => !food.is_favorite);
  return [...favorites, ...recent].slice(0, 4);
}

function sortLeftoversForToday(leftovers: RecipeLeftover[], referenceDate: string) {
  return leftovers
    .filter((leftover) => leftover.status === "active" && leftover.remaining_servings > 0)
    .sort((left, right) => {
      const leftDays = left.expires_on ? daysUntil(left.expires_on, referenceDate) : Number.MAX_SAFE_INTEGER;
      const rightDays = right.expires_on ? daysUntil(right.expires_on, referenceDate) : Number.MAX_SAFE_INTEGER;
      return leftDays - rightDays || left.title.localeCompare(right.title);
    });
}

function formatLeftoverStatus(leftover: RecipeLeftover, referenceDate: string) {
  if (!leftover.expires_on) {
    return leftover.storage_location === "freezer" ? "frozen" : "no use-by date";
  }
  const days = daysUntil(leftover.expires_on, referenceDate);
  if (days < 0) {
    return "past use-by";
  }
  if (days === 0) {
    return "use today";
  }
  if (leftover.storage_location === "freezer") {
    return "frozen";
  }
  return `${days}d left`;
}

function daysUntil(date: string, referenceDate: string) {
  const start = new Date(`${referenceDate}T12:00:00`);
  const end = new Date(`${date}T12:00:00`);
  return Math.round((end.getTime() - start.getTime()) / 86_400_000);
}

function mealTypeRank(mealType: string) {
  const order = ["breakfast", "lunch", "dinner", "snack"];
  const index = order.indexOf(mealType);
  return index === -1 ? order.length : index;
}

function labelMealType(mealType: string) {
  return mealType.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function labelStorageLocation(storageLocation: string) {
  return storageLocation.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function formatServings(value: number): string {
  const rounded = Math.round(value * 100) / 100;
  return `${rounded} ${rounded === 1 ? "serving" : "servings"}`;
}

function defaultMealType() {
  const hour = new Date().getHours();
  if (hour < 10) {
    return "breakfast";
  }
  if (hour < 14) {
    return "lunch";
  }
  if (hour < 21) {
    return "dinner";
  }
  return "snack";
}
