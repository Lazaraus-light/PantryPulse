# PantryPulse — 2-Week Invite-Only Test User Plan for Codex

## Purpose

This plan prepares PantryPulse for invite-only test users within 2 weeks.

The app is already approaching MVP. The next work should focus on:

- invite-only readiness
- stability
- privacy
- user onboarding
- clean core flows
- goal-aware guidance
- pantry/recipe/shopping usefulness
- backup and restore confidence
- testability
- documentation

Do not add broad new feature domains beyond the current scope. Instead, connect the existing domains so PantryPulse serves its purpose better.

---

# Current Product Direction

PantryPulse should not just be a calorie tracker.

It should become:

```text
Food logging
+ Goals
+ Pantry
+ Recipes
+ Shopping lists
+ Health data
+ Household support
```

working together.

The core user value should be:

```text
"What should I eat, what do I have, what do I need to buy, and how does it fit my goals?"
```

---

# 2-Week Test User Goal

## Target Outcome

At the end of 2 weeks, PantryPulse should be usable by a small group of invited testers.

The app does not need to be fully polished or feature-complete, but it must be:

- stable enough to run
- understandable to new users
- safe/private by default
- useful for daily food logging
- usable on phone-sized screens
- invite-only
- documented for deployment and testing
- easy to back up or export

---

# MVP/Beta Scope Rule

## Build Beta-Lite Versions First

Some requested features are valuable but large.

For the 2-week test version, implement lightweight versions:

```text
Goal-aware daily guidance: beta-lite
Pantry health score: beta-lite
Meal planning calendar: beta-lite
Smart shopping generation: beta-lite
Weekly review: beta-lite
Food quality tags: beta-lite
Use what's expiring: beta-lite
Ingredient substitutions: placeholder/beta-lite
Backup/restore UI: export-first, restore if feasible
```

Avoid full advanced automation until after test users provide feedback.

---

# Must-Have Before Invite-Only Test

## 1. Invite-Only Access

The app must be invite-only.

Required:

- public registration disabled by default
- first activated user remains admin
- admin can create invites
- invite codes expire
- invite codes can be revoked
- invite codes have usage limits
- normal users do not see roles
- registration screen says `User registration`

Recommended env:

```env
ALLOW_PUBLIC_REGISTRATION=false
REGISTRATION_MODE=invite_only
```

## 2. Stable Docker Deployment

Required:

```text
docker compose up --build
```

must work reliably.

Required docs:

```text
DEPLOYMENT.md
DOCKER.md
.env.example
README.md
```

## 3. Clean Normal User UI

Normal users should not see:

```text
role labels
admin/user badges
developer diagnostics
provider technical status
first-user-admin wording
internal deployment details
```

Developer/provider details belong in:

```text
Settings > Status
Settings > Admin
```

## 4. Core Food Logging

Must work:

- manual food entry
- search foods
- recent/favorite foods
- barcode scan
- Open Food Facts lookup
- preview before import
- log meal
- edit/delete meal
- diary view
- macro totals

## 5. Privacy and Data Safety

Must work:

- local-only status visible in Settings
- export user data
- delete account placeholder or working implementation
- admin can see operational status
- normal users cannot see admin details
- no private household data shared automatically

---

# New Features To Add Before Test Users

These are the requested additions, adapted for the 2-week beta timeline.

---

# Feature 1 — Goal-Aware Daily Guidance

## Purpose

Answer:

```text
What should I eat next?
```

## Beta-Lite Implementation

Use existing data:

- daily macro totals
- user goals
- foods
- recipes
- pantry items if available

Show a simple card on Today:

```text
Remaining today:
Calories: 820
Protein: 74g
Carbs: 38g
Fat: 25g

Suggested next options:
- High-protein meal
- Recipe from pantry
- Quick manual add
```

## Suggested UI Location

```text
Today > "What fits today?"
```

## Suggested Backend Logic

Create a lightweight recommendation service:

```text
remaining_macros = goal_targets - current_daily_totals
candidate_foods = favorites + recent foods + recipes + pantry-compatible recipes
score candidates by protein/calorie fit and missing macro gaps
```

## Suggested API

```text
GET /api/guidance/today
```

Example response:

```json
{
  "remaining": {
    "calories": 820,
    "protein": 74,
    "carbs": 38,
    "fat": 25
  },
  "suggestions": [
    {
      "type": "recipe",
      "title": "Chicken rice bowl",
      "reason": "High protein and fits remaining calories",
      "estimated_calories": 610,
      "estimated_protein": 48
    }
  ]
}
```

