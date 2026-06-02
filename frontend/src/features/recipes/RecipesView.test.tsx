import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ExternalRecipeDetail, ExternalRecipeSummary, PlannedMeal, Recipe, RecipeLeftover } from "../../types";
import { RecipesView } from "./RecipesView";

const apiMock = vi.hoisted(() => ({
  recipes: vi.fn(),
  recipeSuggestions: vi.fn(),
  shoppingLists: vi.fn(),
  mealPlans: vi.fn(),
  leftovers: vi.fn(),
  createPlannedMeal: vi.fn(),
  updatePlannedMeal: vi.fn(),
  deletePlannedMeal: vi.fn(),
  logPlannedMeal: vi.fn(),
  createLeftover: vi.fn(),
  deleteLeftover: vi.fn(),
  logLeftover: vi.fn(),
  createMealPlanShoppingList: vi.fn(),
  externalRecipeProviders: vi.fn(),
  updateRecipe: vi.fn(),
  createRecipe: vi.fn(),
  deleteRecipe: vi.fn(),
  logRecipeMeal: vi.fn(),
  addMissingRecipeIngredientsToShoppingList: vi.fn(),
  searchExternalRecipes: vi.fn(),
  externalRecipe: vi.fn(),
  importExternalRecipe: vi.fn()
}));

vi.mock("../../services/api", () => ({
  api: apiMock
}));

