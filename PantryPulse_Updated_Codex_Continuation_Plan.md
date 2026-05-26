# PantryPulse — Updated Codex Continuation Plan

## Purpose

This document is an updated continuation plan for the current PantryPulse project state.

The project has now grown from a prototype into a substantial self-hosted food, pantry, recipe, shopping, health, and household platform. The next phase should focus less on adding new feature domains and more on:

- maintainability
- UI/UX polish
- visual hierarchy
- onboarding
- core flow refinement
- testing
- file/module cleanup
- production readiness

---

# Current High-Level Status

Estimated current state:

```text
MVP readiness: ~75–85%
Full long-term vision: ~50–60%
```

The app now has:

- React + TypeScript + Vite frontend
- Rust + Axum backend
- PostgreSQL database
- Docker Compose deployment
- Auth and first-user-admin behavior
- Account invitations
- Auth/rate-limit foundations
- Foods
- Meals
- Goals
- Health integrations foundation
- OCR
- AI provider foundations
- Barcode support
- Open Food Facts readiness
- Pantry
- Shopping lists
- Recipes
- TheMealDB-style external recipe provider support
- Household features
- Admin and Status sections
- Light/dark/OLED themes
- Mobile-first navigation
- Documentation suite

Current bottom navigation:

```text
Today | Health | + | Diary | Settings
```

This is the correct navigation direction and should be preserved.

---

# Main Current Assessment

## Strongest Areas

The strongest part of the project is the domain model.

The app now has coherent, connected domains:

```text
foods
meals
diary
goals
health
pantry
shopping
recipes
households
admin
status
privacy
```

This is the hardest part of a project like this and should be protected from unnecessary rewrites.

## Weakest Areas

The weakest areas are now:

```text
visual polish
file size growth
UI hierarchy
onboarding
empty states
testing coverage
large backend API modules
large frontend feature views
```

The project should not keep adding major new features until the existing flows are easier to maintain and nicer to use.

---

# Immediate Codex Priorities

## Priority 1 — Do Not Rewrite

Codex must continue the existing codebase.

Do not:

- rewrite the app from scratch
- replace the Rust backend
- replace the React frontend
- remove Docker support
- remove privacy-first behavior
- remove existing domains
- flatten the architecture

---

# Priority 2 — Split Oversized Files

Several files have become too large and should be split before more feature development.

## Backend Risk Files

Likely large backend modules:

```text
backend/src/api/recipes.rs
backend/src/api/account.rs
backend/src/api/health.rs
backend/src/api/foods.rs
backend/src/api/households.rs
```

## Frontend Risk Files

Likely large frontend files:

```text
frontend/src/pages/SettingsPage.tsx
frontend/src/features/recipes/RecipesView.tsx
frontend/src/features/health/HealthView.tsx
frontend/src/features/households/HouseholdView.tsx
frontend/src/features/shopping/ShoppingListsView.tsx
frontend/src/features/pantry/PantryView.tsx
```

## Backend Target Structure

Move toward:

```text
backend/src/
  api/
  services/
  repositories/
  providers/
  models/
  dto/
  validators/
```

## Suggested Backend Split

For recipes:

```text
backend/src/api/recipes.rs
backend/src/services/recipes/
  mod.rs
  recipe_service.rs
  pantry_matcher.rs
  external_importer.rs
  shopping_bridge.rs
  meal_logger.rs
backend/src/providers/recipes/
  mod.rs
  themealdb.rs
  local.rs
backend/src/repositories/recipes.rs
```

For foods:

```text
backend/src/api/foods.rs
backend/src/services/foods/
  mod.rs
  food_lookup.rs
  barcode_lookup.rs
  open_food_facts_import.rs
backend/src/providers/foods/
  mod.rs
  open_food_facts.rs
  local.rs
backend/src/repositories/foods.rs
```

For health:

```text
backend/src/api/health.rs
backend/src/services/health/
  mod.rs
  sync.rs
  samples.rs
  providers.rs
backend/src/providers/health/
  mod.rs
  mock.rs
  garmin.rs
  samsung.rs
  health_connect.rs
```