## Acceptance Criteria

- Shows remaining daily targets
- Shows 1–5 useful suggestions
- Does not require AI
- Does not auto-log food
- Allows user to open/log suggestion manually

---

# Feature 2 — Pantry Health / Readiness Score

## Purpose

Make pantry useful, not just a list.

## Beta-Lite Implementation

Add a simple pantry score based on:

- number of usable pantry items
- number of expiring-soon items
- presence of protein sources
- presence of carb staples
- presence of vegetables/fruit if tagged
- low-stock markers

## Suggested UI Location

```text
Settings > Pantry
Today card optional
```

## Example

```text
Pantry readiness: 72%

Needs attention:
- 3 items expiring soon
- Low protein options
- Rice is low stock
```

## Suggested API

```text
GET /api/pantry/score
```

## Acceptance Criteria

- Score is understandable
- Explains why score is high/low
- Does not claim medical or nutrition authority
- Links to pantry items needing attention

---

# Feature 3 — Use What's Expiring

## Purpose

Reduce waste and connect pantry to recipes.

## Beta-Lite Implementation

Show:

```text
Expiring soon:
- chicken, 2 days
- spinach, 1 day

Suggested:
- recipes using these ingredients
- add to shopping list if complementary ingredients are missing
```

## Suggested UI Locations

```text
Today
Pantry
Recipes
```

## Suggested API

```text
GET /api/pantry/expiring-soon
GET /api/recipes/suggestions?reason=expiring
```

## Acceptance Criteria

- Uses pantry expiry dates
- Shows items expiring within configurable days
- Links to recipe suggestions
- Does not require AI

---

# Feature 4 — Smart Shopping Generation

## Purpose

Connect shopping lists to pantry, recipes, and meal planning.

## Beta-Lite Implementation

Add buttons:

```text
Generate from meal plan
Generate from selected recipes
Generate from low-stock pantry
Generate from missing recipe ingredients
```

## Required First Version

At minimum:

- selected recipe -> missing ingredients -> shopping list
- low-stock pantry items -> shopping list
- expiring items can suggest complementary recipe ingredients

## Suggested API

```text
POST /api/shopping-lists/generate
```

Request:

```json
{
  "source": "recipes",
  "recipe_ids": ["uuid"],
  "household_id": "uuid"
}
```

## Acceptance Criteria

- Preview generated list before save
- User confirms before creating list
- Duplicates are merged
- Quantities are editable

---

# Feature 5 — Meal Planning Calendar

## Purpose

Connect recipes, diary, and shopping.

## Beta-Lite Implementation

Add a simple 7-day meal plan.

Meal slots:

```text
Breakfast
Lunch
Dinner
Snack
```

## Suggested UI Location

```text
Settings > Recipes
or
Settings > Meal Planning
```

Do not add a new bottom nav item.

## Suggested API

Existing meal plan tables may already exist. If not, use:

```text
GET    /api/meal-plans?start=YYYY-MM-DD&end=YYYY-MM-DD
POST   /api/meal-plans
PATCH  /api/meal-plans/{id}
DELETE /api/meal-plans/{id}
POST   /api/meal-plans/generate-shopping-list
```

## Acceptance Criteria

- User can add recipe or manual meal to a day/slot
- User can generate shopping list from plan
- User can log planned meal into diary
- Simple weekly layout works on mobile

---

# Feature 6 — Weekly Review

## Purpose

Give users a reason to return and understand progress.

## Beta-Lite Implementation

Add a weekly review card.

Show:

```text
Protein target hit: 5/7 days
Calories adherence: 92%
Steps adherence: 101%
Weight trend: -0.3 kg
Most logged meal:
Most used recipe:
```

## Suggested UI Location

```text
Today
Diary
Settings > Profile
```

## Suggested API

```text
GET /api/reviews/weekly?week=YYYY-WW
```

## Acceptance Criteria

- Works without health provider connected
- Shows unavailable data gracefully
- Does not make medical claims
- Encourages continued use

---

# Feature 7 — Food Quality Tags

## Purpose

Improve search, suggestions, recipes, and meal planning.

## Beta-Lite Tags

Add basic tags:

```text
High protein
High fiber
Low calorie
Vegetarian
Vegan
Budget friendly
Quick meal
Pantry staple
Protein source
Carb source
Fat source
Vegetable
Fruit
Dairy
```

## Suggested Usage

Tags can apply to:

```text
foods
recipes
pantry items
shopping items
```

## Suggested API

```text
GET /api/tags
POST /api/foods/{id}/tags
POST /api/recipes/{id}/tags
```

## Acceptance Criteria

- Tags are optional
- Tags improve filtering/search
- Tags can power guidance without AI

---

# Feature 8 — Ingredient Substitutions

## Purpose

Help when recipe ingredients are missing.

## Beta-Lite Implementation

Do not build a complex substitution engine yet.

Start with manually curated substitutions:

```text
Greek yogurt -> skyr
Rice -> pasta
Chicken -> turkey
Milk -> lactose-free milk
```

## Suggested UI

When recipe has missing ingredient:

```text
Missing: Greek yogurt
Possible substitute: Skyr
```

## Suggested API

```text
GET /api/ingredients/substitutions?ingredient=greek%20yogurt
```

## Acceptance Criteria

- Shows clearly as suggestion, not guarantee
- User confirms replacement
- Does not require AI

---

# Feature 9 — Backup and Restore UI

## Purpose

Self-hosted users need confidence.

## Beta Requirement

At minimum, implement:

```text
Export data
Download backup archive
Show backup reminder
Document restore process
```

## If Feasible

Add:

```text
Import/restore archive
```

## Suggested UI Location

```text
Settings > Data
```

## Suggested Export Contents

```text
user profile
goals
foods
meals
diary
pantry
shopping lists
recipes
households
settings
```

Do not export secrets in plain text.

## Acceptance Criteria

- User can export data
- Admin can export instance backup if allowed
- Docs explain restore
- Backup does not leak provider tokens

---

# Feature 10 — Local-Only Reassurance

## Purpose

Privacy-first users should feel safe.

## Implementation

Add a small unobtrusive indicator in:

```text
Settings > Privacy
Settings > Status
```

Example:

```text
Local only
```

or:

```text
Private instance
```

Avoid giant banners.

## Acceptance Criteria

- Normal users can understand privacy mode
- Technical details remain in Status/Admin
- No role labels shown to normal users

---

# Feature 11 — Fast Logging Improvements

## Purpose

Food apps live or die by logging speed.

## Beta Improvements

Add or verify:

```text
copy yesterday
copy meal
repeat recent meal
long-press favorite
recent combinations
one-tap serving repeat
quick macro add
```

## Acceptance Criteria

- Common meal can be logged in under 10 seconds
- Recent/favorite paths are prominent in +
- Diary supports copy/repeat workflows

---

# Features To Defer Until After Invite-Only Beta

These are useful but should not block the 2-week test.

```text
Shopping price tracking
Advanced household roles
AI chatbot/coaching
Complex federation UX
Public social features
Full substitution engine
Advanced nutrition scoring
Full native mobile apps
```

---

# Invite-Only Test User Readiness Checklist

## Access

- [ ] public registration disabled
- [ ] invite creation works
- [ ] invite revocation works
- [ ] invite expiry works
- [ ] first user becomes admin
- [ ] registration says `User registration`
- [ ] normal users cannot see roles

## Core App

- [ ] user can register with invite
- [ ] user can log in
- [ ] user can set goals
- [ ] user can add food
- [ ] user can scan barcode
- [ ] user can import from Open Food Facts
- [ ] user can log meal
- [ ] user can edit/delete meal
- [ ] user can view diary
- [ ] user can use dark/OLED mode

## Pantry/Shopping/Recipes

- [ ] user can add pantry item
- [ ] user can create shopping list
- [ ] user can add recipe
- [ ] user can add recipe ingredients
- [ ] user can add missing recipe ingredients to shopping list
- [ ] user can see expiring pantry items
- [ ] user can generate simple shopping list

## Guidance

- [ ] Today shows remaining macros
- [ ] Today shows simple suggestions
- [ ] Weekly review works
- [ ] Pantry score works
- [ ] Expiring soon suggestions work

## Privacy/Admin

- [ ] provider diagnostics moved to Settings > Status/Admin
- [ ] Health page only shows user-health information
- [ ] normal users do not see admin details
- [ ] data export works
- [ ] backup docs exist
- [ ] admin can see provider status

## Stability

