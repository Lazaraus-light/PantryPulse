import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ExternalRecipeDetail, ExternalRecipeSummary, Recipe } from "../../types";
import { RecipesView } from "./RecipesView";

const apiMock = vi.hoisted(() => ({
  recipes: vi.fn(),
  recipeSuggestions: vi.fn(),
  shoppingLists: vi.fn(),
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
    apiMock.externalRecipeProviders.mockResolvedValue([{ id: "themealdb", name: "TheMealDB", enabled: true, status: "available" }]);
    apiMock.updateRecipe.mockResolvedValue(recipe({ calories_per_serving: 450 }));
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
    const recipeCard = screen.getByText("Test recipe").closest("article");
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
