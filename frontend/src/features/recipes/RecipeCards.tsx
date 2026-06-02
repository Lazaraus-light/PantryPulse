import { CheckCircle2, Pencil, Save, ShoppingCart, Trash2, Utensils, X } from "lucide-react";
import { useState } from "react";
import { StatusPill } from "../../components/ui";
import type { Food, Household, Recipe, RecipeSuggestion, ShoppingList } from "../../types";
import { RecipeDraftFields } from "./RecipeDraftFields";
import type { RecipeDraft } from "./recipeTypes";
import { formatKcal, formatPerServingKcal, formatScore, formatServings } from "./recipeUtils";

export function RecipeSuggestionCard({
  suggestion,
  shoppingLists,
  onAddMissing,
  onLog
}: {
  suggestion: RecipeSuggestion;
  shoppingLists: ShoppingList[];
  onAddMissing: (recipe: Recipe, shoppingListId: string, servingMultiplier: number) => Promise<void>;
  onLog: (recipe: Recipe, mealType: string, servingMultiplier: number) => Promise<void>;
}) {
  const [mealType, setMealType] = useState("dinner");
  const [shoppingListId, setShoppingListId] = useState("");
  const recipe = suggestion.recipe;
  const ready = suggestion.missing_ingredients.length === 0;
  const servingMultiplier = Math.max(0.1, suggestion.suggested_serving_multiplier);

  return (
    <article className={`recipe-card recipe-suggestion-card ${ready ? "ready" : ""}`}>
      <div className="recipe-card-heading">
        <div>
          <h3>{recipe.name}</h3>
          <span>
            {formatServings(servingMultiplier)} suggested{" \u00b7 "}{formatKcal(recipe.calories_per_serving * servingMultiplier)} selected
          </span>
        </div>
        <StatusPill
          label={ready ? "ready now" : `${suggestion.missing_ingredients.length} to buy`}
          tone={ready ? "good" : "warn"}
          icon={ready ? <CheckCircle2 size={14} /> : undefined}
        />
      </div>

      <RecipeNutritionStrip recipe={recipe} servingMultiplier={servingMultiplier} />

      <div className="suggestion-metrics">
        <span>Overall <strong>{formatScore(suggestion.total_score)}%</strong></span>
        <span>Pantry <strong>{formatScore(suggestion.pantry_score)}%</strong></span>
        <span>Goal <strong>{formatScore(suggestion.goal_score)}%</strong></span>
      </div>

      <ul className="suggestion-reasons">
        {suggestion.reasons.map((reason) => (
          <li key={`${recipe.id}-${reason}`}>{reason}</li>
        ))}
      </ul>

      {suggestion.missing_ingredients.length ? (
        <div className="recipe-ingredients">
          {suggestion.missing_ingredients.slice(0, 6).map((ingredient) => (
            <span key={`${recipe.id}-${ingredient.name}`}>
              {ingredient.name}
              {ingredient.quantity ? ` / ${ingredient.quantity}${ingredient.quantity_unit ? ` ${ingredient.quantity_unit}` : ""}` : ""}
            </span>
          ))}
        </div>
      ) : null}

      <div className="recipe-actions">
        <label>
          Meal
          <select value={mealType} onChange={(event) => setMealType(event.target.value)}>
            <option value="breakfast">Breakfast</option>
            <option value="lunch">Lunch</option>
            <option value="dinner">Dinner</option>
            <option value="snack">Snack</option>
          </select>
        </label>
        <button className="secondary-button compact-button" onClick={() => void onLog(recipe, mealType, servingMultiplier)} type="button">
          <Utensils size={15} />
          Log suggested
        </button>
      </div>

      <div className="recipe-actions">
        <label>
          Shopping list
          <select value={shoppingListId} onChange={(event) => setShoppingListId(event.target.value)} disabled={ready}>
            <option value="">New list</option>
            {shoppingLists.map((list) => (
              <option value={list.id} key={list.id}>{list.name}</option>
            ))}
          </select>
        </label>
        <button
          className="secondary-button compact-button"
          disabled={ready}
          onClick={() => void onAddMissing(recipe, shoppingListId, servingMultiplier)}
          type="button"
        >
          <ShoppingCart size={15} />
          Add to shopping
        </button>
      </div>
    </article>
  );
}

