import { ArrowRight, BookOpen, CalendarDays, CheckCircle2, ChevronLeft, ChevronRight, Copy, Download, Pencil, Plus, Save, Search, ShoppingCart, SkipForward, Sparkles, Trash2, Utensils, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { ExternalRecipeDetail, ExternalRecipeProvider, ExternalRecipeSummary, Food, Household, PlannedMeal, Recipe, RecipeLeftover, RecipeSuggestion, ShoppingList } from "../../types";
import { confirmAction } from "../../utils/confirm";
import { todayIso } from "../../utils/format";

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

type PlannerDraft = {
  planned_date: string;
  meal_type: string;
  source: "recipe" | "food";
  source_id: string;
  serving_multiplier: number;
  repeat_count: number;
  notes: string;
};

type LeftoverPromptDraft = {
  recipe_id: string;
  title: string;
  serving_count: number;
  storage_location: string;
  expires_on: string;
  notes: string;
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

const emptyPlannerDraft = (date = todayIso()): PlannerDraft => ({
  planned_date: date,
  meal_type: "dinner",
  source: "recipe",
  source_id: "",
  serving_multiplier: 1,
  repeat_count: 1,
  notes: ""
});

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
  const [plannedMeals, setPlannedMeals] = useState<PlannedMeal[]>([]);
  const [leftovers, setLeftovers] = useState<RecipeLeftover[]>([]);
  const [externalProviders, setExternalProviders] = useState<ExternalRecipeProvider[]>([]);
  const [externalResults, setExternalResults] = useState<ExternalRecipeSummary[]>([]);
  const [externalDetail, setExternalDetail] = useState<ExternalRecipeDetail | null>(null);
  const [importDraft, setImportDraft] = useState<RecipeDraft | null>(null);
  const [externalQuery, setExternalQuery] = useState("");
  const [externalProvider, setExternalProvider] = useState("themealdb");
  const [recipeQuery, setRecipeQuery] = useState("");
  const [recipeFilter, setRecipeFilter] = useState("all");
  const [draft, setDraft] = useState<RecipeDraft>(emptyRecipeDraft);
  const [weekStart, setWeekStart] = useState(() => weekStartFor(todayIso()));
  const [plannerDraft, setPlannerDraft] = useState<PlannerDraft>(() => emptyPlannerDraft(todayIso()));
  const [leftoverPrompt, setLeftoverPrompt] = useState<LeftoverPromptDraft | null>(null);
  const [plannerShoppingListId, setPlannerShoppingListId] = useState("");
  const [editingRecipeId, setEditingRecipeId] = useState<string | null>(null);
  const [editingDraft, setEditingDraft] = useState<RecipeDraft | null>(null);
  const [loading, setLoading] = useState(false);
  const [externalLoading, setExternalLoading] = useState(false);

  const pantryReady = useMemo(
    () => recipes.filter((recipe) => recipe.pantry_match.all_ingredients_available),
    [recipes]
  );
  const weekEnd = useMemo(() => shiftIsoDate(weekStart, 6), [weekStart]);
  const plannedTotals = useMemo(() => plannedMealTotals(plannedMeals), [plannedMeals]);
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
  }, [token, weekStart]);

  async function loadRecipes() {
    setLoading(true);
    try {
      const [nextRecipes, nextSuggestions, nextLists, nextProviders, nextPlannedMeals, nextLeftovers] = await Promise.all([
        api.recipes(token),
        api.recipeSuggestions(token),
        api.shoppingLists(token),
        api.externalRecipeProviders(token),
        api.mealPlans(token, weekStart, weekEnd),
        api.leftovers(token)
      ]);
      setRecipes(nextRecipes);
      setSuggestions(nextSuggestions);
      setShoppingLists(nextLists);
      setExternalProviders(nextProviders);
      setPlannedMeals(nextPlannedMeals);
      setLeftovers(nextLeftovers);
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function createPlannedMeal() {
    if (!plannerDraft.source_id) {
      return;
    }
    try {
      const repeatCount = clampRepeatCount(plannerDraft.repeat_count);
      await Promise.all(
        datesForRange(plannerDraft.planned_date, repeatCount).map((plannedDate) => api.createPlannedMeal(token, {
          planned_date: plannedDate,
          meal_type: plannerDraft.meal_type,
          food_id: plannerDraft.source === "food" ? plannerDraft.source_id : null,
          recipe_id: plannerDraft.source === "recipe" ? plannerDraft.source_id : null,
          serving_multiplier: Math.max(0.1, plannerDraft.serving_multiplier),
          notes: plannerDraft.notes || null
        }))
      );
      setPlannerDraft(emptyPlannerDraft(plannerDraft.planned_date));
      await loadRecipes();
      await onChanged(repeatCount === 1 ? "Meal planned." : `${repeatCount} meals planned.`);
    } catch (error) {
      onError(error);
    }
  }

  async function repeatPlannedMeal(plannedMeal: PlannedMeal) {
    try {
      await api.createPlannedMeal(token, {
        planned_date: shiftIsoDate(plannedMeal.planned_date, 1),
        meal_type: plannedMeal.meal_type,
        food_id: plannedMeal.food_id,
        recipe_id: plannedMeal.recipe_id,
        serving_multiplier: plannedMeal.serving_multiplier,
        notes: plannedMeal.notes
      });
      await loadRecipes();
      await onChanged("Planned meal repeated tomorrow.");
    } catch (error) {
      onError(error);
    }
  }

  async function movePlannedMeal(plannedMeal: PlannedMeal, days: number) {
    try {
      await api.updatePlannedMeal(token, plannedMeal.id, {
        planned_date: shiftIsoDate(plannedMeal.planned_date, days)
      });
      await loadRecipes();
      await onChanged(days > 0 ? "Planned meal moved forward." : "Planned meal moved back.");
    } catch (error) {
      onError(error);
    }
  }

  async function updatePlannedMealDetails(plannedMeal: PlannedMeal, payload: Record<string, unknown>) {
    try {
      await api.updatePlannedMeal(token, plannedMeal.id, payload);
      await loadRecipes();
      await onChanged("Planned meal updated.");
    } catch (error) {
      onError(error);
    }
  }

  async function skipPlannedMeal(plannedMeal: PlannedMeal) {
    try {
      await api.updatePlannedMeal(token, plannedMeal.id, { status: "skipped" });
      await loadRecipes();
      await onChanged("Planned meal skipped.");
    } catch (error) {
      onError(error);
    }
  }

  async function deletePlannedMeal(plannedMeal: PlannedMeal) {
    if (!confirmAction(`Remove ${plannedMeal.title} from the meal plan?`)) {
      return;
    }
    try {
      await api.deletePlannedMeal(token, plannedMeal.id);
      await loadRecipes();
      await onChanged("Planned meal removed.");
    } catch (error) {
      onError(error);
    }
  }

  async function logPlannedMeal(plannedMeal: PlannedMeal) {
    try {
      await api.logPlannedMeal(token, plannedMeal.id);
      await loadRecipes();
      if (plannedMeal.recipe_id) {
        setLeftoverPrompt(leftoverPromptFromPlannedMeal(plannedMeal));
      }
      await onChanged("Planned meal logged and pantry updated.");
    } catch (error) {
      onError(error);
    }
  }

  async function saveLeftover(recipe: Recipe, servingCount: number, storageLocation: string, notes?: string, expiresOn?: string) {
    try {
      await api.createLeftover(token, {
        recipe_id: recipe.id,
        serving_count: Math.max(0.1, servingCount),
        storage_location: storageLocation,
        expires_on: expiresOn || defaultLeftoverExpiresOn(storageLocation),
        notes: notes || null
      });
      await loadRecipes();
      await onChanged("Leftover saved.");
    } catch (error) {
      onError(error);
    }
  }

  async function savePlannedLeftover(plannedMeal: PlannedMeal) {
    if (!plannedMeal.recipe_id) {
      return;
    }
    try {
      await api.createLeftover(token, {
        recipe_id: plannedMeal.recipe_id,
        serving_count: Math.max(0.1, plannedMeal.serving_multiplier),
        storage_location: "fridge",
        expires_on: defaultLeftoverExpiresOn("fridge"),
        notes: `From ${formatShortDate(plannedMeal.planned_date)} ${labelMealType(plannedMeal.meal_type).toLowerCase()} plan`
      });
      await loadRecipes();
      await onChanged("Planned meal leftover saved.");
    } catch (error) {
      onError(error);
    }
  }

  async function logLeftover(leftover: RecipeLeftover, mealType: string, servings: number) {
    try {
      await api.logLeftover(token, leftover.id, {
        meal_type: mealType,
        servings: Math.max(0.1, servings)
      });
      await loadRecipes();
      await onChanged("Leftover logged.");
    } catch (error) {
      onError(error);
    }
  }

  async function deleteLeftover(leftover: RecipeLeftover) {
    if (!confirmAction(`Remove ${leftover.title} from leftovers?`)) {
      return;
    }
    try {
      await api.deleteLeftover(token, leftover.id);
      await loadRecipes();
      await onChanged("Leftover removed.");
    } catch (error) {
      onError(error);
    }
  }

  async function savePromptLeftover() {
    if (!leftoverPrompt) {
      return;
    }
    try {
      await api.createLeftover(token, {
        recipe_id: leftoverPrompt.recipe_id,
        serving_count: Math.max(0.1, leftoverPrompt.serving_count),
        storage_location: leftoverPrompt.storage_location,
        expires_on: leftoverPrompt.expires_on || null,
        notes: leftoverPrompt.notes || null
      });
      setLeftoverPrompt(null);
      await loadRecipes();
      await onChanged("Leftover saved.");
    } catch (error) {
      onError(error);
    }
  }

  async function createMealPlanShoppingList() {
    try {
      const response = await api.createMealPlanShoppingList(token, {
        start_date: weekStart,
        end_date: weekEnd,
        shopping_list_id: plannerShoppingListId || null
      });
      const nextLists = await api.shoppingLists(token);
      setShoppingLists(nextLists);
      await onChanged(
        response.added_items.length
          ? "Meal plan shopping list updated."
          : "Meal plan ingredients are already covered."
      );
    } catch (error) {
      onError(error);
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
      const remainingServings = defaultRemainingServings(recipe.servings, servingMultiplier);
      if (remainingServings > 0) {
        setLeftoverPrompt(leftoverPromptFromRecipe(recipe, remainingServings, mealType));
      }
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

      <MealPlannerPanel
        foods={foods}
        plannedMeals={plannedMeals}
        plannerDraft={plannerDraft}
        recipes={recipes}
        shoppingListId={plannerShoppingListId}
        shoppingLists={shoppingLists}
        totals={plannedTotals}
        weekEnd={weekEnd}
        weekStart={weekStart}
        onAdd={() => void createPlannedMeal()}
        onDelete={(plannedMeal) => void deletePlannedMeal(plannedMeal)}
        onGenerateShopping={() => void createMealPlanShoppingList()}
        onLog={(plannedMeal) => void logPlannedMeal(plannedMeal)}
        onMoveNext={(plannedMeal) => void movePlannedMeal(plannedMeal, 1)}
        onPlannerDraftChange={setPlannerDraft}
        onRepeatTomorrow={(plannedMeal) => void repeatPlannedMeal(plannedMeal)}
        onSaveLeftover={(plannedMeal) => void savePlannedLeftover(plannedMeal)}
        onShoppingListChange={setPlannerShoppingListId}
        onSkip={(plannedMeal) => void skipPlannedMeal(plannedMeal)}
        onUpdate={(plannedMeal, payload) => void updatePlannedMealDetails(plannedMeal, payload)}
        onWeekStartChange={setWeekStart}
      />

      <LeftoversPanel
        leftovers={leftovers}
        onDelete={(leftover) => void deleteLeftover(leftover)}
        onLog={(leftover, mealType, servings) => void logLeftover(leftover, mealType, servings)}
      />

      {leftoverPrompt ? (
        <AfterLogLeftoverPrompt
          draft={leftoverPrompt}
          onChange={setLeftoverPrompt}
          onDismiss={() => setLeftoverPrompt(null)}
          onSave={() => void savePromptLeftover()}
        />
      ) : null}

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
                onSaveLeftover={(recipe, servings, storageLocation, notes) => void saveLeftover(recipe, servings, storageLocation, notes)}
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

function MealPlannerPanel({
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
  totals: ReturnType<typeof plannedMealTotals>;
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
        <span>{labelMealType(plannedMeal.meal_type)} · {formatKcal(plannedMeal.calories)}</span>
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

function AfterLogLeftoverPrompt({
  draft,
  onChange,
  onDismiss,
  onSave
}: {
  draft: LeftoverPromptDraft;
  onChange: (draft: LeftoverPromptDraft) => void;
  onDismiss: () => void;
  onSave: () => void;
}) {
  return (
    <section className="panel leftover-prompt-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">After logging</p>
          <h2>Save leftovers?</h2>
        </div>
        <StatusPill label={draft.title} tone="accent" />
      </div>
      <div className="leftover-prompt-row">
        <label>
          Servings left
          <input
            type="number"
            min={0.1}
            step={0.1}
            value={draft.serving_count}
            onChange={(event) => onChange({ ...draft, serving_count: Number(event.target.value) })}
          />
        </label>
        <label>
          Storage
          <select
            value={draft.storage_location}
            onChange={(event) => onChange({
              ...draft,
              storage_location: event.target.value,
              expires_on: defaultLeftoverExpiresOn(event.target.value)
            })}
          >
            <option value="fridge">Fridge</option>
            <option value="freezer">Freezer</option>
            <option value="pantry">Pantry</option>
            <option value="other">Other</option>
          </select>
        </label>
        <label>
          Use by
          <input
            type="date"
            value={draft.expires_on}
            onChange={(event) => onChange({ ...draft, expires_on: event.target.value })}
          />
        </label>
        <label>
          Notes
          <input value={draft.notes} onChange={(event) => onChange({ ...draft, notes: event.target.value })} />
        </label>
        <button className="primary-button compact-button" type="button" onClick={onSave}>
          <Save size={15} />
          Save
        </button>
        <button className="secondary-button compact-button" type="button" onClick={onDismiss}>
          <X size={15} />
          Skip
        </button>
      </div>
    </section>
  );
}

function LeftoversPanel({
  leftovers,
  onDelete,
  onLog
}: {
  leftovers: RecipeLeftover[];
  onDelete: (leftover: RecipeLeftover) => void;
  onLog: (leftover: RecipeLeftover, mealType: string, servings: number) => void;
}) {
  const totalServings = leftovers.reduce((total, leftover) => total + leftover.remaining_servings, 0);
  const grouped = groupLeftoversByStorage(leftovers);
  const attentionCount = leftovers.filter((leftover) => leftoverExpiryTone(leftover) === "warn").length;
  const freezerCount = leftovers.filter((leftover) => leftover.storage_location === "freezer").length;

  return (
    <section className="panel leftovers-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Leftovers</p>
          <h2>Ready to log later</h2>
        </div>
        <StatusPill label={`${formatServings(totalServings)} stored`} tone={leftovers.length ? "accent" : "neutral"} />
      </div>
      <div className="leftover-summary-row">
        <StatusPill label={`${attentionCount} need attention`} tone={attentionCount ? "warn" : "good"} />
        <StatusPill label={`${freezerCount} frozen`} tone={freezerCount ? "neutral" : "neutral"} />
      </div>
      {leftovers.length ? (
        <div className="leftover-list">
          {grouped.map((group) => (
            <section className="leftover-storage-group" key={group.storageLocation}>
              <div className="leftover-storage-heading">
                <strong>{labelStorageLocation(group.storageLocation)}</strong>
                <span>{formatServings(group.servings)} stored</span>
              </div>
              {group.leftovers.map((leftover) => (
                <LeftoverRow
                  key={leftover.id}
                  leftover={leftover}
                  onDelete={() => onDelete(leftover)}
                  onLog={(mealType, servings) => onLog(leftover, mealType, servings)}
                />
              ))}
            </section>
          ))}
        </div>
      ) : (
        <p className="empty-state">Save leftovers from recipes or planned meals to log them later.</p>
      )}
    </section>
  );
}

function LeftoverRow({
  leftover,
  onDelete,
  onLog
}: {
  leftover: RecipeLeftover;
  onDelete: () => void;
  onLog: (mealType: string, servings: number) => void;
}) {
  const [mealType, setMealType] = useState("lunch");
  const [servings, setServings] = useState(1);
  const selectedServings = Math.min(Math.max(0.1, servings), leftover.remaining_servings);
  const expiryTone = leftoverExpiryTone(leftover);

  return (
    <article className="leftover-row">
      <div className="leftover-details">
        <span>{labelStorageLocation(leftover.storage_location)} · {formatServings(leftover.remaining_servings)} left</span>
        <strong>{leftover.title}</strong>
        <small>{formatKcal(leftover.calories_per_serving)} / serving · {formatLeftoverExpiry(leftover)}</small>
        {leftover.notes ? <small>{leftover.notes}</small> : null}
      </div>
      <div className="leftover-actions">
        <StatusPill label={leftoverExpiryLabel(leftover)} tone={expiryTone} />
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
          <input type="number" min={0.1} max={leftover.remaining_servings} step={0.1} value={servings} onChange={(event) => setServings(Number(event.target.value))} />
        </label>
        <button className="secondary-button compact-button" type="button" onClick={() => onLog(mealType, selectedServings)}>
          <Utensils size={15} />
          Log
        </button>
        <button className="icon-button danger" type="button" onClick={onDelete} aria-label={`Remove ${leftover.title} leftover`}>
          <Trash2 size={17} />
        </button>
      </div>
    </article>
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

function plannedMealTotals(plannedMeals: PlannedMeal[]) {
  return plannedMeals.reduce(
    (totals, plannedMeal) => ({
      calories: totals.calories + plannedMeal.calories,
      protein_g: totals.protein_g + plannedMeal.protein_g,
      recipeCount: totals.recipeCount + (plannedMeal.recipe_id ? 1 : 0)
    }),
    { calories: 0, protein_g: 0, recipeCount: 0 }
  );
}

function groupPlannedMealsByDate(plannedMeals: PlannedMeal[]) {
  const groups = new Map<string, PlannedMeal[]>();
  plannedMeals.forEach((plannedMeal) => {
    groups.set(plannedMeal.planned_date, [...(groups.get(plannedMeal.planned_date) ?? []), plannedMeal]);
  });
  for (const [date, meals] of groups) {
    groups.set(date, meals.sort((left, right) => mealTypeRank(left.meal_type) - mealTypeRank(right.meal_type)));
  }
  return groups;
}

function weekStartFor(date: string) {
  const value = new Date(`${date}T12:00:00`);
  const day = value.getDay();
  const diff = day === 0 ? -6 : 1 - day;
  value.setDate(value.getDate() + diff);
  return value.toISOString().slice(0, 10);
}

function datesForRange(startDate: string, days: number) {
  return Array.from({ length: days }, (_, index) => shiftIsoDate(startDate, index));
}

function shiftIsoDate(date: string, days: number) {
  const value = new Date(`${date}T12:00:00`);
  value.setDate(value.getDate() + days);
  return value.toISOString().slice(0, 10);
}

function formatShortDate(date: string) {
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric"
  }).format(new Date(`${date}T12:00:00`));
}

function formatWeekday(date: string) {
  return new Intl.DateTimeFormat(undefined, {
    weekday: "short"
  }).format(new Date(`${date}T12:00:00`));
}

function clampRepeatCount(value: number) {
  if (!Number.isFinite(value)) {
    return 1;
  }
  return Math.max(1, Math.min(7, Math.round(value)));
}

function defaultRemainingServings(recipeServings: number, loggedServings: number) {
  if (!Number.isFinite(recipeServings) || !Number.isFinite(loggedServings)) {
    return 0;
  }
  return Math.max(0, Math.round((recipeServings - loggedServings) * 10) / 10);
}

function defaultLeftoverExpiresOn(storageLocation: string) {
  const days = storageLocation === "freezer" ? 90 : storageLocation === "pantry" ? 14 : 3;
  return shiftIsoDate(todayIso(), days);
}

function leftoverPromptFromRecipe(recipe: Recipe, servingCount: number, mealType: string): LeftoverPromptDraft {
  return {
    recipe_id: recipe.id,
    title: recipe.name,
    serving_count: Math.max(0.1, servingCount),
    storage_location: "fridge",
    expires_on: defaultLeftoverExpiresOn("fridge"),
    notes: `Saved after ${labelMealType(mealType).toLowerCase()} logging`
  };
}

function leftoverPromptFromPlannedMeal(plannedMeal: PlannedMeal): LeftoverPromptDraft {
  return {
    recipe_id: plannedMeal.recipe_id ?? "",
    title: plannedMeal.title,
    serving_count: Math.max(0.1, plannedMeal.serving_multiplier),
    storage_location: "fridge",
    expires_on: defaultLeftoverExpiresOn("fridge"),
    notes: `Saved after logging ${formatShortDate(plannedMeal.planned_date)} ${labelMealType(plannedMeal.meal_type).toLowerCase()} plan`
  };
}

function groupLeftoversByStorage(leftovers: RecipeLeftover[]) {
  const order = ["fridge", "freezer", "pantry", "other"];
  const groups = new Map<string, RecipeLeftover[]>();
  leftovers.forEach((leftover) => {
    const storageLocation = order.includes(leftover.storage_location) ? leftover.storage_location : "other";
    groups.set(storageLocation, [...(groups.get(storageLocation) ?? []), leftover]);
  });
  return order
    .filter((storageLocation) => groups.has(storageLocation))
    .map((storageLocation) => {
      const groupLeftovers = [...(groups.get(storageLocation) ?? [])].sort(sortLeftoversByExpiry);
      return {
        storageLocation,
        leftovers: groupLeftovers,
        servings: groupLeftovers.reduce((total, leftover) => total + leftover.remaining_servings, 0)
      };
    });
}

function sortLeftoversByExpiry(left: RecipeLeftover, right: RecipeLeftover) {
  const leftExpiry = left.expires_on ?? "9999-12-31";
  const rightExpiry = right.expires_on ?? "9999-12-31";
  return leftExpiry.localeCompare(rightExpiry) || left.title.localeCompare(right.title);
}

function daysUntil(date: string) {
  const start = new Date(`${todayIso()}T12:00:00`);
  const end = new Date(`${date}T12:00:00`);
  return Math.round((end.getTime() - start.getTime()) / 86_400_000);
}

function leftoverExpiryTone(leftover: RecipeLeftover): "good" | "warn" | "neutral" {
  if (!leftover.expires_on) {
    return leftover.storage_location === "freezer" ? "neutral" : "warn";
  }
  const days = daysUntil(leftover.expires_on);
  if (days < 0 || (leftover.storage_location !== "freezer" && days <= 2)) {
    return "warn";
  }
  if (leftover.storage_location === "freezer") {
    return "neutral";
  }
  return "good";
}

function leftoverExpiryLabel(leftover: RecipeLeftover) {
  if (!leftover.expires_on) {
    return leftover.storage_location === "freezer" ? "frozen" : "no date";
  }
  const days = daysUntil(leftover.expires_on);
  if (days < 0) {
    return "overdue";
  }
  if (days === 0) {
    return "use today";
  }
  if (leftover.storage_location === "freezer") {
    return "frozen";
  }
  if (days <= 2) {
    return `${days}d left`;
  }
  return "stored";
}

function formatLeftoverExpiry(leftover: RecipeLeftover) {
  if (!leftover.expires_on) {
    return leftover.storage_location === "freezer" ? "frozen, no use-by date" : "use-by date missing";
  }
  const days = daysUntil(leftover.expires_on);
  if (days < 0) {
    return `expired ${formatShortDate(leftover.expires_on)}`;
  }
  if (days === 0) {
    return "use by today";
  }
  return `use by ${formatShortDate(leftover.expires_on)}`;
}

function labelMealType(mealType: string) {
  return mealType.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function labelStorageLocation(storageLocation: string) {
  return storageLocation.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function mealTypeRank(mealType: string) {
  const order = ["breakfast", "lunch", "dinner", "snack"];
  const index = order.indexOf(mealType);
  return index === -1 ? order.length : index;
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