Do not change API behavior while splitting unless required.

---

# Priority 3 — Frontend Component Split

The frontend should continue moving to feature-based components.

## Settings

Split `SettingsPage.tsx` into:

```text
frontend/src/pages/SettingsPage.tsx
frontend/src/features/settings/
  SettingsNav.tsx
  SettingsSectionCard.tsx
  ProfileSettings.tsx
  GoalSettings.tsx
  HouseholdSettings.tsx
  PantrySettings.tsx
  ShoppingSettings.tsx
  RecipeSettings.tsx
  PrivacySettings.tsx
  ThemeSettings.tsx
  IntegrationSettings.tsx
  StatusSettings.tsx
  AdminSettings.tsx
  DataSettings.tsx
  LogoutSettings.tsx
```

## Recipes

Split `RecipesView.tsx` into:

```text
frontend/src/features/recipes/
  RecipesView.tsx
  RecipeList.tsx
  RecipeCard.tsx
  RecipeDetail.tsx
  RecipeForm.tsx
  RecipeIngredientEditor.tsx
  RecipeImportPanel.tsx
  RecipeSuggestionPanel.tsx
  PantryMatchPanel.tsx
  AddMissingToShoppingListButton.tsx
  LogRecipeAsMealButton.tsx
```

## Health

Split `HealthView.tsx` into:

```text
frontend/src/features/health/
  HealthView.tsx
  HealthSummaryCards.tsx
  HealthMetricCard.tsx
  HealthProviderConnectionPrompt.tsx
  HealthTrendPanel.tsx
  HealthSyncPanel.tsx
```

Important:

Technical provider diagnostics should stay in:

```text
Settings > Status
Settings > Admin
```

The Health page should focus on user health data only.

---

# Priority 4 — Design System Cleanup

The UI is cleaner than before, but still visually flat.

Codex should introduce a consistent design system.

## Define UI Hierarchy

Create clear levels:

### Primary Surfaces

Used for the most important content.

Examples:

```text
Today calorie hero
Main macro progress
Primary add action
Current goal progress
```

### Secondary Surfaces

Used for supporting information.

Examples:

```text
Meal summaries
Settings rows
Recipe cards
Shopping list items
Pantry items
```

### Tertiary Surfaces

Used for technical or low-priority information.

Examples:

```text
Diagnostics
Provider metadata
Build info
Admin details
```

## Visual Requirements

Use:

```text
larger border radius
more spacing
clear button hierarchy
fewer borders
stronger headings
less dense text
more empty space
consistent card styles
consistent icon sizes
consistent section headers
```

Recommended card radius:

```text
16px–24px
```

---

# Priority 5 — Today Page Polish

The Today page is the main home screen.

It should feel alive, focused, and useful.

## Today Should Prioritize

```text
calories
protein
remaining targets
logged meals
next likely action
goal progress
```

## Recommended Today Layout

```text
Today
[Calorie hero card]
[Protein] [Carbs] [Fat]
[Logged today]
[Suggested next action]
[Goal summary]
```

## Avoid

```text
too many equal cards
developer/status info
raw provider diagnostics
role labels
dense technical text
```

---

# Priority 6 — Add Flow Polish

The `+` button is the most important interaction.

It should feel fast and instant.

## Required Add Flow

The `+` button should open a focused quick-add sheet/modal.

Primary actions:

```text
Search food
Barcode scan
Nutrition label scan
Quick macros
Manual food
Recent foods
Favorites
```

## UX Requirements

- fewer words
- larger buttons
- thumb-friendly layout
- obvious primary action
- fast path to logging
- no technical/provider clutter
- barcode and OCR states clearly shown

## Barcode

Barcode scanning should work without AI.

## Nutrition Label Scan

Nutrition label OCR should work without AI if possible.

AI can improve parsing later, but it should not be required for the MVP scanning flow.

---

# Priority 7 — Diary Polish

Diary should be the detailed food history screen.

