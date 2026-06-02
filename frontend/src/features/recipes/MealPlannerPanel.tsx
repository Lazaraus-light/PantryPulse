import { ArrowRight, CalendarDays, ChevronLeft, ChevronRight, Copy, Pencil, Plus, Save, ShoppingCart, SkipForward, Trash2, Utensils, X } from "lucide-react";
import { useEffect, useState } from "react";
import { StatusPill } from "../../components/ui";
import type { Food, PlannedMeal, Recipe, ShoppingList } from "../../types";
import type { PlannedMealTotals, PlannerDraft } from "./recipeTypes";
import { datesForRange, formatKcal, formatShortDate, formatWeekday, groupPlannedMealsByDate, labelMealType, shiftIsoDate } from "./recipeUtils";

export function MealPlannerPanel({
  foods,
  plannedMeals,
  plannerDraft,
  recipes,
  shoppingListId,
  shoppingLists,
  totals,
  weekEnd,
  weekStart,
  onAdd,
  onDelete,
  onGenerateShopping,
  onLog,
  onMoveNext,
  onPlannerDraftChange,
  onRepeatTomorrow,
  onSaveLeftover,
  onShoppingListChange,
  onSkip,
  onUpdate,
  onWeekStartChange
}: {
  foods: Food[];
  plannedMeals: PlannedMeal[];
  plannerDraft: PlannerDraft;
  recipes: Recipe[];
  shoppingListId: string;
  shoppingLists: ShoppingList[];
  totals: PlannedMealTotals;
  weekEnd: string;
  weekStart: string;
  onAdd: () => void;
  onDelete: (plannedMeal: PlannedMeal) => void;
  onGenerateShopping: () => void;
  onLog: (plannedMeal: PlannedMeal) => void;
  onMoveNext: (plannedMeal: PlannedMeal) => void;
  onPlannerDraftChange: (draft: PlannerDraft) => void;
  onRepeatTomorrow: (plannedMeal: PlannedMeal) => void;
  onSaveLeftover: (plannedMeal: PlannedMeal) => void;
  onShoppingListChange: (listId: string) => void;
  onSkip: (plannedMeal: PlannedMeal) => void;
  onUpdate: (plannedMeal: PlannedMeal, payload: Record<string, unknown>) => void;
  onWeekStartChange: (date: string) => void;
}) {
  const sourceOptions = plannerDraft.source === "recipe"
    ? recipes.map((recipe) => ({ id: recipe.id, label: recipe.name }))
    : foods.map((food) => ({ id: food.id, label: food.name }));
  const weekDays = datesForRange(weekStart, 7);
  const plannedByDate = groupPlannedMealsByDate(plannedMeals);

  return (
    <section className="panel meal-planner-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Meal planning</p>
          <h2>Week plan</h2>
        </div>
        <StatusPill label={`${plannedMeals.length} planned`} tone={plannedMeals.length ? "accent" : "neutral"} icon={<CalendarDays size={14} />} />
      </div>

      <div className="planner-toolbar">
        <button className="icon-button" type="button" onClick={() => onWeekStartChange(shiftIsoDate(weekStart, -7))} aria-label="Previous week">
          <ChevronLeft size={18} />
        </button>
        <strong>{formatShortDate(weekStart)} - {formatShortDate(weekEnd)}</strong>
        <button className="icon-button" type="button" onClick={() => onWeekStartChange(shiftIsoDate(weekStart, 7))} aria-label="Next week">
          <ChevronRight size={18} />
        </button>
      </div>

      <div className="planner-summary">
        <StatusPill label={`${formatKcal(totals.calories)} planned`} tone="neutral" />
        <StatusPill label={`${Math.round(totals.protein_g)}g protein`} tone="neutral" />
        <StatusPill label={`${totals.recipeCount} recipe${totals.recipeCount === 1 ? "" : "s"}`} tone={totals.recipeCount ? "accent" : "neutral"} />
      </div>

      <div className="planner-create-row">
        <label>
          Date
          <input type="date" value={plannerDraft.planned_date} onChange={(event) => onPlannerDraftChange({ ...plannerDraft, planned_date: event.target.value })} />
        </label>
        <label>
          Meal
          <select value={plannerDraft.meal_type} onChange={(event) => onPlannerDraftChange({ ...plannerDraft, meal_type: event.target.value })}>
            <option value="breakfast">Breakfast</option>
            <option value="lunch">Lunch</option>
            <option value="dinner">Dinner</option>
            <option value="snack">Snack</option>
          </select>
        </label>
        <label>
          Type
          <select value={plannerDraft.source} onChange={(event) => onPlannerDraftChange({ ...plannerDraft, source: event.target.value as PlannerDraft["source"], source_id: "" })}>
            <option value="recipe">Recipe</option>
            <option value="food">Food</option>
          </select>
        </label>
        <label>
          Item
          <select value={plannerDraft.source_id} onChange={(event) => onPlannerDraftChange({ ...plannerDraft, source_id: event.target.value })}>
            <option value="">Select {plannerDraft.source}</option>
            {sourceOptions.map((option) => (
              <option value={option.id} key={option.id}>{option.label}</option>
            ))}
          </select>
        </label>
        <label>
          Servings
          <input type="number" min={0.1} step={0.1} value={plannerDraft.serving_multiplier} onChange={(event) => onPlannerDraftChange({ ...plannerDraft, serving_multiplier: Number(event.target.value) })} />
        </label>
        <label>
          Days
          <input type="number" min={1} max={7} step={1} value={plannerDraft.repeat_count} onChange={(event) => onPlannerDraftChange({ ...plannerDraft, repeat_count: Number(event.target.value) })} />
        </label>
        <label>
          Notes
          <input value={plannerDraft.notes} onChange={(event) => onPlannerDraftChange({ ...plannerDraft, notes: event.target.value })} />
        </label>
        <button className="primary-button compact-button" type="button" disabled={!plannerDraft.source_id} onClick={onAdd}>
          <Plus size={15} />
          Plan
        </button>
      </div>

      <div className="planner-week-grid">
        {weekDays.map((date) => {
          const dayMeals = plannedByDate.get(date) ?? [];
          return (
            <article className="planner-day" key={date}>
              <div className="planner-day-heading">
                <strong>{formatWeekday(date)}</strong>
                <span>{formatShortDate(date)}</span>
              </div>
              {dayMeals.length ? (
                <div className="planner-meal-list">
                  {dayMeals.map((plannedMeal) => (
                    <PlannedMealRow
                      key={plannedMeal.id}
                      plannedMeal={plannedMeal}
                      onDelete={() => onDelete(plannedMeal)}
                      onLog={() => onLog(plannedMeal)}
                      onMoveNext={() => onMoveNext(plannedMeal)}
                      onRepeatTomorrow={() => onRepeatTomorrow(plannedMeal)}
                      onSaveLeftover={() => onSaveLeftover(plannedMeal)}
                      onSkip={() => onSkip(plannedMeal)}
                      onUpdate={(payload) => onUpdate(plannedMeal, payload)}
                    />
                  ))}
                </div>
              ) : (
                <p className="empty-state">No planned meals.</p>
              )}
            </article>
          );
        })}
      </div>

      <div className="planner-shopping-row">
        <label>
          Shopping list
          <select value={shoppingListId} onChange={(event) => onShoppingListChange(event.target.value)} disabled={totals.recipeCount === 0}>
            <option value="">New list</option>
            {shoppingLists.map((list) => (
              <option value={list.id} key={list.id}>{list.name}</option>
            ))}
          </select>
        </label>
        <button className="secondary-button compact-button" type="button" disabled={totals.recipeCount === 0} onClick={onGenerateShopping}>
          <ShoppingCart size={15} />
          Generate shopping
        </button>
      </div>
    </section>
  );
}

