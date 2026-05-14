# API

The API is REST-first and mounted under `/api/*`. OpenAPI JSON is available at `/api/docs/openapi.json`.

## Authentication

Use `Authorization: Bearer <token>` for authenticated endpoints.

### `POST /api/auth/register`

Creates an account. If no active users exist, the created user becomes `admin`.

### `POST /api/auth/login`

Returns a JWT and user profile.

### `GET /api/auth/me`

Returns the authenticated user.

## Health

- `GET /api/health/live`
- `GET /api/health/ready`
- `GET /api/health/providers`
- `GET /api/health/daily?date=YYYY-MM-DD`
- `POST /api/health/samples`
- `POST /api/health/sync`

Health samples are encrypted before storage. Daily health queries use a plaintext date bucket, then decrypt matching samples in the backend.

Supported sample kinds:

- `steps`
- `workout_minutes`
- `weight`
- `calories_burned`
- `sleep_minutes`
- `body_fat_percent`

Direct backend sync is currently available for the `mock` provider. Health Connect and Samsung Health are represented as bridge/import providers because browser-based web apps cannot directly read those native stores. Garmin has an adapter slot, but OAuth/token storage is not enabled yet.

## Foods

- `GET /api/foods?q=term`
- `POST /api/foods`
- `GET /api/foods/barcode/{barcode}`
- `GET /api/foods/barcode/{barcode}/lookup`
- `PATCH /api/foods/{food_id}/favorite`
- `PATCH /api/foods/{food_id}/share`

Foods are local to the creating user unless explicitly shared with a household or promoted instance-wide by an admin.

Barcode lookup checks encrypted local/user-accessible foods first. If no local match exists, it returns an Open Food Facts import draft when available. External lookup results are not auto-saved; the frontend must show the draft for review before creating a local food.

Favorites are stored per user in `food_favorites`, so a user can pin their own foods as well as household or instance foods they can access. Favoriting does not change food visibility or encrypted food payloads.

## Meals

- `GET /api/meals/daily?date=YYYY-MM-DD`
- `POST /api/meals`
- `DELETE /api/meals/{meal_log_id}`

Meal logs snapshot macro values at logging time so later food edits do not rewrite history.

## Goals

- `GET /api/goals/current`
- `PUT /api/goals/current`

The API currently stores macro targets as grams. The frontend presents protein, carbs, and fat as calorie percentages and converts them to grams when saving so targets scale with `target_calories`.

## Admin

- `GET /api/admin/settings`
- `PATCH /api/admin/settings`

Admin routes require `role=admin`.

## OCR

- `GET /api/ocr/drafts`
- `POST /api/ocr/drafts`
- `POST /api/ocr/drafts/{draft_id}/confirm`

OCR drafts are encrypted and remain pending until the user confirms the reviewed fields. Confirming a draft creates a food record; draft creation never auto-saves food.

## AI

- `GET /api/ai/status`
- `POST /api/ai/food-drafts`

AI-assisted food entry is gated by `AI_ASSIST_ENABLED` and `AI_PROVIDER_MODE`. AI output is stored as a review draft only. The backend reports `auto_save_allowed=false`.

## Households

- `GET /api/households`
- `POST /api/households`
- `GET /api/households/{household_id}/analytics?date=YYYY-MM-DD`
- `GET /api/households/{household_id}/shared-meals?date=YYYY-MM-DD`
- `POST /api/households/{household_id}/shared-meals`
- `GET /api/households/{household_id}/recipes`
- `POST /api/households/{household_id}/recipes`
- `GET /api/households/{household_id}/challenges`
- `POST /api/households/{household_id}/challenges`
- `POST /api/households/{household_id}/challenges/{challenge_id}/checkins`

Household names are encrypted. Household food sharing uses `PATCH /api/foods/{food_id}/share` with `visibility=household` and a `household_id`. Instance-wide sharing requires an admin user.

Shared meals, recipes, challenge descriptions, and challenge check-in values are encrypted. Household analytics are computed from explicit household-shared records, not private personal logs.

## Federation

- `GET /api/federation/status`

Federation is opt-in and does not expose private logs by default.
