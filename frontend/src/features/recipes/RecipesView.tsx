import { BookOpen, CheckCircle2, Download, Plus, Search, ShoppingCart, Trash2, Utensils } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { ExternalRecipeDetail, ExternalRecipeProvider, ExternalRecipeSummary, Food, Household, Recipe, ShoppingList } from "../../types";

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
  const [shoppingLists, setShoppingLists] = useState<ShoppingList[]>([]);
  const [externalProviders, setExternalProviders] = useState<ExternalRecipeProvider[]>([]);
  const [externalResults, setExternalResults] = useState<ExternalRecipeSummary[]>([]);
  const [externalDetail, setExternalDetail] = useState<ExternalRecipeDetail | null>(null);
  const [externalQuery, setExternalQuery] = useState("");
  const [externalProvider, setExternalProvider] = useState("themealdb");
  const [importVisibility, setImportVisibility] = useState<"private" | "household">("private");
  const [importHouseholdId, setImportHouseholdId] = useState("");
  const [draft, setDraft] = useState<RecipeDraft>(emptyRecipeDraft);
  const [loading, setLoading] = useState(false);
  const [externalLoading, setExternalLoading] = useState(false);

  const pantryReady = useMemo(
    () => recipes.filter((recipe) => recipe.pantry_match.all_ingredients_available),
    [recipes]
  );

  useEffect(() => {
    void loadRecipes();
  }, [token]);

  async function loadRecipes() {
    setLoading(true);
    try {
      const [nextRecipes, nextLists] = await Promise.all([
        api.recipes(token),
        api.shoppingLists(token)
      ]);
      setRecipes(nextRecipes);
      setShoppingLists(nextLists);
      setExternalProviders(await api.externalRecipeProviders(token));
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function createRecipe() {
    try {
      const recipe = await api.createRecipe(token, {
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
      });
      setRecipes((current) => [recipe, ...current]);
      setDraft(emptyRecipeDraft);
      await onChanged("Recipe created.");
    } catch (error) {
      onError(error);
    }
  }

  async function deleteRecipe(recipeId: string) {
    try {
      await api.deleteRecipe(token, recipeId);
      setRecipes((current) => current.filter((recipe) => recipe.id !== recipeId));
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
    } catch (error) {
      onError(error);
    } finally {
      setExternalLoading(false);
    }
  }

  async function reviewExternalRecipe(summary: ExternalRecipeSummary) {
    setExternalLoading(true);
    try {
      setExternalDetail(await api.externalRecipe(token, summary.provider, summary.external_id));
    } catch (error) {
      onError(error);
    } finally {
      setExternalLoading(false);
    }
  }

  async function importExternalRecipe() {
    if (!externalDetail) {
      return;
    }
    try {
      const response = await api.importExternalRecipe(token, externalDetail.provider, externalDetail.external_id, {
        visibility: importVisibility,
        household_id: importVisibility === "household" ? importHouseholdId || null : null
      });
      setRecipes((current) => [response.recipe, ...current]);
      setExternalDetail(null);
      await onChanged("External recipe imported.");
    } catch (error) {
      onError(error);
    }
  }

  function updateIngredient(index: number, ingredient: IngredientDraft) {
    setDraft((current) => ({
      ...current,
      ingredients: current.ingredients.map((entry, entryIndex) =>
        entryIndex === index ? ingredient : entry
      )
    }));
  }

  function removeIngredient(index: number) {
    setDraft((current) => ({
      ...current,
      ingredients: current.ingredients.filter((_, entryIndex) => entryIndex !== index)
    }));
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
          <h2>Import recipe</h2>
          <Search size={20} />
        </div>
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
              <div className="recipe-ingredients">
                {externalDetail.ingredients.map((ingredient) => (
                  <span className="available" key={`${externalDetail.external_id}-${ingredient.name}`}>
                    {ingredient.name}{ingredient.measure ? ` / ${ingredient.measure}` : ""}
                  </span>
                ))}
              </div>
              <div className="recipe-actions">
                <label>
                  Visibility
                  <select value={importVisibility} onChange={(event) => setImportVisibility(event.target.value as "private" | "household")}>
                    <option value="private">Private</option>
                    <option value="household">Household</option>
                  </select>
                </label>
                <label>
                  Household
                  <select
                    value={importHouseholdId}
                    onChange={(event) => setImportHouseholdId(event.target.value)}
                    disabled={importVisibility !== "household"}
                  >
                    <option value="">Select household</option>
                    {households.map((household) => (
                      <option value={household.id} key={household.id}>{household.name}</option>
                    ))}
                  </select>
                </label>
                <button className="primary-button compact-button" onClick={() => void importExternalRecipe()} type="button">
                  <Download size={15} />
                  Import
                </button>
              </div>
            </article>
          ) : null}
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Create recipe</h2>
          <Plus size={20} />
        </div>
        <div className="form-grid">
          <label>
            Name
            <input value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} />
          </label>
          <label>
            Description
            <textarea rows={2} value={draft.description} onChange={(event) => setDraft({ ...draft, description: event.target.value })} />
          </label>
          <div className="number-grid">
            <label>
              Servings
              <input type="number" min={0.1} step={0.1} value={draft.servings} onChange={(event) => setDraft({ ...draft, servings: Number(event.target.value) })} />
            </label>
            <label>
              Calories
              <input type="number" min={0} value={draft.calories_per_serving} onChange={(event) => setDraft({ ...draft, calories_per_serving: Number(event.target.value) })} />
            </label>
            <label>
              Protein
              <input type="number" min={0} value={draft.protein_g} onChange={(event) => setDraft({ ...draft, protein_g: Number(event.target.value) })} />
            </label>
            <label>
              Carbs
              <input type="number" min={0} value={draft.carbs_g} onChange={(event) => setDraft({ ...draft, carbs_g: Number(event.target.value) })} />
            </label>
          </div>
          <div className="number-grid">
            <label>
              Fat
              <input type="number" min={0} value={draft.fat_g} onChange={(event) => setDraft({ ...draft, fat_g: Number(event.target.value) })} />
            </label>
            <label>
              Fiber
              <input type="number" min={0} value={draft.fiber_g} onChange={(event) => setDraft({ ...draft, fiber_g: Number(event.target.value) })} />
            </label>
            <label>
              Visibility
              <select value={draft.visibility} onChange={(event) => setDraft({ ...draft, visibility: event.target.value as RecipeDraft["visibility"] })}>
                <option value="private">Private</option>
                <option value="household">Household</option>
              </select>
            </label>
            <label>
              Household
              <select
                value={draft.household_id}
                onChange={(event) => setDraft({ ...draft, household_id: event.target.value })}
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
                onChange={(nextIngredient) => updateIngredient(index, nextIngredient)}
                onRemove={() => removeIngredient(index)}
              />
            ))}
          </div>
          <button
            className="secondary-button"
            onClick={() => setDraft({ ...draft, ingredients: [...draft.ingredients, { ...emptyIngredient }] })}
            type="button"
          >
            <Plus size={18} />
            Add ingredient
          </button>

          <label>
            Instructions
            <textarea rows={4} value={draft.instructions} onChange={(event) => setDraft({ ...draft, instructions: event.target.value })} />
          </label>
          <button className="primary-button" onClick={() => void createRecipe()} type="button">
            <Plus size={18} />
            Create recipe
          </button>
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Recipe book</h2>
          <span>{pantryReady.length} ready</span>
        </div>
        <div className="recipe-grid">
          {recipes.length === 0 ? (
            <p className="empty-state">No recipes yet.</p>
          ) : (
            recipes.map((recipe) => (
              <RecipeCard
                key={recipe.id}
                recipe={recipe}
                shoppingLists={shoppingLists}
                onAddMissing={addMissing}
                onDelete={() => void deleteRecipe(recipe.id)}
                onLog={logRecipe}
              />
            ))
          )}
        </div>
      </section>
    </section>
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