- [ ] Docker build works
- [ ] frontend build works
- [ ] backend build works
- [ ] database migrations work from empty database
- [ ] tests pass or failing tests are documented
- [ ] basic Playwright flow passes

---

# Two-Week Execution Plan

## Day 1 — Stabilization and Scope Freeze

Goals:

- run backend build
- run frontend build
- run Docker Compose build
- run current tests
- document failing tests
- freeze beta scope

Deliverables:

- build status documented
- `PROGRESS.md` updated
- beta blockers listed

---

## Day 2 — Invite-Only Access and Privacy Cleanup

Goals:

- enforce invite-only registration
- clean registration wording
- hide role visibility from normal users
- verify admin-only panels
- move provider diagnostics to Status/Admin

Deliverables:

- invite-only flow ready
- normal user UI clean
- admin/provider status visible only where appropriate

---

## Day 3 — UI Polish Pass

Goals:

- improve visual hierarchy
- polish Today
- polish +
- polish Diary
- improve Settings organization

Deliverables:

- clearer primary/secondary/tertiary surfaces
- reduced text density
- better mobile spacing

---

## Day 4 — Onboarding and Empty States

Goals:

- add setup checklist
- add first-run guidance
- add empty states

Deliverables:

- new user can understand what to do
- empty pages have actions

---

## Day 5 — Open Food Facts and Barcode Flow

Goals:

- verify barcode scanning
- verify Open Food Facts lookup
- add import preview
- cache imported foods
- allow local corrections

Deliverables:

- barcode -> lookup -> preview -> import -> log flow works

Reference: Open Food Facts provides API access for product nutrition and barcode-based product data.

---

## Day 6 — Pantry Health and Expiring Soon

Goals:

- add pantry score
- add expiring soon endpoint/UI
- connect expiring items to recipe suggestions

Deliverables:

- pantry score card
- expiring soon card
- recipe links from expiring items

---

## Day 7 — Recipes + Shopping Connection

Goals:

- add missing ingredients to shopping list
- preview generated shopping list
- merge duplicate ingredients
- edit quantities before save

Deliverables:

- selected recipe -> shopping list flow works

---

## Day 8 — Meal Planning Calendar Beta

Goals:

- add simple 7-day meal plan view
- add recipe/manual meal to slot
- generate shopping list from meal plan
- log planned meal

Deliverables:

- weekly meal plan beta flow

---

## Day 9 — Goal-Aware Guidance

Goals:

- add daily guidance endpoint
- show remaining macros
- suggest foods/recipes based on goals
- use pantry if available

Deliverables:

- Today > What fits today card

---

## Day 10 — Weekly Review and Tags

Goals:

- add weekly review
- add food/recipe tags
- tags usable in search/suggestions

Deliverables:

- weekly summary card
- tags available in foods/recipes

---

## Day 11 — Backup/Export and Self-Hosted Confidence

Goals:

- implement or polish export
- add backup docs
- add restore docs
- ensure secrets/tokens are protected

Deliverables:

- Settings > Data export
- documented backup/restore flow

---

## Day 12 — Test Pass

Goals:

- backend tests for core flows
- frontend tests for UI visibility
- Playwright happy path
- fix major regressions

Deliverables:

- documented test results
- core beta flow passing

---

## Day 13 — Test Deployment and Bug Bash

Goals:

- deploy clean instance
- create admin
- create invites
- run through tester flow
- fix obvious bugs

Deliverables:

- test instance ready
- invite flow verified
- bugs triaged

---

## Day 14 — Invite-Only Beta Release Prep

Goals:

- update docs
- write tester guide
- write known issues
- generate invite instructions
- finalize beta checklist

Deliverables:

- test-user-ready build
- `BETA_TESTING.md`
- known issues list
- admin invite process documented

---

# Required New Documentation

Add:

```text
BETA_TESTING.md
```

## BETA_TESTING.md Should Include

- how to access the app
- how invite codes work
- what to test
- known limitations
- how to report bugs
- privacy expectations
- backup warning
- supported browsers/devices
- what data testers should avoid entering if app is still experimental

---

# Bug Reporting For Test Users

Add a simple feedback path.

## Minimum

```text
Settings > Feedback
```

or:

```text
Settings > Status > Copy diagnostics
```

## Feedback Should Include

- browser/device
- frontend version
- backend version
- current page
- optional user-written message
- diagnostics copy button

Do not automatically send private food/health logs.

---