## Diary Should Include

```text
daily meal timeline
previous/next day navigation
daily macro totals
edit/delete logged meals
copy meal
copy day
```

## Future Diary Enhancements

```text
calendar view
weekly overview
meal notes
energy/hunger notes
export date range
```

---

# Priority 8 — Status/Admin Cleanup

## Normal User UI

Normal users should not see:

```text
role labels
admin/user badges
developer diagnostics
provider technical status
first-user-admin wording
internal deployment details
```

## Settings > Status

Should contain:

```text
app mode
local-only/federation status
backend/API status
provider availability
Open Food Facts status
TheMealDB status
OCR status
AI status
Health Connect/Samsung/Garmin status
OpenAPI docs link
build/version info
diagnostics
```

## Settings > Admin

Admins should see deeper operational controls:

```text
runtime settings
provider configuration status
registration settings
federation settings
feature flags
diagnostics
```

Provider status should appear here too, with admin-only detail.

---

# Priority 9 — Registration Wording

User-facing registration should say:

```text
User registration
```

Do not show:

```text
First user admin registration
First account becomes admin
Admin registration
```

The backend first-user-admin behavior should remain unchanged.

---

# Priority 10 — Onboarding and Empty States

The app needs better first-run experience.

## Add Onboarding

For a new user, guide them through:

```text
create account
set goals
add first food
scan barcode
create household or skip
choose theme
connect health provider or skip
```

## Empty States Needed

Add friendly empty states for:

```text
no foods
no meals today
no diary entries
no pantry items
no shopping lists
no recipes
no household
no connected providers
no OCR drafts
```

Each empty state should include a clear action.

Example:

```text
No meals logged today.
Tap + to add your first meal.
```

---

# Priority 11 — Testing

The project is now large enough that tests are important.

## Backend Tests

Add tests for:

```text
auth registration/login
first-user-admin behavior
rate limiting
food creation/search
barcode lookup
Open Food Facts import
meal logging
daily diary summaries
goal updates
pantry matching
shopping list item conversion
recipe creation
recipe ingredient handling
recipe logging as meal
adding missing recipe ingredients to shopping list
provider status permissions
admin-only endpoints
```

## Frontend Tests

Add tests for:

```text
navigation
theme switching
settings visibility
normal user role hiding
admin panel visibility
add flow buttons
diary rendering
empty states
recipe cards
shopping list interactions
pantry item rendering
```

---

# Priority 12 — Documentation Updates

After each phase, Codex must update:

```text
README.md
PROGRESS.md
CHANGELOG.md
API.md
ARCHITECTURE.md
SECURITY.md
DEPLOYMENT.md
DOCKER.md
```

## PROGRESS.md Should Include

```text
completed work
remaining work
known issues
technical debt
API changes
database changes
frontend refactors
backend refactors
test coverage added
```

---

# Updated Development Phases

## Phase 1 — Stabilize and Verify

### Goals

- Ensure Docker build works
- Ensure frontend build works
- Ensure backend build works
- Run existing tests
- Fix immediate regressions

### Deliverables

- Working `docker compose up --build`
- Passing frontend build
- Passing backend build
- Updated PROGRESS.md

---

## Phase 2 — File Split and Maintainability

### Goals

- Split oversized frontend files
- Split oversized backend modules
- Preserve API behavior
- Improve feature boundaries

### Deliverables

- Smaller frontend components
- Backend services/repositories/providers
- Updated architecture docs

---

## Phase 3 — Design System Pass

### Goals

- Create consistent card/button/input styles
- Improve spacing
- Improve visual hierarchy
- Strengthen light/dark/OLED consistency

### Deliverables

- UI primitives
- consistent cards
- consistent buttons
- clear primary/secondary/tertiary surfaces

---

## Phase 4 — Core UX Polish

### Goals

- Improve Today
- Improve Add flow
- Improve Diary
- Improve Settings

### Deliverables

- Better Today dashboard
- Faster add flow
- Better diary experience
- Cleaner settings sections

---

