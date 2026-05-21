import { BookOpen, CheckCircle2, Download, Pencil, Plus, Save, Search, ShoppingCart, Sparkles, Trash2, Utensils, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { ExternalRecipeDetail, ExternalRecipeProvider, ExternalRecipeSummary, Food, Household, Recipe, RecipeSuggestion, ShoppingList } from "../../types";
import { confirmAction } from "../../utils/confirm";

type IngredientDraft = {
  food_id: string;
  name: string;
  quantity: string;
  quantity_unit: string;
  notes: string;
};

type RecipeDraft = {
  name: string;
  description: string;
  servings: number;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  visibility: "private" | "household";
  household_id: string;
  instructions: string;
  ingredients: IngredientDraft[];
};

const emptyIngredient: IngredientDraft = {
  food_id: "",
  name: "",
  quantity: "",
  quantity_unit: "",
  notes: ""
};

const emptyRecipeDraft: RecipeDraft = {
  name: "",
  description: "",
  servings: 4,
  calories_per_serving: 0,
  protein_g: 0,
  carbs_g: 0,
  fat_g: 0,
  fiber_g: 0,
  visibility: "private",
  household_id: "",
  instructions: "",
  ingredients: [{ ...emptyIngredient }]
};

export function RecipesView({
  foods,
  households,
  token,
  onChanged,
  onError
}: {
  foods: Food[];
  households: Household[];
  token: string;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [recipes, setRecipes] = useState<Recipe[]>([]);
  const [suggestions, setSuggestions] = useState<RecipeSuggestion[]>([]);
  const [shoppingLists, setShoppingLists] = useState<ShoppingList[]>([]);
  const [externalProviders, setExternalProviders] = useState<ExternalRecipeProvider[]>([]);
  const [externalResults, setExternalResults] = useState<ExternalRecipeSummary[]>([]);
  const [externalDetail, setExternalDetail] = useState<ExternalRecipeDetail | null>(null);
  const [importDraft, setImportDraft] = useState<RecipeDraft | null>(null);
  const [externalQuery, setExternalQuery] = useState("");
  const [externalProvider, setExternalProvider] = useState("themealdb");
  const [recipeQuery, setRecipeQuery] = useState("");
  const [recipeFilter, setRecipeFilter] = useState("all");
  const [draft, setDraft] = useState<RecipeDraft>(emptyRecipeDraft);
  const [editingRecipeId, setEditingRecipeId] = useState<string | null>(null);
  const [editingDraft, setEditingDraft] = useState<RecipeDraft | null>(null);
  const [loading, setLoading] = useState(false);
  const [externalLoading, setExternalLoading] = useState(false);

  const pantryReady = useMemo(
    () => recipes.filter((recipe) => recipe.pantry_match.all_ingredients_available),
    [recipes]
  );
  const filteredRecipes = useMemo(
    () => recipes.filter((recipe) => {
      const term = recipeQuery.trim().toLowerCase();
      const matchesSearch = !term || [
        recipe.name,
        recipe.description ?? "",
        ...recipe.ingredients.map((ingredient) => ingredient.name)
      ].some((value) => value.toLowerCase().includes(term));
      if (!matchesSearch) {
        return false;
      }
      if (recipeFilter === "ready") {
        return recipe.pantry_match.all_ingredients_available;
      }
      if (recipeFilter === "missing") {
        return !recipe.pantry_match.all_ingredients_available;
      }
      return true;
    }),
    [recipeFilter, recipeQuery, recipes]
  );

  useEffect(() => {
    void loadRecipes();
  }, [token]);

  async function loadRecipes() {
    setLoading(true);
    try {
      const [nextRecipes, nextSuggestions, nextLists, nextProviders] = await Promise.all([
        api.recipes(token),
        api.recipeSuggestions(token),
        api.shoppingLists(token),
        api.externalRecipeProviders(token)
      ]);
      setRecipes(nextRecipes);
      setSuggestions(nextSuggestions);
      setShoppingLists(nextLists);
      setExternalProviders(nextProviders);
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function createRecipe() {
    try {
      await api.createRecipe(token, recipeDraftPayload(draft));
      setDraft(emptyRecipeDraft);
      await loadRecipes();
      await onChanged("Recipe created.");
    } catch (error) {
      onError(error);
    }
  }

  async function updateRecipe() {
    if (!editingRecipeId || !editingDraft) {
      return;
    }
    try {
      await api.updateRecipe(token, editingRecipeId, recipeDraftPayload(editingDraft));
      setEditingRecipeId(null);
      setEditingDraft(null);
      await loadRecipes();
      await onChanged("Recipe updated.");
    } catch (error) {
      onError(error);
    }
  }

  function startEditingRecipe(recipe: Recipe) {
    setEditingRecipeId(recipe.id);
    setEditingDraft(recipeToDraft(recipe));
  }

  function cancelEditingRecipe() {
    setEditingRecipeId(null);
    setEditingDraft(null);
  }

  async function deleteRecipe(recipeId: string) {
    if (!confirmAction("Delete this recipe?")) {
      return;
    }
    try {
      await api.deleteRecipe(token, recipeId);
      await loadRecipes();
      await onChanged("Recipe removed.");
    } catch (error) {
      onError(error);
    }
  }

  async function logRecipe(recipe: Recipe, mealType: string, servingMultiplier: number) {
    try {
      await api.logRecipeMeal(token, recipe.id, {
        meal_type: mealType,
        serving_multiplier: servingMultiplier,
        pull_from_pantry: true
      });
      await loadRecipes();
      await onChanged("Recipe logged and pantry updated.");
    } catch (error) {
      onError(error);
    }
  }

  async function addMissing(recipe: Recipe, shoppingListId: string, servingMultiplier: number) {
    try {
      const response = await api.addMissingRecipeIngredientsToShoppingList(token, recipe.id, {
        shopping_list_id: shoppingListId || null,
        serving_multiplier: servingMultiplier
      });
      const nextLists = await api.shoppingLists(token);
      setShoppingLists(nextLists);
      await onChanged(
        response.added_items.length
          ? "Missing ingredients added to shopping."
          : "Recipe ingredients are already covered."
      );
    } catch (error) {
      onError(error);
    }
  }

  async function searchExternalRecipes() {
    if (!externalQuery.trim()) {
      return;
    }
    setExternalLoading(true);
    try {
      setExternalResults(await api.searchExternalRecipes(token, externalProvider, externalQuery));
      setExternalDetail(null);
      setImportDraft(null);
    } catch (error) {
      onError(error);
    } finally {
      setExternalLoading(false);
    }
  }

  async function reviewExternalRecipe(summary: ExternalRecipeSummary) {
    setExternalLoading(true);
    try {
      const detail = await api.externalRecipe(token, summary.provider, summary.external_id);
      setExternalDetail(detail);
      setImportDraft(externalRecipeToDraft(detail));
    } catch (error) {
      onError(error);
    } finally {
      setExternalLoading(false);
    }
  }

  async function importExternalRecipe() {
    if (!externalDetail || !importDraft) {
      return;
    }
    try {
      await api.importExternalRecipe(token, externalDetail.provider, externalDetail.external_id, {
        ...recipeDraftPayload(importDraft),
        name: undefined,
        description: undefined
      });
      setExternalDetail(null);
      setImportDraft(null);
      await loadRecipes();
      await onChanged("External recipe imported.");
    } catch (error) {
      onError(error);
    }
  }

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Recipes</h2>
          <StatusPill label={loading ? "loading" : `${recipes.length} recipes`} tone="neutral" icon={<BookOpen size={14} />} />
        </div>
        <div className="pantry-summary">
          <StatusPill label={`${pantryReady.length} pantry ready`} tone={pantryReady.length ? "good" : "neutral"} />
          <StatusPill label={`${recipes.length - pantryReady.length} missing items`} tone={recipes.length - pantryReady.length ? "warn" : "good"} />
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Recipe book</h2>
          <span>{filteredRecipes.length} shown</span>
        </div>
        <div className="recipe-filter-row">
          <label>
            Search recipes
            <input value={recipeQuery} onChange={(event) => setRecipeQuery(event.target.value)} placeholder="Name or ingredient" />
          </label>
          <label>
            Show
            <select value={recipeFilter} onChange={(event) => setRecipeFilter(event.target.value)}>
              <option value="all">All recipes</option>
              <option value="ready">Pantry ready</option>
              <option value="missing">Missing items</option>
            </select>
          </label>
        </div>
        <div className="recipe-grid">
          {recipes.length === 0 ? (
            <p className="empty-state">No recipes yet.</p>
          ) : filteredRecipes.length === 0 ? (
            <p className="empty-state">No recipes match this filter.</p>
          ) : (
            filteredRecipes.map((recipe) => (
              <RecipeCard
                key={recipe.id}
                editingDraft={editingRecipeId === recipe.id ? editingDraft : null}
                foods={foods}
                households={households}
                recipe={recipe}
                shoppingLists={shoppingLists}
                onAddMissing={addMissing}
                onDelete={() => void deleteRecipe(recipe.id)}
                onEdit={() => startEditingRecipe(recipe)}
                onEditCancel={cancelEditingRecipe}
                onEditChange={setEditingDraft}
                onEditSave={() => void updateRecipe()}
                onLog={logRecipe}
              />
            ))
          )}
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Suggestions</h2>
          <StatusPill label={`${suggestions.length} matches`} tone={suggestions.length ? "accent" : "neutral"} icon={<Sparkles size={14} />} />
        </div>
        <div className="recipe-suggestion-grid">
          {suggestions.length === 0 ? (
            <p className="empty-state">Save recipes and pantry items to see goal-aware suggestions.</p>
          ) : (
            suggestions.map((suggestion) => (
              <RecipeSuggestionCard
                key={suggestion.recipe.id}
                suggestion={suggestion}
                shoppingLists={shoppingLists}
                onAddMissing={addMissing}
                onLog={logRecipe}
              />
            ))
          )}
        </div>
      </section>

      <section className="panel recipe-tool-panel">
        <details>
          <summary>
            <span>Create recipe</span>
            <Plus size={18} />
          </summary>
          <div className="form-grid">
            <RecipeDraftFields
              draft={draft}
              foods={foods}
              households={households}
              onChange={setDraft}
            />
            <button className="primary-button" onClick={() => void createRecipe()} type="button">
              <Plus size={18} />
              Create recipe
            </button>
          </div>
        </details>
      </section>

      <section className="panel recipe-tool-panel">
        <details>
          <summary>
            <span>Import recipe</span>
            <Search size={18} />
          </summary>
          <div className="form-grid">
            <div className="recipe-actions">
              <label>
                Provider
                <select value={externalProvider} onChange={(event) => setExternalProvider(event.target.value)}>
                  {externalProviders.length === 0 ? <option value="themealdb">TheMealDB</option> : null}
                  {externalProviders.map((provider) => (
                    <option value={provider.id} key={provider.id} disabled={!provider.enabled}>
                      {provider.name} ({provider.status})
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Search
                <input value={externalQuery} onChange={(event) => setExternalQuery(event.target.value)} />
              </label>
              <button className="secondary-button compact-button" onClick={() => void searchExternalRecipes()} type="button">
                <Search size={15} />
                Search
              </button>
            </div>

            {externalLoading ? <p className="empty-state">Loading external recipes.</p> : null}
            {externalResults.length ? (
              <div className="external-recipe-results">
                {externalResults.map((result) => (
                  <button
                    className="external-recipe-result"
                    key={`${result.provider}-${result.external_id}`}
                    onClick={() => void reviewExternalRecipe(result)}
                    type="button"
                  >
                    {result.thumbnail_url ? <img src={result.thumbnail_url} alt="" /> : null}
                    <span>
                      <strong>{result.name}</strong>
                      <small>{[result.category, result.area].filter(Boolean).join(" / ") || result.provider}</small>
                    </span>
                  </button>
                ))}
              </div>
            ) : null}

            {externalDetail ? (
              <article className="external-recipe-detail">
                <div className="recipe-card-heading">
                  <div>
                    <h3>{externalDetail.name}</h3>
                    <span>{[externalDetail.category, externalDetail.area].filter(Boolean).join(" / ") || externalDetail.provider}</span>
                  </div>
                  <StatusPill label={`${externalDetail.ingredients.length} ingredients`} tone="neutral" />
                </div>
                {importDraft ? (
                  <RecipeDraftFields
                    draft={importDraft}
                    foods={foods}
                    households={households}
                    onChange={setImportDraft}
                    showIdentity={false}
                  />
                ) : null}
                <div className="recipe-actions single-action">
                  <button className="primary-button compact-button" onClick={() => void importExternalRecipe()} type="button">
                    <Download size={15} />
                    Import reviewed recipe
                  </button>
                </div>
              </article>
            ) : null}
          </div>
        </details>
      </section>
    </section>
  );
}

function RecipeDraftFields({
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

function RecipeSuggestionCard({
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
            {formatServings(servingMultiplier)} suggested · {formatKcal(recipe.calories_per_serving * servingMultiplier)} selected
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

function RecipeCard({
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
  onLog: (recipe: Recipe, mealType: string, servingMultiplier: number) => Promise<void>;
}) {
  const [mealType, setMealType] = useState("dinner");
  const [servings, setServings] = useState(1);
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

function formatServings(value: number): string {
  const rounded = Math.round(value * 100) / 100;
  return `${rounded} ${rounded === 1 ? "serving" : "servings"}`;
}

function formatKcal(value: number): string {
  return `${Math.round(value)} kcal`;
}

function formatPerServingKcal(value: number): string {
  return value > 0 ? `about ${formatKcal(value)} / serving` : "calorie estimate missing";
}

function formatScore(value: number): number {
  return Math.round(value);
}

function recipeDraftPayload(draft: RecipeDraft): Record<string, unknown> {
  return {
    name: draft.name,
    description: draft.description || null,
    servings: draft.servings,
    calories_per_serving: draft.calories_per_serving,
    protein_g: draft.protein_g,
    carbs_g: draft.carbs_g,
    fat_g: draft.fat_g,
    fiber_g: draft.fiber_g,
    visibility: draft.visibility,
    household_id: draft.visibility === "household" ? draft.household_id || null : null,
    ingredients: draft.ingredients
      .filter((ingredient) => ingredient.name.trim())
      .map((ingredient) => ({
        food_id: ingredient.food_id || null,
        name: ingredient.name,
        quantity: ingredient.quantity ? Number(ingredient.quantity) : null,
        quantity_unit: ingredient.quantity_unit || null,
        notes: ingredient.notes || null
      })),
    instructions: draft.instructions
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean)
  };
}

function recipeToDraft(recipe: Recipe): RecipeDraft {
  return {
    name: recipe.name,
    description: recipe.description ?? "",
    servings: recipe.servings,
    calories_per_serving: recipe.calories_per_serving,
    protein_g: recipe.protein_g,
    carbs_g: recipe.carbs_g,
    fat_g: recipe.fat_g,
    fiber_g: recipe.fiber_g,
    visibility: recipe.visibility === "household" ? "household" : "private",
    household_id: recipe.household_id ?? "",
    instructions: recipe.instructions.join("\n"),
    ingredients: recipe.ingredients.length
      ? recipe.ingredients.map((ingredient) => ({
          food_id: ingredient.food_id ?? "",
          name: ingredient.name,
          quantity: ingredient.quantity?.toString() ?? "",
          quantity_unit: ingredient.quantity_unit ?? "",
          notes: ingredient.notes ?? ""
        }))
      : [{ ...emptyIngredient }]
  };
}

function externalRecipeToDraft(detail: ExternalRecipeDetail): RecipeDraft {
  return {
    name: detail.name,
    description: "",
    servings: 1,
    calories_per_serving: 0,
    protein_g: 0,
    carbs_g: 0,
    fat_g: 0,
    fiber_g: 0,
    visibility: "private",
    household_id: "",
    instructions: detail.instructions.join("\n"),
    ingredients: detail.ingredients.length
      ? detail.ingredients.map((ingredient) => {
          const [quantity, quantityUnit] = parseExternalMeasure(ingredient.measure);
          return {
            food_id: "",
            name: ingredient.name,
            quantity,
            quantity_unit: quantityUnit,
            notes: ingredient.measure ?? ""
          };
        })
      : [{ ...emptyIngredient }]
  };
}

function updateIngredientDraft(draft: RecipeDraft, index: number, ingredient: IngredientDraft): RecipeDraft {
  return {
    ...draft,
    ingredients: draft.ingredients.map((entry, entryIndex) =>
      entryIndex === index ? ingredient : entry
    )
  };
}

function removeIngredientDraft(draft: RecipeDraft, index: number): RecipeDraft {
  const ingredients = draft.ingredients.filter((_, entryIndex) => entryIndex !== index);
  return {
    ...draft,
    ingredients: ingredients.length ? ingredients : [{ ...emptyIngredient }]
  };
}

function parseExternalMeasure(measure?: string | null): [string, string] {
  const value = measure?.trim();
  if (!value) {
    return ["", ""];
  }
  const [first, ...rest] = value.split(/\s+/);
  const quantity = parseQuantity(first);
  if (quantity !== null) {
    return [String(quantity), rest.join(" ")];
  }

  const match = first.match(/^(\d+(?:\.\d+)?)(.*)$/);
  if (!match) {
    return ["", ""];
  }
  return [match[1], [match[2], ...rest].filter(Boolean).join(" ")];
}

function parseQuantity(value: string): number | null {
  if (value.includes("/")) {
    const [left, right] = value.split("/");
    const numerator = Number(left);
    const denominator = Number(right);
    if (Number.isFinite(numerator) && Number.isFinite(denominator) && denominator !== 0) {
      return numerator / denominator;
    }
    return null;
  }
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : null;
}
