# API

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Architecture](ARCHITECTURE.md), [Security](SECURITY.md), [Deployment](DEPLOYMENT.md), [Progress](PROGRESS.md).

The API is REST-first and mounted under `/api/*`. OpenAPI JSON is available at `/api/docs/openapi.json`.

## Authentication

Use `Authorization: Bearer <token>` for authenticated endpoints.

### `POST /api/auth/register`

Creates an account after an ALTCHA proof-of-work verification is solved. If no active users exist, the created account receives admin permissions. Later registrations are normal member accounts and require a valid `invite_token` by default. A matching invitation is marked as accepted when used. Registration and invitation-code validation are rate-limited by server-side blind-index buckets.

### `GET /api/auth/altcha`

Returns a short-lived self-hosted ALTCHA challenge. Registration must submit the widget-generated Base64 `altcha` payload to `POST /api/auth/register`. Issued challenges are stored by blind index, can be used once, and challenge issuance is rate-limited.

### `POST /api/auth/login`

Returns a JWT and user profile. Login attempts are rate-limited by server-side blind-index buckets. If an admin-issued temporary password is used, the response user includes `must_change_password: true`; that temporary password is marked used and cannot be used for another login.

### `POST /api/auth/logout`

Revokes the current JWT by storing its `jti` until the token's expiry. Future authenticated requests with that token return unauthorized. The frontend sign-out path calls this endpoint best-effort before clearing local session state.

### Password Management

- `POST /api/auth/password/change`
- `POST /api/auth/password/reset/request`
- `POST /api/auth/password/reset/confirm`

Authenticated users can change their password by submitting the current password plus a new password. Password reset requests are rate-limited and return a generic response so account existence is not disclosed. Reset tokens are stored only as HMAC blind indexes and expire after 30 minutes. Because PantryPulse does not yet include outbound email delivery, production reset requests report admin-assisted delivery; local mode includes the raw token in the response for development testing only.

### `GET /api/auth/me`

Returns the authenticated user. Responses include `is_admin`; the raw role string is omitted for non-admin users.

### `PATCH /api/auth/me`

Updates the authenticated user's encrypted profile. The request accepts `display_name`, optional `weight_kg`, optional `height_cm`, optional `body_fat_percent`, optional `birth_year`, and optional `sex_for_bmr`; blank metric fields can be sent as `null`. Profile metrics power the in-app BMI calculator and BMR-based goal suggestions.

### Invitations

- `GET /api/auth/invitations`
- `POST /api/auth/invitations`
- `DELETE /api/auth/invitations/{invitation_id}`

Authenticated users can create invitation codes from Settings > Profile. Invitation metadata is encrypted, invite tokens are stored only as HMAC blind indexes, and the raw invite code is returned only when the invitation is created. Invitations can optionally be restricted to one email address, expire after 1-90 days, and can be revoked before use.

## Account

- `GET /api/account/export`
- `POST /api/account/import`
- `DELETE /api/account`
- `GET /api/account/health-consent`
- `PUT /api/account/health-consent`

`GET /api/account/export` returns a JSON export of the authenticated user's decrypted PantryPulse data, including foods, meals, planned meals, recipe leftovers, goals, health samples, device-token metadata, OCR drafts, pantry, shopping lists, recipes, household memberships, and user-created household records. Raw health bridge token secrets are not included. Account export is rate-limited per authenticated user.

`GET /api/account/health-consent` returns `{ consent, updated_at, purge_after, purged_at }`. `PUT /api/account/health-consent` with `{ "consent": true | false }` gives or withdraws consent to processing health data. Without consent, `POST /api/health/samples`, `GET /api/health/daily`, `GET /api/health/trends`, `POST /api/health/bridge-tokens` and `POST /api/health/sync` return `403`, `PATCH /api/auth/me` refuses to add or change body measurements (weight, height, body fat, birth year, sex for BMR), and account import skips health sections. Existing users start without consent; their data is kept until they consent or explicitly decline. Withdrawing consent revokes phone-sync tokens at once and sets `purge_after` to 48 hours later; the backend then deletes the user's health samples, health connections and bridge tokens and clears the body measurements (checked every 15 minutes, or run once with `pantrypulse-backend purge-health-data`). Giving consent again before `purge_after` cancels the deletion.