## Phase 5 — Status/Admin/Privacy Cleanup

### Goals

- Remove role visibility from normal users
- Move provider diagnostics to Status/Admin
- Keep Health focused on health data
- Keep registration wording clean

### Deliverables

- Settings > Status finalized
- Settings > Admin provider status
- normal user UI cleaned
- role visibility restricted

---

## Phase 6 — Onboarding and Empty States

### Goals

- Add first-run onboarding
- Add empty states across app
- Add clear next actions

### Deliverables

- onboarding flow
- empty state components
- new-user experience improved

---

## Phase 7 — Test Coverage

### Goals

- Add backend tests
- Add frontend tests
- Cover core flows

### Deliverables

- auth tests
- food/meal tests
- recipe/pantry/shopping tests
- UI visibility tests
- provider status permission tests

---

## Phase 8 — Production Readiness Pass

### Goals

- Improve errors
- Improve validation
- Improve logging
- Improve docs
- Review security

### Deliverables

- better error messages
- validation improvements
- deployment docs verified
- security docs updated

---

# Codex Continuation Prompt

```text
You are continuing development of the existing PantryPulse project.

Do not rewrite the project from scratch.

Current state:
- React + TypeScript + Vite frontend.
- Rust + Axum backend.
- PostgreSQL migrations.
- Docker Compose deployment.
- Auth, invitations, rate limits, foods, meals, diary, goals, health, OCR, AI, barcode, Open Food Facts readiness, pantry, shopping lists, recipes, household features, admin/status, and light/dark/OLED themes already exist.
- Bottom navigation is Today | Health | + | Diary | Settings.
- This navigation should remain.

Primary objective:
Improve maintainability and product polish before adding more major feature domains.

Immediate priorities:
1. Verify builds/tests.
2. Split oversized files.
3. Improve design system and visual hierarchy.
4. Polish Today, + Add flow, Diary, and Settings.
5. Move provider diagnostics into Settings > Status and Settings > Admin.
6. Keep Health focused on health metrics.
7. Hide role visibility from normal users.
8. Ensure registration says User registration, not first-user-admin registration.
9. Add onboarding and empty states.
10. Add backend and frontend tests.

Important rules:
- Do not remove Docker.
- Do not remove Rust backend.
- Do not remove React frontend.
- Do not expose roles to normal users.
- Do not expose provider diagnostics to normal users outside safe Status summaries.
- Do not put developer visuals on the main dashboard.
- Do not add more bottom nav items.
- Do not auto-share private data.
- Do not rewrite working feature domains.

Frontend refactor:
- Split SettingsPage, RecipesView, HealthView, HouseholdView, ShoppingListsView, PantryView into smaller components.
- Keep feature folders organized.
- Reuse UI primitives.
- Add stronger empty states.

Backend refactor:
- Split large API modules into api/services/repositories/providers/models/dto layers.
- Start with recipes, foods, health, account, and households.
- Keep API behavior compatible unless a change is explicitly documented.

Design:
- Define primary, secondary, tertiary surfaces.
- Improve spacing, card hierarchy, button hierarchy, and mobile usability.
- Preserve light/dark/OLED modes.

Testing:
- Add tests for auth, first-user-admin behavior, rate limits, foods, barcode lookup, meals, diary, goals, pantry, shopping lists, recipes, provider status permissions, and admin-only endpoints.

Documentation:
Update README.md, PROGRESS.md, CHANGELOG.md, API.md, ARCHITECTURE.md, SECURITY.md, DEPLOYMENT.md, and DOCKER.md after relevant changes.

Priorities:
1. Stability
2. Maintainability
3. UI clarity
4. Mobile usability
5. Privacy
6. Core flow polish
7. Test coverage
```

---

# Final Recommendation

Do not add another major domain yet.

The next best step is:

```text
stabilize
split large files
polish UI hierarchy
clean normal-user experience
add onboarding
add tests
```

After that, continue improving:

```text
pantry-aware recipes
goal-aware meal suggestions
shopping list automation
health provider integrations
```