describe("RecipesView editing", () => {
  beforeEach(() => {
    for (const fn of Object.values(apiMock)) {
      fn.mockReset();
    }
    apiMock.recipes.mockResolvedValue([recipe()]);
    apiMock.recipeSuggestions.mockResolvedValue([]);
    apiMock.shoppingLists.mockResolvedValue([]);
    apiMock.mealPlans.mockResolvedValue([]);
    apiMock.leftovers.mockResolvedValue([]);
    apiMock.createPlannedMeal.mockResolvedValue(plannedMeal());
    apiMock.updatePlannedMeal.mockResolvedValue(plannedMeal());
    apiMock.logPlannedMeal.mockResolvedValue({ planned_meal: plannedMeal({ status: "logged" }), meal: {} });
    apiMock.createLeftover.mockResolvedValue(recipeLeftover());
    apiMock.logLeftover.mockResolvedValue({ leftover: recipeLeftover({ remaining_servings: 1 }), meal: {} });
    apiMock.createMealPlanShoppingList.mockResolvedValue({ shopping_list: null, added_items: [] });
    apiMock.externalRecipeProviders.mockResolvedValue([{ id: "themealdb", name: "TheMealDB", enabled: true, status: "available" }]);
    apiMock.updateRecipe.mockResolvedValue(recipe({ calories_per_serving: 450 }));
    apiMock.logRecipeMeal.mockResolvedValue({ meal: {}, pantry_updates: [] });
    apiMock.addMissingRecipeIngredientsToShoppingList.mockResolvedValue({
      shopping_list: null,
      added_items: [{ name: "Chicken", quantity: 250, quantity_unit: "g", food_id: null, available_quantity: null }]
    });
    apiMock.importExternalRecipe.mockResolvedValue({ external: externalDetail(), recipe: recipe() });
  });

  it("saves edited recipe nutrition through the update endpoint", async () => {
    const user = userEvent.setup();

    renderView();

    await user.click(await screen.findByRole("button", { name: /edit test recipe/i }));
    const editor = screen.getByText("Edit recipe").closest("article");
    expect(editor).not.toBeNull();

    const calories = within(editor as HTMLElement).getByLabelText("Calories");
    await user.clear(calories);
    await user.type(calories, "450");
    await user.click(within(editor as HTMLElement).getByRole("button", { name: /save changes/i }));

    await waitFor(() => {
      expect(apiMock.updateRecipe).toHaveBeenCalledWith(
        "token-1",
        "recipe-1",
        expect.objectContaining({
          name: "Test recipe",
          calories_per_serving: 450,
          protein_g: 30,
          ingredients: [expect.objectContaining({ name: "Chicken", quantity: 500 })]
        })
      );
    });
  });

  it("shows per-serving calories and adds selected servings to shopping", async () => {
    const user = userEvent.setup();

    renderView();

    expect(await screen.findByText("about 400 kcal / serving")).toBeInTheDocument();
    const recipeCard = screen.getAllByText("Test recipe").find((entry) => entry.tagName.toLowerCase() === "h3")?.closest("article");
    expect(recipeCard).not.toBeNull();
    const servings = within(recipeCard as HTMLElement).getByLabelText("Servings");
    await user.clear(servings);
    await user.type(servings, "2");
    await user.click(within(recipeCard as HTMLElement).getByRole("button", { name: /add to shopping/i }));

    await waitFor(() => {
      expect(apiMock.addMissingRecipeIngredientsToShoppingList).toHaveBeenCalledWith(
        "token-1",
        "recipe-1",
        expect.objectContaining({
          shopping_list_id: null,
          serving_multiplier: 2
        })
      );
    });
  });

  it("imports external recipes with reviewed nutrition fields", async () => {
    const user = userEvent.setup();
    apiMock.searchExternalRecipes.mockResolvedValue([externalSummary()]);
    apiMock.externalRecipe.mockResolvedValue(externalDetail());

    renderView();

    await user.click(screen.getByText("Import recipe"));
    await user.type(screen.getByLabelText("Search"), "teriyaki");
    await user.click(screen.getByRole("button", { name: /^search$/i }));
    await user.click(await screen.findByRole("button", { name: /teriyaki chicken/i }));

    const importButton = await screen.findByRole("button", { name: /import reviewed recipe/i });
    const reviewer = importButton.closest("article");
    expect(reviewer).not.toBeNull();
    const calories = within(reviewer as HTMLElement).getByLabelText("Calories");
    await user.clear(calories);
    await user.type(calories, "420");
    await user.click(importButton);

    await waitFor(() => {
      expect(apiMock.importExternalRecipe).toHaveBeenCalledWith(
        "token-1",
        "themealdb",
        "52772",
        expect.objectContaining({
          calories_per_serving: 420,
          servings: 1,
          ingredients: [expect.objectContaining({ name: "Chicken", quantity: 500 })]
        })
      );
    });
  });

  it("plans recipes and generates shopping from the week plan", async () => {
    const user = userEvent.setup();
    apiMock.mealPlans
      .mockResolvedValueOnce([])
      .mockResolvedValue([plannedMeal()]);

    renderView();

    await screen.findByText("Week plan");
    await user.selectOptions(screen.getByLabelText("Item"), "recipe-1");
    await user.click(screen.getByRole("button", { name: /^plan$/i }));

    await waitFor(() => {
      expect(apiMock.createPlannedMeal).toHaveBeenCalledWith(
        "token-1",
        expect.objectContaining({
          recipe_id: "recipe-1",
          food_id: null,
          meal_type: "dinner",
          serving_multiplier: 1
        })
      );
    });

    await user.click(screen.getByRole("button", { name: /generate shopping/i }));
    await waitFor(() => {
      expect(apiMock.createMealPlanShoppingList).toHaveBeenCalledWith(
        "token-1",
        expect.objectContaining({
          shopping_list_id: null
        })
      );
    });
  });

  it("batch plans consecutive days from the planner", async () => {
    const user = userEvent.setup();

    renderView();

    const planner = (await screen.findByText("Week plan")).closest("section");
    expect(planner).not.toBeNull();
    await user.selectOptions(within(planner as HTMLElement).getByLabelText("Item"), "recipe-1");
    const days = within(planner as HTMLElement).getByLabelText("Days");
    await user.clear(days);
    await user.type(days, "3");
    await user.click(within(planner as HTMLElement).getByRole("button", { name: /^plan$/i }));

    await waitFor(() => {
      expect(apiMock.createPlannedMeal).toHaveBeenCalledTimes(3);
    });
    const plannedDates = apiMock.createPlannedMeal.mock.calls.map((call) => call[1].planned_date);
    expect(new Set(plannedDates).size).toBe(3);
  });

  it("repeats, moves, and skips planned meals", async () => {
    const user = userEvent.setup();
    apiMock.mealPlans.mockResolvedValue([plannedMeal()]);
    const nextPlannedDate = shiftIsoDate(defaultPlannedMealDate(), 1);

    renderView();

    const planner = (await screen.findByText("Week plan")).closest("section");
    expect(planner).not.toBeNull();
    await screen.findByText("planned");
    await user.click(within(planner as HTMLElement).getByRole("button", { name: /repeat/i }));

    await waitFor(() => {
      expect(apiMock.createPlannedMeal).toHaveBeenCalledWith(
        "token-1",
        expect.objectContaining({
          planned_date: nextPlannedDate,
          recipe_id: "recipe-1",
          serving_multiplier: 1
        })
      );
    });

    await user.click(within(planner as HTMLElement).getByRole("button", { name: /^move$/i }));
    await waitFor(() => {
      expect(apiMock.updatePlannedMeal).toHaveBeenCalledWith(
        "token-1",
        "plan-1",
        expect.objectContaining({ planned_date: nextPlannedDate })
      );
    });

    await user.click(within(planner as HTMLElement).getByRole("button", { name: /skip/i }));
    await waitFor(() => {
      expect(apiMock.updatePlannedMeal).toHaveBeenCalledWith(
        "token-1",
        "plan-1",
        expect.objectContaining({ status: "skipped" })
      );
    });
  });

  it("edits planned meal details inline", async () => {
    const user = userEvent.setup();
    apiMock.mealPlans.mockResolvedValue([plannedMeal({ notes: "Prep salad" })]);
    const plannedDate = defaultPlannedMealDate();

    renderView();

    const planner = (await screen.findByText("Week plan")).closest("section");
    expect(planner).not.toBeNull();
    const plannedRow = within(planner as HTMLElement)
      .getAllByText("Test recipe")
      .find((entry) => entry.tagName.toLowerCase() === "strong")
      ?.closest("article");
    expect(plannedRow).not.toBeNull();
    await user.click(within(plannedRow as HTMLElement).getByRole("button", { name: /^edit$/i }));
    await user.selectOptions(within(plannedRow as HTMLElement).getByLabelText("Meal"), "lunch");
    const servings = within(plannedRow as HTMLElement).getByLabelText("Servings");
    await user.clear(servings);
    await user.type(servings, "1.5");
    const notes = within(plannedRow as HTMLElement).getByLabelText("Notes");
    await user.clear(notes);
    await user.type(notes, "Pack for work");
    await user.click(within(plannedRow as HTMLElement).getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(apiMock.updatePlannedMeal).toHaveBeenCalledWith(
        "token-1",
        "plan-1",
        expect.objectContaining({
          planned_date: plannedDate,
          meal_type: "lunch",
          serving_multiplier: 1.5,
          notes: "Pack for work"
        })
      );
    });
  });

  it("saves recipe leftovers and logs existing leftovers", async () => {
    const user = userEvent.setup();
    apiMock.leftovers.mockResolvedValue([recipeLeftover()]);

    renderView();

    const recipeCard = (await screen.findAllByText("Test recipe")).find((entry) => entry.tagName.toLowerCase() === "h3")?.closest("article");
    expect(recipeCard).not.toBeNull();
    const servings = within(recipeCard as HTMLElement).getByLabelText("Servings");
    await user.clear(servings);
    await user.type(servings, "2");
    await user.selectOptions(within(recipeCard as HTMLElement).getByLabelText("Leftover storage"), "freezer");
    await user.click(within(recipeCard as HTMLElement).getByRole("button", { name: /save leftover/i }));

    await waitFor(() => {
      expect(apiMock.createLeftover).toHaveBeenCalledWith(
        "token-1",
        expect.objectContaining({
          recipe_id: "recipe-1",
          serving_count: 2,
          storage_location: "freezer"
        })
      );
    });

    const leftoversPanel = screen.getByText("Ready to log later").closest("section");
    expect(leftoversPanel).not.toBeNull();
    await user.click(within(leftoversPanel as HTMLElement).getByRole("button", { name: /^log$/i }));
    await waitFor(() => {
      expect(apiMock.logLeftover).toHaveBeenCalledWith(
        "token-1",
        "leftover-1",
        expect.objectContaining({
          meal_type: "lunch",
          servings: 1
        })
      );
    });
  });

  it("prompts to save leftovers after logging a recipe", async () => {
    const user = userEvent.setup();

    renderView();

    const recipeCard = (await screen.findAllByText("Test recipe")).find((entry) => entry.tagName.toLowerCase() === "h3")?.closest("article");
    expect(recipeCard).not.toBeNull();
    await user.click(within(recipeCard as HTMLElement).getByRole("button", { name: /^log$/i }));

    await waitFor(() => {
      expect(apiMock.logRecipeMeal).toHaveBeenCalledWith(
        "token-1",
        "recipe-1",
        expect.objectContaining({
          meal_type: "dinner",
          serving_multiplier: 1,
          pull_from_pantry: true
        })
      );
    });

    const prompt = await screen.findByText("Save leftovers?");
    const promptPanel = prompt.closest("section");
    expect(promptPanel).not.toBeNull();
    expect(within(promptPanel as HTMLElement).getByLabelText("Servings left")).toHaveValue(3);
    await user.selectOptions(within(promptPanel as HTMLElement).getByLabelText("Storage"), "freezer");
    await user.click(within(promptPanel as HTMLElement).getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(apiMock.createLeftover).toHaveBeenCalledWith(
        "token-1",
        expect.objectContaining({
          recipe_id: "recipe-1",
          serving_count: 3,
          storage_location: "freezer",
          expires_on: expect.any(String)
        })
      );
    });
  });

  it("groups leftovers by storage and highlights frozen inventory", async () => {
    apiMock.leftovers.mockResolvedValue([
      recipeLeftover({ id: "leftover-fridge", storage_location: "fridge", title: "Fridge meal" }),
      recipeLeftover({ id: "leftover-freezer", storage_location: "freezer", title: "Freezer meal" })
    ]);

    renderView();

    const leftoversPanel = (await screen.findByText("Ready to log later")).closest("section");
    expect(leftoversPanel).not.toBeNull();
    expect(within(leftoversPanel as HTMLElement).getByText("Fridge")).toBeInTheDocument();
    expect(within(leftoversPanel as HTMLElement).getByText("Freezer")).toBeInTheDocument();
    expect(within(leftoversPanel as HTMLElement).getByText("frozen")).toBeInTheDocument();
  });
});