`POST /api/account/import` accepts a previous `pantrypulse.account_export.v1` export and restores it to the currently authenticated account. Restored records receive new IDs, ownership is re-bound to the current user, embedded food/recipe/pantry/list relationships are remapped where possible, and bridge token secrets plus historical audit log references are skipped. Imports are rate-limited per authenticated user, covered by the global request body limit, and rejected if any import section contains more than 10,000 items or the total import contains more than 50,000 items.

`DELETE /api/account` requires the current password and `confirmation: "DELETE"`, and returns `204`. It deletes the user's key, so the user's data can't be decrypted, and ends all sessions and phone-sync tokens. The email address can be registered again. Items shared with a household go to another member; households left with no members are removed. The remaining rows are deleted later, see [Account Deletion](SECURITY.md#account-deletion).

## Health

- `GET /api/health/live`
- `GET /api/health/ready`
- `GET /api/health/providers`
- `GET /api/health/daily?date=YYYY-MM-DD`
- `GET /api/health/trends?days=7|30|90`
- `POST /api/health/samples`
- `GET /api/health/bridge-tokens`
- `POST /api/health/bridge-tokens`
- `DELETE /api/health/bridge-tokens/{token_id}`
- `POST /api/health/sync`

Health samples are encrypted before storage. Daily health queries use a plaintext date bucket, then decrypt matching samples in the backend. Weight and body fat samples can be used by the frontend to call `PATCH /api/auth/me` and update profile metrics, but only after explicit user action.

Send the SHA-256 hash of the request body with `POST /api/health/samples`, as `Content-Digest: sha-256=:<base64>:` (RFC 9530). If it doesn't match the body, the server answers `400` and stores nothing. The header is optional for now and will become required in a later version. Other algorithms are ignored.

Supported sample kinds:

- `steps`
- `workout_minutes`
- `weight`
- `calories_burned`
- `sleep_minutes`
- `body_fat_percent`

Direct backend sync is currently available for the `mock` provider. Health Connect, Samsung Health, and Apple Health are represented as bridge/import providers because browser-based web apps cannot directly read those native stores. `POST /api/health/bridge-tokens` creates a scoped provider token that can only write health samples; the raw token is returned only in that creation response. The frontend packages that token with the backend URL and provider ID as a QR/copy pairing payload for native bridges. The PantryPulse Android app creates its token from the in-app Settings > Devices > This phone panel and posts Health Connect samples to `POST /api/health/samples` with `provider_id: health_connect` (its developer-only Samsung flavor uses `samsung_health`); the Apple Health iOS bridge uses the same endpoint with `provider_id: apple_health`. A sample with a `source_sample_id` that already exists for the same user and provider is rejected with `409` by default; with `"replace_existing": true` it replaces the stored value instead and returns the existing sample ID, which bridges use for running daily totals such as today's steps. The backend stores those samples encrypted and marks the user's provider connection as connected after a successful insert. Health sample uploads and provider sync are rate-limited per user. Garmin has an adapter slot, but OAuth/token storage is not enabled yet.

## Foods

- `GET /api/foods?q=term`
- `POST /api/foods`
- `GET /api/foods/barcode/{barcode}`
- `GET /api/foods/barcode/{barcode}/lookup`
- `PATCH /api/foods/{food_id}/favorite`
- `PATCH /api/foods/{food_id}/share`

Foods are local to the creating user unless explicitly shared with a household or promoted instance-wide by an admin.

