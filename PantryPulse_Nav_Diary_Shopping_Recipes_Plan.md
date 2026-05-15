# PantryPulse — Navigation, Status Cleanup, Diary, Shopping List, and Recipes Plan

## Purpose

This continuation plan updates PantryPulse based on the latest UI direction:

- Move all developer/status visuals into `Settings > Status`
- Add `Diary` to the bottom navigation
- Keep the `+` add button centered and prominent
- Make the bottom navigation more symmetrical
- Implement shopping lists
- Implement recipes
- Prepare recipes for pantry-aware and goal-aware suggestions

---

# Updated Bottom Navigation

## New Navigation Layout

The bottom navigation should become:

```text
Today   Health   +   Diary   Settings
```

## Reasoning

This gives the app a more balanced layout:

```text
2 items left of +
2 items right of +
```

The `+` button remains the primary action.

## Navigation Roles

### Today

Home dashboard.

Should show:

- calorie progress
- macro summary
- today's meal summary
- goal highlights
- suggested next action

### Health

Health/wearable dashboard.

Should show:

- steps
- workouts
- weight
- provider sync status
- health trends

### +

Unified quick-add flow.

Should support:

- search food
- recent foods
- favorite foods
- barcode scan
- nutrition label scan
- quick add macros
- manual food entry

### Diary

Daily log/history screen.

Should show:

- meals logged today
- meal timeline
- previous days
- edit/delete logged foods
- copied meals
- macro totals by day
- future calendar-style food diary

### Settings

All secondary/admin/profile/settings features.

Should contain:

- Profile
- Goals
- Household
- Pantry
- Shopping Lists
- Recipes
- Privacy
- Theme
- Integrations
- Status
- Admin
- Data
- Logout

---

# Developer and Status Visual Cleanup

## Problem

The current UI still feels slightly developer-oriented because technical information appears too prominently.

## Solution

Move all technical/dev/status visuals into:

```text
Settings > Status
```

---

# Settings > Status

## Purpose

`Status` is the place for system health, deployment mode, API state, and debug-related information.

## Move These Items Into Status

Move the following out of the topbar/home/global UI:

```text
Local-only default message
Federation enabled/disabled indicator
Backend connection status
API health status
Current app mode
Current user role/admin indicator
OpenAPI docs link
Build/version information
Health provider availability
OCR availability
AI provider mode
Open Food Facts provider status
Docker/deployment mode info
```

## Status Page Sections

Recommended structure:

```text
Settings > Status
  Instance
  API
  Providers
  Privacy Mode
  Build
  Diagnostics
```

### Instance

Show:

- app mode
- registration mode
- federation state
- local-only/default behavior
- household mode

### API

Show:

- backend reachable/unreachable
- database reachable if exposed by backend health endpoint
- OpenAPI docs link
- latest healthcheck result

### Providers

Show:

- Open Food Facts status
- Health Connect status
- Samsung Health status
- Garmin status
- OCR status
- AI provider status
- Recipe provider status

### Privacy Mode

Show:

- what data is local
- what data can be shared
- what is never shared automatically
- current federation privacy state

### Build

Show:

- frontend version
- backend version
- build date if available
- commit hash if available

### Diagnostics

Show:

- refresh status button
- copy diagnostics button
- logs placeholder
- debug mode indicators

---

# Topbar Cleanup

## Topbar Should Show Only

```text
PantryPulse
Current page title
Optional small sync/status dot
```

## Topbar Should Not Show

```text
Logout
Admin role
Federation explanation
Local-only message
Theme selector
Debug info
Provider statuses
```

These belong in Settings.

---

# Diary Feature Plan

## Purpose

The Diary screen should be the user's food history and logged-meals center.

This separates:

```text
Today = dashboard
Diary = detailed log/history
+ = adding new entries
```

## MVP Diary Features

- show today's logged meals
- group entries by meal type/time
- show daily macro totals
- delete meal entries
- edit meal entries
- navigate to previous/next day
- copy day
- copy meal
- repeat meal

## Future Diary Features

- calendar view
- weekly food overview
- meal notes
- hunger/energy notes
- workout-day labels
- compare days
- export selected diary range

## Suggested Route

```text
/diary
```

