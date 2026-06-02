import { BookOpen, Download, Plus, Search, Sparkles } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { ExternalRecipeDetail, ExternalRecipeProvider, ExternalRecipeSummary, Food, Household, PlannedMeal, Recipe, RecipeLeftover, RecipeSuggestion, ShoppingList } from "../../types";
import { confirmAction } from "../../utils/confirm";
import { todayIso } from "../../utils/format";
import { AfterLogLeftoverPrompt, LeftoversPanel } from "./LeftoversPanel";
import { MealPlannerPanel } from "./MealPlannerPanel";
import { RecipeCard, RecipeSuggestionCard } from "./RecipeCards";
import { RecipeDraftFields } from "./RecipeDraftFields";
import { emptyPlannerDraft, emptyRecipeDraft, type LeftoverPromptDraft, type PlannerDraft, type RecipeDraft } from "./recipeTypes";
import {
  clampRepeatCount,
  datesForRange,
  defaultLeftoverExpiresOn,
  defaultRemainingServings,
  externalRecipeToDraft,
  formatShortDate,
  labelMealType,
  leftoverPromptFromPlannedMeal,
  leftoverPromptFromRecipe,
  plannedMealTotals,
  recipeDraftPayload,
  recipeToDraft,
  shiftIsoDate,
  weekStartFor
} from "./recipeUtils";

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