function renderView() {
  return render(
    <RecipesView
      foods={[]}
      households={[]}
      token="token-1"
      onChanged={vi.fn().mockResolvedValue(undefined)}
      onError={vi.fn()}
    />
  );
}

function recipe(overrides: Partial<Recipe> = {}): Recipe {
  return {
    id: "recipe-1",
    household_id: null,
    name: "Test recipe",
    description: "Simple dinner",
    servings: 4,
    calories_per_serving: 400,
    protein_g: 30,
    carbs_g: 35,
    fat_g: 12,
    fiber_g: 4,
    ingredients: [{
      food_id: null,
      name: "Chicken",
      quantity: 500,
      quantity_unit: "g",
      notes: null,
      has_pantry_item: true,
      has_enough_pantry: true,
      pantry_quantity: 700,
      pantry_item_ids: ["pantry-1"]
    }],
    instructions: ["Cook chicken"],
    visibility: "private",
    status: "active",
    pantry_match: {
      all_ingredients_available: true,
      matched_count: 1,
      missing_count: 0
    },
    created_at: "2026-05-17T00:00:00Z",
    updated_at: "2026-05-17T00:00:00Z",
    ...overrides
  };
}

function plannedMeal(overrides: Partial<PlannedMeal> = {}): PlannedMeal {
  const plannedDate = defaultPlannedMealDate();
  return {
    id: "plan-1",
    household_id: null,
    planned_date: plannedDate,
    meal_type: "dinner",
    food_id: null,
    recipe_id: "recipe-1",
    title: "Test recipe",
    serving_multiplier: 1,
    notes: null,
    status: "planned",
    calories: 400,
    protein_g: 30,
    carbs_g: 35,
    fat_g: 12,
    fiber_g: 4,
    created_at: `${plannedDate}T00:00:00Z`,
    updated_at: `${plannedDate}T00:00:00Z`,
    ...overrides
  };
}