Barcode lookup checks encrypted local/user-accessible foods first. If no local match exists, it returns an Open Food Facts import draft when available. External lookup results are not auto-saved; the frontend must show the draft for review before creating a local food. The same lookup flow is used for meal logging, pantry item scanning, and shopping list scanning. Barcode lookup endpoints are rate-limited per authenticated user.

Favorites are stored per user in `food_favorites`, so a user can pin their own foods as well as household or instance foods they can access. Favoriting does not change food visibility or encrypted food payloads.

## Guidance

- `GET /api/guidance/today`
- `GET /api/guidance/today?date=YYYY-MM-DD`

Daily guidance combines the authenticated user's encrypted daily meal totals, active goal, accessible pantry expiry context, and pantry/goal-aware recipe suggestions. The response returns remaining macro balances, short action prompts, and compact recipe fits for the selected date.

## Meals

- `GET /api/meals/daily?date=YYYY-MM-DD`
- `POST /api/meals`
- `PATCH /api/meals/{meal_log_id}`
- `POST /api/meals/{meal_log_id}/copy`
- `DELETE /api/meals/{meal_log_id}`

Meal logs snapshot macro values at logging time so later food edits do not rewrite history. Food meal logging pulls matching food quantities from active pantry inventory by default when a matching pantry item exists. Meal updates can change meal type, logged time/date, and serving multiplier without a second pantry pull unless `pull_from_pantry` is explicitly true. Copying a food-backed meal repeats the log for the requested time/date and pulls pantry quantities by default.

## Meal Plans

- `GET /api/meal-plans?start_date=YYYY-MM-DD&end_date=YYYY-MM-DD`
- `POST /api/meal-plans`
- `PATCH /api/meal-plans/{planned_meal_id}`
- `DELETE /api/meal-plans/{planned_meal_id}`
- `POST /api/meal-plans/{planned_meal_id}/log`
- `POST /api/meal-plans/shopping-list`

Planned meal payloads are encrypted before storage. The plaintext range fields are the owning user, optional linked food/recipe/household IDs, planned date, status, and timestamps. Each planned meal references exactly one accessible food or recipe and stores an encrypted title, meal type, serving amount, notes, and macro snapshot. Repeating or batch-planning meals uses repeated `POST /api/meal-plans` calls, while moving or skipping a planned meal uses `PATCH /api/meal-plans/{planned_meal_id}`.

Logging a planned meal creates a normal meal log for the planned date and marks the plan item as `logged`. Food-backed planned meals pull matching pantry quantities by default. Recipe-backed planned meals pull scaled recipe ingredients from pantry. `POST /api/meal-plans/shopping-list` aggregates missing ingredients across recipe-backed planned meals in the requested range, checks current pantry availability, and adds deduplicated gaps to an existing shopping list or a new private meal-plan list.

## Leftovers

- `GET /api/leftovers`
- `POST /api/leftovers`
- `PATCH /api/leftovers/{leftover_id}`
- `DELETE /api/leftovers/{leftover_id}`
- `POST /api/leftovers/{leftover_id}/log`

Recipe leftovers are encrypted before storage. The encrypted payload contains the leftover title, remaining/original servings, notes, and per-serving macro snapshot. Plaintext metadata is limited to owner, optional household/recipe link, storage location, status, expiration date bucket, and timestamps. Logging a leftover creates a normal meal log without pulling pantry inventory again, then decrements the encrypted remaining serving count and marks the leftover consumed when it reaches zero.

## Shopping Lists

- `GET /api/shopping-lists`
- `POST /api/shopping-lists`
- `GET /api/shopping-lists/{list_id}`
- `PATCH /api/shopping-lists/{list_id}`
- `DELETE /api/shopping-lists/{list_id}`
- `POST /api/shopping-lists/{list_id}/items`
- `PATCH /api/shopping-lists/{list_id}/items/{item_id}`
- `DELETE /api/shopping-lists/{list_id}/items/{item_id}`
- `POST /api/shopping-lists/{list_id}/items/{item_id}/move-to-pantry`