or existing hash route:

```text
#diary
```

## Suggested Frontend Files

```text
frontend/src/pages/DiaryPage.tsx
frontend/src/features/diary/DiaryHeader.tsx
frontend/src/features/diary/DiaryDaySelector.tsx
frontend/src/features/diary/DiaryMealGroup.tsx
frontend/src/features/diary/DiaryEntryCard.tsx
frontend/src/features/diary/DiaryMacroSummary.tsx
frontend/src/features/diary/CopyMealActions.tsx
```

## Suggested Backend Support

Existing meal APIs may already cover part of this.

Add or confirm support for:

```text
GET    /api/meals/daily?date=YYYY-MM-DD
PATCH  /api/meals/{meal_id}
DELETE /api/meals/{meal_id}
POST   /api/meals/{meal_id}/copy
POST   /api/meals/copy-day
```

---

# Settings Structure Update

## Recommended Settings Sections

```text
Profile
Goals
Household
Pantry
Shopping Lists
Recipes
Privacy
Theme
Integrations
Status
Admin
Data
Logout
```

## Notes

- `Status` is for technical/dev visuals.
- `Admin` is for changing runtime settings.
- `Privacy` is for user-facing privacy controls.
- `Integrations` is for provider connections.
- `Data` is for import/export/delete.

---

# Shopping List Implementation Plan

## Purpose

Shopping lists should help users plan purchases based on:

- pantry needs
- planned recipes
- food logging habits
- household needs
- goal-compatible meals

## MVP Shopping List Features

- create shopping list
- add item manually
- add item from food database
- add item from recipe ingredients
- add item from pantry low-stock suggestion
- mark item as bought
- remove item
- edit quantity/unit
- household-shared list support
- convert bought item into pantry item

## Future Features

- recurring shopping lists
- store categories
- price tracking
- barcode check-off
- auto-generate list from planned meals
- auto-generate list from low pantry stock
- shopping list collaboration

## Backend Tables

Add migration:

```sql
CREATE TABLE shopping_lists (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users(id),
  household_id UUID REFERENCES households(id),
  name TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'active',
  visibility TEXT NOT NULL DEFAULT 'private',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE shopping_list_items (
  id UUID PRIMARY KEY,
  shopping_list_id UUID NOT NULL REFERENCES shopping_lists(id) ON DELETE CASCADE,
  food_id UUID REFERENCES foods(id),
  name TEXT NOT NULL,
  quantity NUMERIC,
  quantity_unit TEXT,
  checked BOOLEAN NOT NULL DEFAULT false,
  source TEXT NOT NULL DEFAULT 'manual',
  pantry_item_id UUID,
  recipe_id UUID,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

## Backend API

```text
GET    /api/shopping-lists
POST   /api/shopping-lists
GET    /api/shopping-lists/{list_id}
PATCH  /api/shopping-lists/{list_id}
DELETE /api/shopping-lists/{list_id}

POST   /api/shopping-lists/{list_id}/items
PATCH  /api/shopping-lists/{list_id}/items/{item_id}
DELETE /api/shopping-lists/{list_id}/items/{item_id}
POST   /api/shopping-lists/{list_id}/items/{item_id}/move-to-pantry
```

## Frontend Files

```text
frontend/src/features/shopping/
  ShoppingListOverview.tsx
  ShoppingListDetail.tsx
  ShoppingListItemForm.tsx
  ShoppingListItemRow.tsx
  MoveToPantryAction.tsx