function RecipeCard({
  recipe,
  shoppingLists,
  onAddMissing,
  onDelete,
  onLog
}: {
  recipe: Recipe;
  shoppingLists: ShoppingList[];
  onAddMissing: (recipe: Recipe, shoppingListId: string, servingMultiplier: number) => Promise<void>;
  onDelete: () => void;
  onLog: (recipe: Recipe, mealType: string, servingMultiplier: number) => Promise<void>;
}) {
  const [mealType, setMealType] = useState("dinner");
  const [servings, setServings] = useState(1);
  const [shoppingListId, setShoppingListId] = useState("");
  const ready = recipe.pantry_match.all_ingredients_available;

  return (
    <article className={`recipe-card ${ready ? "ready" : ""}`}>
      <div className="recipe-card-heading">
        <div>
          <h3>{recipe.name}</h3>
          <span>{recipe.servings} servings / {Math.round(recipe.calories_per_serving)} cal</span>
        </div>
        <StatusPill
          label={ready ? "pantry ready" : `${recipe.pantry_match.missing_count} missing`}
          tone={ready ? "good" : "warn"}
          icon={ready ? <CheckCircle2 size={14} /> : undefined}
        />
      </div>
      {recipe.description ? <p>{recipe.description}</p> : null}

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
        <button className="secondary-button compact-button" onClick={() => void onAddMissing(recipe, shoppingListId, recipe.servings)} type="button">
          <ShoppingCart size={15} />
          Add missing
        </button>
        <button className="icon-button danger" onClick={onDelete} type="button" aria-label={`Delete ${recipe.name}`}>
          <Trash2 size={17} />
        </button>
      </div>
    </article>
  );
}