function defaultPlannedMealDate() {
  return shiftIsoDate(weekStartFor(todayIso()), 1);
}

function todayIso() {
  return new Date().toISOString().slice(0, 10);
}

function weekStartFor(date: string) {
  const value = new Date(`${date}T12:00:00`);
  const day = value.getDay();
  const diff = day === 0 ? -6 : 1 - day;
  value.setDate(value.getDate() + diff);
  return value.toISOString().slice(0, 10);
}

function shiftIsoDate(date: string, days: number) {
  const value = new Date(`${date}T12:00:00`);
  value.setDate(value.getDate() + days);
  return value.toISOString().slice(0, 10);
}

function recipeLeftover(overrides: Partial<RecipeLeftover> = {}): RecipeLeftover {
  return {
    id: "leftover-1",
    household_id: null,
    recipe_id: "recipe-1",
    title: "Test recipe",
    remaining_servings: 2,
    original_servings: 2,
    storage_location: "fridge",
    expires_on: null,
    status: "active",
    notes: null,
    calories_per_serving: 400,
    protein_g: 30,
    carbs_g: 35,
    fat_g: 12,
    fiber_g: 4,
    created_at: "2026-05-21T00:00:00Z",
    updated_at: "2026-05-21T00:00:00Z",
    ...overrides
  };
}

function externalSummary(): ExternalRecipeSummary {
  return {
    provider: "themealdb",
    external_id: "52772",
    name: "Teriyaki Chicken",
    category: "Chicken",
    area: "Japanese",
    thumbnail_url: null,
    source_url: null
  };
}

function externalDetail(): ExternalRecipeDetail {
  return {
    ...externalSummary(),
    instructions: ["Cook reviewed recipe"],
    ingredients: [{ name: "Chicken", measure: "500 g" }],
    youtube_url: null
  };
}