function PlannedMealRow({
  plannedMeal,
  onDelete,
  onLog,
  onMoveNext,
  onRepeatTomorrow,
  onSaveLeftover,
  onSkip,
  onUpdate
}: {
  plannedMeal: PlannedMeal;
  onDelete: () => void;
  onLog: () => void;
  onMoveNext: () => void;
  onRepeatTomorrow: () => void;
  onSaveLeftover: () => void;
  onSkip: () => void;
  onUpdate: (payload: Record<string, unknown>) => Promise<void> | void;
}) {
  const planned = plannedMeal.status === "planned";
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState({
    planned_date: plannedMeal.planned_date,
    meal_type: plannedMeal.meal_type,
    serving_multiplier: plannedMeal.serving_multiplier,
    notes: plannedMeal.notes ?? ""
  });

  useEffect(() => {
    setDraft({
      planned_date: plannedMeal.planned_date,
      meal_type: plannedMeal.meal_type,
      serving_multiplier: plannedMeal.serving_multiplier,
      notes: plannedMeal.notes ?? ""
    });
  }, [plannedMeal.id, plannedMeal.meal_type, plannedMeal.notes, plannedMeal.planned_date, plannedMeal.serving_multiplier]);

  async function saveDraft() {
    await onUpdate({
      planned_date: draft.planned_date,
      meal_type: draft.meal_type,
      serving_multiplier: Math.max(0.1, draft.serving_multiplier),
      notes: draft.notes || null
    });
    setEditing(false);
  }

  return (
    <article className={`planned-meal-row ${plannedMeal.status}`}>
      <div className="planned-meal-details">
        <span>{labelMealType(plannedMeal.meal_type)}{" \u00b7 "}{formatKcal(plannedMeal.calories)}</span>
        <strong>{plannedMeal.title}</strong>
        {plannedMeal.notes ? <small>{plannedMeal.notes}</small> : null}
      </div>
      <StatusPill label={plannedMeal.status} tone={plannedMeal.status === "planned" ? "accent" : "neutral"} />
      <div className="planned-meal-actions">
        <button className="secondary-button compact-button" type="button" onClick={onRepeatTomorrow}>
          <Copy size={15} />
          Repeat
        </button>
        <button className="secondary-button compact-button" type="button" disabled={!planned} onClick={onMoveNext}>
          <ArrowRight size={15} />
          Move
        </button>
        <button className="secondary-button compact-button" type="button" disabled={!planned} onClick={() => setEditing((current) => !current)}>
          <Pencil size={15} />
          Edit
        </button>
        <button className="secondary-button compact-button" type="button" disabled={!planned} onClick={onLog}>
          <Utensils size={15} />
          Log
        </button>
        <button className="secondary-button compact-button" type="button" disabled={!planned || !plannedMeal.recipe_id} onClick={onSaveLeftover}>
          <Save size={15} />
          Leftover
        </button>
        <button className="secondary-button compact-button" type="button" disabled={!planned} onClick={onSkip}>
          <SkipForward size={15} />
          Skip
        </button>
        <button className="icon-button danger" type="button" onClick={onDelete} aria-label={`Remove ${plannedMeal.title}`}>
          <Trash2 size={17} />
        </button>
      </div>
      {editing ? (
        <div className="planned-meal-edit-row">
          <label>
            Date
            <input type="date" value={draft.planned_date} onChange={(event) => setDraft({ ...draft, planned_date: event.target.value })} />
          </label>
          <label>
            Meal
            <select value={draft.meal_type} onChange={(event) => setDraft({ ...draft, meal_type: event.target.value })}>
              <option value="breakfast">Breakfast</option>
              <option value="lunch">Lunch</option>
              <option value="dinner">Dinner</option>
              <option value="snack">Snack</option>
            </select>
          </label>
          <label>
            Servings
            <input type="number" min={0.1} step={0.1} value={draft.serving_multiplier} onChange={(event) => setDraft({ ...draft, serving_multiplier: Number(event.target.value) })} />
          </label>
          <label>
            Notes
            <input value={draft.notes} onChange={(event) => setDraft({ ...draft, notes: event.target.value })} />
          </label>
          <button className="primary-button compact-button" type="button" onClick={() => void saveDraft()}>
            <Save size={15} />
            Save
          </button>
          <button className="secondary-button compact-button" type="button" onClick={() => setEditing(false)}>
            <X size={15} />
            Cancel
          </button>
        </div>
      ) : null}
    </article>
  );
}