# Security and Privacy Baseline

Use OWASP ASVS as a reference checklist for beta-level web security verification.

Beta security focus:

- auth flows
- invite-only enforcement
- rate limits
- session/token safety
- admin-only access
- input validation
- no raw secrets in exports
- no role leakage to normal users
- no private household data shared by default

---

# External API References To Keep In Mind

## Open Food Facts

Use for:

- barcode lookup
- product metadata
- nutrition data
- optional contribution later

Official docs:

```text
https://openfoodfacts.github.io/openfoodfacts-server/api/
```

## TheMealDB

Use as one recipe provider, not the only provider.

Official docs:

```text
https://www.themealdb.com/api.php
```

## OWASP ASVS

Use as a security verification checklist.

Official project:

```text
https://owasp.org/www-project-application-security-verification-standard/
```

---

# Codex Implementation Prompt

```text
You are continuing development of the existing PantryPulse project.

The goal is to make the app ready for invite-only test users within 2 weeks.

Do not rewrite the project from scratch.

Current state:
- React + TypeScript + Vite frontend.
- Rust + Axum backend.
- PostgreSQL migrations.
- Docker Compose deployment.
- Auth, invites, rate limits, foods, meals, diary, goals, health, OCR, AI foundations, barcode, Open Food Facts readiness, pantry, shopping lists, recipes, meal plans, leftovers, household features, admin/status, and light/dark/OLED themes already exist.
- Bottom navigation is Today | Health | + | Diary | Settings and should remain.

Primary objective:
Prepare PantryPulse for invite-only beta testers.

Hard requirements:
1. Public registration must be disabled by default.
2. Invite-only registration must work.
3. Registration screen must say User registration.
4. First-user-admin backend behavior must remain.
5. Normal users must not see roles, admin badges, or technical diagnostics.
6. Provider diagnostics must live in Settings > Status and Settings > Admin.
7. Health page must focus on user health data only.
8. Docker deployment must work.
9. Data export/backup documentation must exist.
10. Core logging flow must be stable.

Add beta-lite versions of:
- goal-aware daily guidance
- pantry readiness score
- expiring-soon suggestions
- smart shopping generation
- 7-day meal planning
- weekly review
- food/recipe tags
- ingredient substitutions
- backup/export UI
- local-only reassurance
- fast logging improvements

Do not:
- add social feeds
- add complex federation UI
- add AI chatbot/coaching
- make AI required for MVP
- add more bottom nav tabs
- expose roles to normal users
- expose private logs in feedback/diagnostics
- hardcode only one recipe provider
- remove Docker, Rust backend, or React frontend

Implementation order:
1. Stabilize builds/tests.
2. Lock down invite-only access.
3. Clean normal-user UI/privacy.
4. Polish Today, +, Diary, Settings.
5. Complete barcode/Open Food Facts flow.
6. Add pantry score and expiring-soon suggestions.
7. Connect recipes to shopping lists.
8. Add 7-day meal planning beta.
9. Add goal-aware daily guidance.
10. Add weekly review and tags.
11. Add export/backup UI/docs.
12. Add tests and beta docs.

Required documentation updates:
- README.md
- PROGRESS.md
- CHANGELOG.md
- API.md
- ARCHITECTURE.md
- SECURITY.md
- DEPLOYMENT.md
- DOCKER.md
- BETA_TESTING.md

Priorities:
1. Stability
2. Invite-only safety
3. Privacy
4. Core food logging
5. Mobile usability
6. Goal-aware usefulness
7. Backup/export confidence
8. Test coverage
```

---

# Beta Release Definition

PantryPulse is ready for invite-only test users when:

```text
A new invited user can:
1. create an account
2. set goals
3. add or scan food
4. log meals
5. view Today and Diary
6. use pantry/shopping/recipes in basic form
7. get simple suggestions
8. export data
9. understand privacy mode
10. use the app on a phone without confusion
```

The MVP does not require:

```text
full Garmin/Samsung production sync
advanced AI
public federation
full price tracking
native mobile apps
complex social features
```

---

# Final Recommendation

The next 2 weeks should be treated as a beta hardening sprint.

Do not chase every long-term feature.

Focus on:

```text
invite-only access
food logging quality
goal-aware usefulness
pantry/recipe/shopping connection
backup/export
onboarding
UI clarity
tests
```

That will make PantryPulse useful enough for real testers while preserving room to improve after feedback.