export function RecipeCard({
  editingDraft,
  foods,
  households,
  recipe,
  shoppingLists,
  onAddMissing,
  onDelete,
  onEdit,
  onEditCancel,
  onEditChange,
  onEditSave,
  onSaveLeftover,
  onLog
}: {
  editingDraft: RecipeDraft | null;
  foods: Food[];
  households: Household[];
  recipe: Recipe;
  shoppingLists: ShoppingList[];
  onAddMissing: (recipe: Recipe, shoppingListId: string, servingMultiplier: number) => Promise<void>;
  onDelete: () => void;
  onEdit: () => void;
  onEditCancel: () => void;
  onEditChange: (draft: RecipeDraft) => void;
  onEditSave: () => void;
  onSaveLeftover: (recipe: Recipe, servings: number, storageLocation: string, notes?: string) => void;
  onLog: (recipe: Recipe, mealType: string, servingMultiplier: number) => Promise<void>;
}) {
  const [mealType, setMealType] = useState("dinner");
  const [servings, setServings] = useState(1);
  const [leftoverStorage, setLeftoverStorage] = useState("fridge");
  const [shoppingListId, setShoppingListId] = useState("");
  const ready = recipe.pantry_match.all_ingredients_available;

  if (editingDraft) {
    return (
      <article className="recipe-card recipe-editor-card">
        <div className="recipe-card-heading">
          <div>
            <h3>Edit recipe</h3>
            <span>{recipe.name}</span>
          </div>
          <StatusPill label="editing" tone="accent" />
        </div>
        <div className="form-grid">
          <RecipeDraftFields
            draft={editingDraft}
            foods={foods}
            households={households}
            onChange={onEditChange}
          />
          <div className="recipe-actions single-action">
            <button className="primary-button compact-button" onClick={onEditSave} type="button">
              <Save size={15} />
              Save changes
            </button>
            <button className="secondary-button compact-button" onClick={onEditCancel} type="button">
              <X size={15} />
              Cancel
            </button>
          </div>
        </div>
      </article>
    );
  }

  return (
    <article className={`recipe-card ${ready ? "ready" : ""}`}>
      <div className="recipe-card-heading">
        <div>
          <h3>{recipe.name}</h3>
          <span>{formatServings(recipe.servings)} recipe yield</span>
        </div>
        <StatusPill
          label={ready ? "pantry ready" : `${recipe.pantry_match.missing_count} missing`}
          tone={ready ? "good" : "warn"}
          icon={ready ? <CheckCircle2 size={14} /> : undefined}
        />
      </div>
      {recipe.description ? <p>{recipe.description}</p> : null}

      <RecipeNutritionStrip recipe={recipe} servingMultiplier={Math.max(servings, 0.1)} />

      <div className="recipe-ingredients">
        {recipe.ingredients.map((ingredient) => (
          <span className={ingredient.has_enough_pantry ? "available" : ""} key={`${recipe.id}-${ingredient.name}`}>
            {ingredient.name}
            {ingredient.quantity ? ` / ${ingredient.quantity}${ingredient.quantity_unit ? ` ${ingredient.quantity_unit}` : ""}` : ""}
          </span>
        ))}
      </div>

      <div className="recipe-actions">
        <label>
          Meal
          <select value={mealType} onChange={(event) => setMealType(event.target.value)}>
            <option value="breakfast">Breakfast</option>
            <option value="lunch">Lunch</option>
            <option value="dinner">Dinner</option>
            <option value="snack">Snack</option>
          </select>
        </label>
        <label>
          Servings
          <input type="number" min={0.1} step={0.1} value={servings} onChange={(event) => setServings(Number(event.target.value))} />
        </label>
        <span className="recipe-serving-estimate">{formatKcal(recipe.calories_per_serving * Math.max(servings, 0.1))} selected</span>
        <button className="secondary-button compact-button" onClick={() => void onLog(recipe, mealType, servings)} type="button">
          <Utensils size={15} />
          Log
        </button>
        <label>
          Leftover storage
          <select value={leftoverStorage} onChange={(event) => setLeftoverStorage(event.target.value)}>
            <option value="fridge">Fridge</option>
            <option value="freezer">Freezer</option>
            <option value="pantry">Pantry</option>
            <option value="other">Other</option>
          </select>
        </label>
        <button className="secondary-button compact-button" onClick={() => onSaveLeftover(recipe, Math.max(servings, 0.1), leftoverStorage)} type="button">
          <Save size={15} />
          Save leftover
        </button>
      </div>

      <div className="recipe-actions">
        <label>
          Shopping list
          <select value={shoppingListId} onChange={(event) => setShoppingListId(event.target.value)}>
            <option value="">New list</option>
            {shoppingLists.map((list) => (
              <option value={list.id} key={list.id}>{list.name}</option>
            ))}
          </select>
        </label>
        <button className="secondary-button compact-button" onClick={() => void onAddMissing(recipe, shoppingListId, Math.max(servings, 0.1))} type="button">
          <ShoppingCart size={15} />
          Add to shopping
        </button>
        <button className="icon-button" onClick={onEdit} type="button" aria-label={`Edit ${recipe.name}`}>
          <Pencil size={17} />
        </button>
        <button className="icon-button danger" onClick={onDelete} type="button" aria-label={`Delete ${recipe.name}`}>
          <Trash2 size={17} />
        </button>
      </div>
    </article>
  );
}

function RecipeNutritionStrip({ recipe, servingMultiplier }: { recipe: Recipe; servingMultiplier: number }) {
  return (
    <div className="recipe-nutrition-strip">
      <span>{formatPerServingKcal(recipe.calories_per_serving)}</span>
      <span>{formatKcal(recipe.calories_per_serving * servingMultiplier)} selected</span>
      <span>{Math.round(recipe.protein_g * 10) / 10}g protein / serving</span>
    </div>
  );
}
