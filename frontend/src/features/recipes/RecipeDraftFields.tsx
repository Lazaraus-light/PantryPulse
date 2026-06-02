import { Plus, Trash2 } from "lucide-react";
import type { Food, Household } from "../../types";
import { emptyIngredient, type IngredientDraft, type RecipeDraft } from "./recipeTypes";
import { removeIngredientDraft, updateIngredientDraft } from "./recipeUtils";

export function RecipeDraftFields({
  draft,
  foods,
  households,
  onChange,
  showIdentity = true
}: {
  draft: RecipeDraft;
  foods: Food[];
  households: Household[];
  onChange: (draft: RecipeDraft) => void;
  showIdentity?: boolean;
}) {
  return (
    <>
      {showIdentity ? (
        <>
          <label>
            Name
            <input value={draft.name} onChange={(event) => onChange({ ...draft, name: event.target.value })} />
          </label>
          <label>
            Description
            <textarea rows={2} value={draft.description} onChange={(event) => onChange({ ...draft, description: event.target.value })} />
          </label>
        </>
      ) : null}

      <div className="number-grid">
        <label>
          Servings
          <input type="number" min={0.1} step={0.1} value={draft.servings} onChange={(event) => onChange({ ...draft, servings: Number(event.target.value) })} />
        </label>
        <label>
          Calories
          <input type="number" min={0} value={draft.calories_per_serving} onChange={(event) => onChange({ ...draft, calories_per_serving: Number(event.target.value) })} />
        </label>
        <label>
          Protein
          <input type="number" min={0} value={draft.protein_g} onChange={(event) => onChange({ ...draft, protein_g: Number(event.target.value) })} />
        </label>
        <label>
          Carbs
          <input type="number" min={0} value={draft.carbs_g} onChange={(event) => onChange({ ...draft, carbs_g: Number(event.target.value) })} />
        </label>
      </div>
      <div className="number-grid">
        <label>
          Fat
          <input type="number" min={0} value={draft.fat_g} onChange={(event) => onChange({ ...draft, fat_g: Number(event.target.value) })} />
        </label>
        <label>
          Fiber
          <input type="number" min={0} value={draft.fiber_g} onChange={(event) => onChange({ ...draft, fiber_g: Number(event.target.value) })} />
        </label>
        <label>
          Visibility
          <select value={draft.visibility} onChange={(event) => onChange({ ...draft, visibility: event.target.value as RecipeDraft["visibility"] })}>
            <option value="private">Private</option>
            <option value="household">Household</option>
          </select>
        </label>
        <label>
          Household
          <select
            value={draft.household_id}
            onChange={(event) => onChange({ ...draft, household_id: event.target.value })}
            disabled={draft.visibility !== "household"}
          >
            <option value="">Select household</option>
            {households.map((household) => (
              <option value={household.id} key={household.id}>{household.name}</option>
            ))}
          </select>
        </label>
      </div>

      <div className="recipe-ingredient-list">
        {draft.ingredients.map((ingredient, index) => (
          <RecipeIngredientDraftRow
            foods={foods}
            ingredient={ingredient}
            key={index}
            onChange={(nextIngredient) => onChange(updateIngredientDraft(draft, index, nextIngredient))}
            onRemove={() => onChange(removeIngredientDraft(draft, index))}
          />
        ))}
      </div>
      <button
        className="secondary-button"
        onClick={() => onChange({ ...draft, ingredients: [...draft.ingredients, { ...emptyIngredient }] })}
        type="button"
      >
        <Plus size={18} />
        Add ingredient
      </button>

      <label>
        Instructions
        <textarea rows={4} value={draft.instructions} onChange={(event) => onChange({ ...draft, instructions: event.target.value })} />
      </label>
    </>
  );
}

function RecipeIngredientDraftRow({
  foods,
  ingredient,
  onChange,
  onRemove
}: {
  foods: Food[];
  ingredient: IngredientDraft;
  onChange: (ingredient: IngredientDraft) => void;
  onRemove: () => void;
}) {
  return (
    <article className="recipe-ingredient-row">
      <label>
        Food
        <select
          value={ingredient.food_id}
          onChange={(event) => {
            const food = foods.find((entry) => entry.id === event.target.value);
            onChange({
              ...ingredient,
              food_id: event.target.value,
              name: food?.name ?? ingredient.name,
              quantity_unit: food?.serving_size_unit ?? ingredient.quantity_unit
            });
          }}
        >
          <option value="">Manual</option>
          {foods.map((food) => (
            <option value={food.id} key={food.id}>{food.name}</option>
          ))}
        </select>
      </label>
      <label>
        Ingredient
        <input value={ingredient.name} onChange={(event) => onChange({ ...ingredient, name: event.target.value })} />
      </label>
      <label>
        Qty
        <input type="number" min={0} step={0.1} value={ingredient.quantity} onChange={(event) => onChange({ ...ingredient, quantity: event.target.value })} />
      </label>
      <label>
        Unit
        <input value={ingredient.quantity_unit} onChange={(event) => onChange({ ...ingredient, quantity_unit: event.target.value })} />
      </label>
      <button className="icon-button danger" onClick={onRemove} type="button" aria-label={`Remove ${ingredient.name || "ingredient"}`}>
        <Trash2 size={17} />
      </button>
    </article>
  );
}