Shopping list names, item names, quantities, and units are encrypted before storage. Lists can be private or household-visible. Household lists require membership and are visible to household members.

## Pantry

- `GET /api/pantry`
- `GET /api/pantry/score`
- `GET /api/pantry/expiring-soon?days=7`
- `POST /api/pantry`
- `GET /api/pantry/{item_id}`
- `PATCH /api/pantry/{item_id}`
- `DELETE /api/pantry/{item_id}`

Pantry item names, quantities, units, storage locations, low-stock thresholds, and notes are encrypted before storage. Pantry items can be private or household-visible. Household pantry items require membership and are visible to household members. Expiration dates are stored as plaintext date buckets so the app can query expiring inventory without decrypting every row. Pantry score and expiring-soon responses are derived from the authenticated user's accessible pantry items and return readiness counts, reasons, next actions, and active items inside the selected expiry window.

## Recipes

- `GET /api/recipes`
- `GET /api/recipes/suggestions`
- `POST /api/recipes`
- `GET /api/recipes/{recipe_id}`
- `PATCH /api/recipes/{recipe_id}`
- `DELETE /api/recipes/{recipe_id}`
- `POST /api/recipes/{recipe_id}/log`
- `POST /api/recipes/{recipe_id}/add-missing-to-shopping-list`
- `GET /api/recipes/external/providers`
- `GET /api/recipes/external/search?provider=themealdb&q=term`
- `GET /api/recipes/external/{provider}/{external_id}`
- `POST /api/recipes/external/{provider}/{external_id}/import`

External recipe search, detail, and import calls are rate-limited per authenticated user.

Recipe names, descriptions, nutrition snapshots, ingredients, ingredient quantities, and instructions are encrypted before storage. Recipes can be private or household-visible. Recipe list responses include pantry availability for each ingredient and flag recipes where every ingredient is currently covered by pantry inventory. Recipe suggestions score accessible recipes against current pantry coverage and the user's active calorie/macro goal, then return a suggested serving size and missing ingredients for that serving. Logging a recipe creates a meal log and pulls scaled ingredient quantities from pantry inventory by default. The missing-ingredient endpoint adds pantry gaps to an existing shopping list or creates a recipe shopping list when no list is supplied.

External recipe provider results are transient and are not stored until the import endpoint is called. The current provider is TheMealDB, using its V1 search, filter, and lookup endpoints. Imported external recipes are saved as encrypted PantryPulse recipes. The import endpoint accepts reviewed servings, calories, macros, ingredients, and instructions so external recipes can be corrected before saving.

## Goals

- `GET /api/goals/current`
- `PUT /api/goals/current`

The API stores macro targets as grams and also persists activity level plus weekly goal pace inside the encrypted goal payload. The frontend presents protein, carbs, and fat as calorie percentages and converts them to grams when saving so targets scale with `target_calories`. It can use the authenticated user's encrypted profile metrics to estimate maintenance calories and suggest calorie/macro targets, but saving suggested values still requires an explicit `PUT /api/goals/current`.

## Admin

- `GET /api/admin/settings`
- `PATCH /api/admin/settings`
- `GET /api/admin/provider-status`
- `GET /api/admin/users?q=term`
- `POST /api/admin/users/{user_id}/temporary-password`

Admin routes require backend-enforced admin permissions. `GET /api/admin/provider-status` returns detailed provider diagnostics for Open Food Facts, TheMealDB, OCR, AI, recipe providers, food providers, and health providers. Those diagnostics are not returned to normal users or shown in normal user-facing views.

Admin user management can list/search users by email, display name, or user id. Admins can generate a one-time temporary password for an active user. The raw temporary password is returned only in that creation response, forces `must_change_password`, and is rejected after the first successful login if the user has not changed it.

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