```

## Settings Placement

Initial shopping list access can live under:

```text
Settings > Shopping Lists
```

Later, if heavily used, it can become a Today card or dedicated navigation item.

---

# Recipes Implementation Plan

## Purpose

Recipes should support:

- personal recipes
- household recipes
- imported recipes
- pantry-aware recipe suggestions
- goal-aware meal suggestions
- recipe-to-shopping-list workflows

## Current State

The project already has household recipe foundations.

The next step is to expand recipes into a proper feature domain instead of only a household subfeature.

---

# Recipe MVP Features

- create recipe manually
- add structured ingredients
- set serving count
- estimate macros per serving
- save recipe as private or household-shared
- log one serving as a meal
- add missing ingredients to shopping list
- match recipe ingredients against pantry items

## Future Features

- import external recipes
- TheMealDB provider
- pantry-based recipe discovery
- goal-aware portion sizing
- planned meals
- batch cooking support
- leftover tracking

---

# Recipe Database Expansion

## Recipes Table

If existing household recipe table is too simple, add or migrate toward:

```sql
CREATE TABLE recipes (
  id UUID PRIMARY KEY,
  user_id UUID NOT NULL REFERENCES users(id),
  household_id UUID REFERENCES households(id),
  external_provider TEXT,
  external_id TEXT,
  name TEXT NOT NULL,
  description TEXT,
  servings NUMERIC NOT NULL DEFAULT 1,
  instructions TEXT,
  visibility TEXT NOT NULL DEFAULT 'private',
  calories_per_serving NUMERIC,
  protein_per_serving NUMERIC,
  carbs_per_serving NUMERIC,
  fat_per_serving NUMERIC,
  fiber_per_serving NUMERIC,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

## Recipe Ingredients Table

```sql
CREATE TABLE recipe_ingredients (
  id UUID PRIMARY KEY,
  recipe_id UUID NOT NULL REFERENCES recipes(id) ON DELETE CASCADE,
  food_id UUID REFERENCES foods(id),
  name TEXT NOT NULL,
  amount NUMERIC,
  unit TEXT,
  optional BOOLEAN NOT NULL DEFAULT false,
  matched_pantry_item_id UUID,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

---

# Recipe API

```text
GET    /api/recipes
POST   /api/recipes
GET    /api/recipes/{recipe_id}
PATCH  /api/recipes/{recipe_id}
DELETE /api/recipes/{recipe_id}

POST   /api/recipes/{recipe_id}/ingredients
PATCH  /api/recipes/{recipe_id}/ingredients/{ingredient_id}
DELETE /api/recipes/{recipe_id}/ingredients/{ingredient_id}

POST   /api/recipes/{recipe_id}/log
POST   /api/recipes/{recipe_id}/add-missing-to-shopping-list
GET    /api/recipes/{recipe_id}/pantry-match
GET    /api/recipes/suggestions
```

---

# Recipe Provider Readiness

## Provider Abstraction

Do not hardcode only TheMealDB.

Create an abstraction:

```rust
trait RecipeProvider {
    async fn search_by_ingredient(&self, ingredient: &str) -> Result<Vec<ExternalRecipe>>;
    async fn search_by_name(&self, query: &str) -> Result<Vec<ExternalRecipe>>;
    async fn get_recipe(&self, provider_recipe_id: &str) -> Result<ExternalRecipeDetail>;
}
```

## Provider Types

```text
local
household
themealdb
future_custom
```

## TheMealDB Readiness

Add provider slot for:

```text
TheMealDB
```

Expected capabilities:

- search by ingredient
- search by recipe name
- get recipe details
- import recipe into local database

## External Recipe API

```text
GET  /api/recipes/external/search?provider=themealdb&q=chicken
GET  /api/recipes/external/{provider}/{external_id}
POST /api/recipes/external/{provider}/{external_id}/import
```

---

# Pantry-Aware Recipes

Recipes should eventually use pantry availability.

## Pantry Match Logic

For each recipe:

```text
available ingredients
missing ingredients
partial matches
quantity gaps
possible substitutions later
```

## Suggested API

```text
GET /api/recipes/{recipe_id}/pantry-match
```

Example response:

```json
{
  "recipe_id": "uuid",
  "available": [
    { "ingredient": "eggs", "pantry_item_id": "uuid", "enough_quantity": true }
  ],
  "missing": [
    { "ingredient": "rice", "needed": 200, "unit": "g" }
  ]
}
```

---

# Goal-Aware Recipe Suggestions

Recipe suggestions should consider:

- user's calorie goal
- remaining calories today
- protein target
- carb/fat balance
- meal type
- serving size
- household members
- available pantry items

## Suggested API

```text
GET /api/recipes/suggestions?meal_type=dinner
```

## Suggestion Output Should Include

```text
recipe
available ingredients
missing ingredients
estimated macros
goal fit score
suggested serving size
reasoning summary
```

Example:

```text
Chicken rice bowl
Good fit: high protein, within remaining calories, most ingredients available.
Suggested serving: 1.2 portions.
```

---

# Pantry Dependency

Recipes work best if pantry exists.

Therefore recommended order:

```text
1. Shopping list foundation
2. Pantry foundation
3. Recipes expansion
4. Recipe provider abstraction
5. Goal-aware suggestions
```

However, shopping lists and recipes can start with manual items before pantry is complete.

---

# Open Food Facts Readiness

The app must remain ready for Open Food Facts.

## Food Provider Abstraction

Use a backend provider interface:

```rust
trait FoodProvider {
    async fn lookup_barcode(&self, barcode: &str) -> Result<Option<ExternalFood>>;
    async fn search_foods(&self, query: &str) -> Result<Vec<ExternalFood>>;
}
```

## Provider Order

```text
local_user
local_household
local_instance
open_food_facts
manual
```

## Food Source Metadata

Foods imported from Open Food Facts should store:

```text
source
source_id
barcode
source_updated_at
imported_at
```

## Required Behavior

- preview before import
- save local copy after confirmation
- do not rely on Open Food Facts every time
- cache barcode results
- allow local corrections

---

# Updated Development Phases

## Phase 1 — Navigation and Status Cleanup

Status: implemented in the current frontend.

### Goals

- Add Diary nav item
- Keep `+` centered/prominent
- Move all dev/status visuals into `Settings > Status`
- Keep topbar clean
- Preserve existing functionality

### Deliverables

- Updated route type
- Diary page shell
- Settings > Status page
- Simplified topbar
- Updated bottom nav

---

## Phase 2 — Diary Implementation

Status: partially implemented. The current Diary screen supports day navigation, daily totals, grouped meal history, and deletion through existing meal APIs. Edit, copy meal, repeat meal, and copy-day still need backend support.

### Goals

- Create proper diary screen
- Show daily logs
- Add previous/next day navigation
- Support edit/delete entries
- Support copy meal/day foundations

### Deliverables

- DiaryPage
- Diary feature components
- API client additions if needed

---

## Phase 3 — Settings Restructure

Status: mostly implemented. Settings now includes Profile, Goals, Household, Pantry, Shopping, Recipes, Theme, Status, Admin, and Data sections. Privacy and Integrations are still upcoming feature sections.

### Goals

- Make Settings a real sectioned area
- Add Status
- Add Shopping Lists placeholder
- Add Recipes section
- Keep Goals/Household/Admin inside Settings

### Deliverables

- Settings sections
- Feature entry cards
- Better organization

---

## Phase 4 — Shopping List Implementation

Status: mostly implemented. The current backend stores encrypted private and household shopping lists plus encrypted item details, with APIs for list CRUD and item add/update/delete/check-off. The frontend exposes Settings > Shopping for creating lists, adding manual or food-based items, checking items off, editing quantity/unit, removing items, and moving purchased items into pantry inventory. Recipe missing-ingredient import is implemented from the Recipes screen. Low-stock suggestions and richer collaboration remain upcoming.

### Goals

- Add shopping list backend
- Add shopping list frontend
- Support household lists
- Support moving bought items to pantry later

### Deliverables

- migration
- API routes
- frontend UI
- API docs update

---

## Phase 5 — Pantry Foundation

Status: foundation implemented. The backend stores encrypted private and household pantry item payloads, exposes pantry CRUD APIs, supports converting shopping list items into pantry entries, and provides pantry matching helpers for recipes. The frontend exposes Settings > Pantry with item creation, low-stock markers, expiration markers, status changes, edits, and deletion.

### Goals

- Add pantry items
- Support foods/barcodes as pantry items
- Prepare pantry matching for recipes

### Deliverables

- migration
- API routes
- frontend UI
- pantry matching helpers

---

## Phase 6 — Recipes Implementation

Status: foundation implemented. Recipes now have a first-class encrypted private/household model, pantry-aware ingredient matching, pantry-ready highlighting, recipe meal logging with pantry consumption, and missing-ingredient shopping list actions. Rich recipe editing, imports, and advanced unit conversion remain upcoming.

### Goals

- Expand recipes into full domain
- Add structured ingredients
- Add log recipe as meal
- Add missing ingredients to shopping list

### Deliverables

- recipe migration
- API routes
- frontend UI
- shopping-list integration

---

## Phase 7 — External Recipe Providers

Status: foundation implemented. The backend exposes provider status, external search, detail review, and import endpoints. The first provider is TheMealDB using its V1 API. The frontend supports searching, reviewing ingredients, choosing private/household visibility, and importing external recipes into encrypted local recipes.

### Goals

- Add provider abstraction
- Add TheMealDB-compatible provider slot
- Add external search/import flow

### Deliverables

- recipe provider interface
- TheMealDB provider implementation
- external search UI
- recipe import UI

---

## Phase 8 — Pantry and Goal-Aware Suggestions

### Goals

- Suggest recipes from pantry contents
- Score recipes against goals
- Suggest portion sizes
- Add missing ingredients to shopping list

### Deliverables

- suggestion API
- suggestion UI
- goal-fit scoring
- pantry-match scoring

---

# Updated Codex Prompt

```text
You are continuing development of the existing PantryPulse project.

Do not rewrite the project from scratch.

Current direction:
- The UI is cleaner, but all developer/status visuals should move into Settings > Status.
- Bottom navigation should become:
  Today, Health, +, Diary, Settings.
- The + button remains the primary quick-add action and should be slightly larger than the other nav icons.
- Diary should sit to the right of the + button to make the navigation more symmetrical.

Phase 1:
1. Add Diary to the bottom nav.
2. Keep + centered/prominent.
3. Move all developer/status visuals into Settings > Status.
4. Remove technical/status clutter from the topbar and main dashboard.
5. Keep logout inside Settings.
6. Preserve all current functionality.

Settings should include:
- Profile
- Goals
- Household
- Pantry
- Shopping Lists
- Recipes
- Privacy
- Theme
- Integrations
- Status
- Admin
- Data
- Logout

Settings > Status should include:
- app mode
- local-only/federation status
- backend/API status
- provider availability
- OpenAPI docs link
- version/build info
- diagnostics
- OCR/AI/Open Food Facts status

Diary:
- Add a Diary page.
- Show daily logged meals.
- Support previous/next day navigation.
- Support delete/edit meal entries if backend already allows it.
- Prepare for copy meal/copy day.

Shopping Lists:
- Implement shopping list data model and API.
- Support manual items.
- Support food-linked items.
- Support household-shared lists.
- Support checked/bought state.
- Prepare move-to-pantry behavior.

Recipes:
- Expand recipes into a full domain.
- Support personal and household recipes.
- Support structured ingredients.
- Support servings and macro estimates.
- Support logging a recipe as a meal.
- Support adding missing recipe ingredients to shopping list.
- Add provider abstraction for future external providers such as TheMealDB.
- Do not hardcode the app only to TheMealDB.

Recipe suggestions:
- Prepare pantry-aware recipe matching.
- Prepare goal-aware recipe suggestions.
- Suggestions should consider pantry contents, missing ingredients, remaining daily calories/macros, serving size, and household context.

Open Food Facts:
- Keep backend ready for Open Food Facts barcode lookup.
- Imported foods must use preview-before-save.
- Store source metadata.
- Cache imported foods locally.
- Allow local corrections.

Do not:
- Add too many nav items.
- Put dev/status visuals on the main dashboard.
- Remove existing privacy behavior.
- Remove Docker support.
- Remove Rust backend.
- Hardcode one recipe provider in a way that blocks future providers.
- Auto-share household/private data.

Priorities:
1. UI clarity
2. Mobile usability
3. Maintainability
4. Fast logging
5. Shopping/recipe readiness
6. Pantry-aware planning
7. Privacy
```

---

# Final Recommendation

The next best implementation order is:

```text
1. Navigation update
2. Settings > Status cleanup
3. Diary page
4. Settings restructuring
5. Shopping list backend + UI
6. Pantry foundation
7. Recipes full-domain expansion
8. TheMealDB-style provider support
9. Pantry-aware and goal-aware suggestions
```

This keeps the UI cleaner while preparing PantryPulse to grow naturally into meal planning, pantry tracking, shopping assistance, and recipe suggestions.
