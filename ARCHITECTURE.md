# Architecture

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [API](API.md), [Security](SECURITY.md), [Docker](DOCKER.md), [Deployment](DEPLOYMENT.md), [Frontend features](frontend/src/features/README.md), [Android app](mobile/android/README.md), [iOS bridge](mobile/ios-apple-health-bridge/README.md).

PantryPulse is split into a React frontend, Rust/Axum backend, and PostgreSQL database.

## Frontend

The frontend is a mobile-first PWA shell built with React, TypeScript, and Vite. It currently implements:

- ALTCHA-protected user registration, invite-only member signups, and login
- Simplified Today/Health/+/Diary/Settings mobile navigation
- Daily macro dashboard
- Today-owned goal-aware daily guidance with remaining macro balances, pantry expiry context, and recipe fits
- Diary screen for date-based food log history and meal deletion
- Unified quick-add flow for food search, recent foods, barcode scan, OCR nutrition scan, quick macros, direct today logging, and manual entry
- Goal editing
- Health connection prompts, admin-only demo sync, manual sample import, and body metric trends
- OCR/AI food-entry draft review with local browser OCR support
- Household shared meals, recipes, challenges, and analytics
- Settings-owned admin-only status/diagnostics, theme, profile, and data views
- Settings-owned editable profile metrics for weight, height, and body fat percentage
- Settings-owned user invitation creation and revocation
- Settings-owned password changes and admin-assisted password recovery prompts
- Settings-owned account export, account import, and password-confirmed account deletion
- Settings-owned health device bridge token management
- Settings-owned shopping list management for private and household lists, including barcode scanning
- Settings-owned pantry inventory management for private and household items, including barcode scanning, readiness scoring, and expiring-soon prompts
- Settings-owned recipe creation/editing, reviewed external recipe import, pantry and goal-aware suggestions, pantry matching, recipe logging, and missing-ingredient shopping actions
- Settings-owned weekly meal planning for foods and recipes, planned-meal repeat/move/skip shortcuts, batch planning, planned-meal logging, encrypted leftover tracking with after-log prompts, use-by dates, storage grouping, and meal-plan shopping list generation
- Persistent theme preferences for light, dark, OLED dark, and system modes

Macro goals are edited as calorie percentages in the frontend. The app derives gram targets from `target_calories` before calling the goals API, so changing calories automatically scales protein, carb, and fat targets. Goals also store activity level and weekly goal pace in the encrypted goal payload. The frontend can estimate maintenance calories from the authenticated user's encrypted profile metrics and offer calorie/macro suggestions without applying them until the user chooses to.

Frontend code is now organized by app layer:

- `layouts`: authenticated app shell and navigation
- `pages`: top-level route wrappers and compatibility exports
- `components`: reusable UI primitives
- `contexts`: cross-cutting React providers such as themes
- `routes`: route registry and hash-route helpers
- `features`: feature-owned screens and subcomponents
- `hooks`, `themes`, and `utils`: shared behavior and formatting

## Backend

The backend is an Axum REST API with SQLx for PostgreSQL access. Modules are separated by product domain:

- `auth`: JWT, password hashing, authenticated extractor
- `api/auth`: ALTCHA challenge, invitation codes, registration, login, password changes, and reset-token confirmation
- `api/foods`: local food database
- `api/guidance`: goal-aware daily guidance composed from meals, goals, pantry, and recipe suggestions
- `api/meals`: food logs and daily totals
- `api/meal_plans`: encrypted planned meals, planned-meal logging, reusable plan actions through create/update semantics, and shopping list generation from planned recipes
- `api/leftovers`: encrypted recipe leftover inventory and leftover meal logging without a second pantry pull
- `api/shopping_lists`: encrypted private and household shopping lists
- `api/pantry`: encrypted private and household pantry inventory with derived readiness and expiring-soon responses
- `api/recipes`: encrypted private and household recipes, TheMealDB external import, pantry and goal-aware suggestions, and pantry-aware actions
- `api/goals`: nutrition targets
- `api/health`: encrypted health sample import, daily health summaries, provider registry, and mock sync
- `api/ocr`: encrypted OCR draft creation and explicit draft confirmation
- `api/ai`: optional AI food draft creation and AI configuration status
- `api/households`: encrypted household creation, membership listing, shared meals, recipes, challenges, and analytics
- `api/admin`: runtime settings, admin-only provider diagnostics, user management, temporary password generation, and audit log
- `api/federation`: federation status guardrails
- `api/account`: authenticated account export, import, and deletion
- `health/providers`: adapter interface for future wearable integrations
- `crypto`: payload encryption and blind indexes, with the opened keys held in memory
- `key_wrap`: wraps data keys with the root key (`DATA_ENCRYPTION_KEY`)
- `data_keys`: creates, stores and loads data keys, and upgrades older data at startup
- `erasure`: deletes accounts by deleting their key, removes what is left after 30 days, and keeps restored backups from bringing accounts back
- `ocr`: provider abstraction for local Tesseract, future AI-enhanced OCR, and future cloud OCR adapters

## Data Model

Core tables:

- `users`
- `foods`
- `food_favorites`
- `meal_logs`
- `goals`
- `admin_settings`
- `audit_logs`
- `households`
- `health_connections`
- `health_samples`
- `household_members`
- `food_entry_drafts`
- `household_shared_meals`
- `household_recipes`
- `household_challenges`
- `household_challenge_checkins`
- `shopping_lists`
- `shopping_list_items`
- `pantry_items`
- `recipes`
- `planned_meals`
- `recipe_leftovers`
- `password_reset_tokens`
- `account_invitations`
- `auth_altcha_challenges`
- `auth_rate_limits`
- `revoked_tokens`
- `data_keys`
- `maintenance_jobs`

A deleted account keeps its `users` row, with `erased_at` set, until the 30-day job removes it. Queries on `users` must leave out erased users. [SECURITY.md](SECURITY.md#account-deletion) describes the steps.

Private user payloads are stored as authenticated ciphertext (`BYTEA`) and decrypted only in the backend. Fields that need equality lookup, such as email and barcode, use HMAC blind indexes.

Each user and household has its own key in `data_keys`; [SECURITY.md](SECURITY.md#keys) describes the keys and formats. Writing a payload names its owner with `KeyScope`: the household for rows with `visibility = household` and for household tables, the instance for instance-wide foods and invitations, otherwise the user. Changing who can see a record re-encrypts it. Reading needs no owner, because each payload carries its key id. `ENCRYPTED_TABLES` in `data_keys.rs` lists every encrypted column with its owner; a new encrypted column must be added there. Keys are loaded at startup and refreshed every minute, so run one backend process: a second one would not see a new user until its next refresh.

User profile metrics such as weight, height, and body fat percentage live in the encrypted user profile payload. Exact meal timestamps and macro values are encrypted; a date bucket remains plaintext so the daily dashboard can query efficiently.

Registration creates the first active user as admin and all later users as members. After bootstrap, member registration requires a valid invitation code by default. Invitation records store token blind indexes and encrypted invite metadata, so invite codes can be validated without storing raw tokens. Issued ALTCHA challenges and auth throttle buckets are also stored by blind index, which allows one-time challenge claims and abuse throttling without persisting raw challenge strings, emails, invitation tokens, barcode values, user ids, or IP-derived identifiers. JWT sessions carry a per-token `jti`; logout stores that `jti` in `revoked_tokens` until expiry so the bearer token can no longer authenticate.

Account export decrypts the authenticated user's encrypted payloads into a portable `pantrypulse.account_export.v1` JSON file. Account import accepts that file under a newly authenticated account, assigns fresh IDs, remaps restored relationships, and re-encrypts payloads with the active backend key. Raw bridge token secrets and audit log records are not restored.

Health samples follow the same pattern. Exact sample timestamps and values are encrypted; provider ID and recorded date remain plaintext for adapter bookkeeping and daily dashboard queries.

OCR and AI food-entry drafts are encrypted and stored as pending review records. They can create food records only through the confirmation endpoint, which accepts user-corrected nutrition values.

Household collaboration records are explicit shared artifacts. Shared meal payloads, recipes, challenge descriptions, and challenge check-in values are encrypted. Household IDs, membership rows, challenge metrics, and date buckets remain plaintext so authorization and household analytics can run without exposing personal logs.

Shopping lists encrypt list names and item details, including names, quantities, and units. Ownership, household IDs, visibility, status, item checked state, and timestamps remain plaintext for authorization and list filtering.

Pantry items encrypt item names, quantities, units, storage locations, low-stock thresholds, and notes. Ownership, household IDs, linked food IDs, visibility, status, expiration date buckets, and timestamps remain plaintext for authorization, filtering, and expiring-item views.

Recipes encrypt names, descriptions, nutrition snapshots, ingredients, ingredient quantities, and instructions. Ownership, household IDs, visibility, status, and timestamps remain plaintext for authorization and recipe listing. Pantry-aware recipe matching and suggestions decrypt accessible recipe, pantry, and goal payloads in the backend, compute ingredient availability and goal fit, and return only application-level scores, missing ingredients, and serving guidance.

Planned meals encrypt meal type, title snapshots, serving amounts, notes, and macro snapshots. Planned date, status, owner, and optional linked food/recipe/household IDs remain plaintext for weekly range queries, authorization, logging, and shopping list generation. Meal-plan shopping generation decrypts planned recipe snapshots and accessible recipe ingredients server-side, aggregates missing ingredient needs, compares them with encrypted pantry inventory, and writes encrypted shopping list items.

Recipe leftovers encrypt the leftover title, remaining/original serving counts, notes, and per-serving macro snapshots. Owner, optional household/recipe link, storage location, status, expiration date bucket, and timestamps remain plaintext for authorization, filtering, and expiration views. Logging a leftover creates a regular meal log from the encrypted macro snapshot and decrements the encrypted remaining serving count without pulling pantry inventory again.

External recipe providers are backend-only adapters. TheMealDB search/detail responses are returned to the frontend for review and are not persisted until a user explicitly imports them into the encrypted recipe model.

Provider diagnostics have one technical frontend surface: `Settings > Admin`. Normal users do not see a Status settings tab, runtime configuration, build details, OpenAPI diagnostics, or provider admin notes. Admin users see status and diagnostics under Admin, including the full provider status list from `/api/admin/provider-status`. Health remains focused on user health metrics, samples, and simple connection prompts rather than technical provider diagnostics.

## Health Providers

Health providers are exposed through adapter descriptors:

- `mock`: local sync provider for development and API validation
- `health_connect`: Android bridge/import provider
- `samsung_health`: Android Samsung Health bridge provider
- `apple_health`: iOS HealthKit bridge provider
- `garmin`: future OAuth provider slot

Health data processing requires explicit consent (`users.health_data_consent`), checked by `health_consent::require_health_consent` on every endpoint that registers or reads health samples, on phone-sync token creation, and on body-measurement changes. Withdrawing consent schedules a purge 48 hours later (`users.health_data_purge_after`), carried out by a background task in `health_consent.rs`. Manual health entries are first-class health samples. Users can log walks and workouts without a connected provider by saving workout minutes plus optional steps, calories burned, distance, activity type, and notes. Those samples use the same encrypted health sample API as bridge uploads. Weight and body fat health samples can update the encrypted user profile metrics only through an explicit user action; imported provider samples do not automatically change profile baselines. Health body trends query plaintext date buckets for the authenticated user's selected range, then decrypt matching samples in the backend and return daily latest weight/body-fat points plus period summaries.

Native mobile stores require a trusted bridge or export flow. The backend does not assume direct access to Health Connect, Samsung Health, or Apple Health from the web app. The Android app lives in `mobile/android/`. It shows the web app from the server the user picks (the public instance, or a home server whose self-signed certificate is pinned on first connection) and syncs Health Connect data, which Samsung Health and other fitness apps write to, through the encrypted health sample API. When the web app runs inside it, Settings > Devices shows a **This phone** panel that creates the bridge token and hands it to the app through a WebView message channel restricted to the server origin. Daily totals are uploaded with `replace_existing` so they update during the day. A developer-only `samsung` flavor reads the Samsung Health Data SDK directly. The Apple Health bridge lives in `mobile/ios-apple-health-bridge/`, uses HealthKit, stores the scoped bridge token in Keychain, reads only selected sample groups, and uploads normalized samples through the same encrypted health sample API. Users create scoped bridge tokens in `Settings > Devices`; the UI returns a QR code and copyable pairing payload containing the backend URL, provider ID, and one-time-visible bridge token. Those tokens can write health samples only for the selected provider.

Apple Health follows the same bridge pattern through a native iOS app using HealthKit. The iOS bridge needs the HealthKit capability, HealthKit privacy usage strings, user-granted read permissions through `HKHealthStore`, HealthKit queries for workouts and quantity samples, and scoped uploads to `/api/health/samples`. A direct browser integration is not planned because Apple Health data is exposed through native HealthKit APIs rather than the web frontend.

## OCR And AI

The Phase 3 implementation provides the review pipeline and draft storage. It includes a deterministic local parser for OCR/plain text and a gated AI draft endpoint. External OCR workers, cloud AI providers, and local model runners are adapter work that can feed the same encrypted draft table.

The frontend can run Tesseract OCR in the browser and send extracted text to the backend parser. Barcode scanning uses a browser scanner and calls a backend lookup endpoint that checks encrypted local foods first, then returns an Open Food Facts import draft without saving it automatically. The same scanner/lookup behavior is available for today's meals, pantry inventory, and shopping list items.

Abuse-prone operations use the shared `auth_rate_limits` table with HMAC blind-indexed bucket keys. Current throttled surfaces include registration, login, ALTCHA challenge issuance, invitation-code validation, barcode lookup, OCR draft creation, AI draft creation, external recipe provider calls, health sample uploads, health provider sync, and account export/import.

The backend also applies an explicit CORS allow-list, a global request body limit, and import section count caps. Rate-limit and revoked-token cleanup run in background tasks rather than on each protected request.

## Recipe Providers

The first external recipe provider is TheMealDB. The backend uses the V1 API with `THEMEALDB_API_KEY` and exposes provider search, detail, and import endpoints. Provider access is gated by `RECIPE_PROVIDERS_ENABLED`.

## Household Collaboration

The Phase 4 implementation keeps personal logs private and adds explicit household content streams. Shared meals and recipes are separate from personal meal logs. Challenges use encrypted check-ins so household members opt into the metric values they share.

## Privacy Defaults

Food entries are created with `visibility='local'`. Federation status is exposed as configuration metadata only; private logs, exact weight, notes, and tokens are never shared automatically.

Food favorites are explicit per-user pointers to accessible food records. They are not embedded in food payload ciphertext because favorites are user-specific and can apply to shared household or instance foods.

The authenticated user response exposes an `is_admin` boolean for UI gating. The raw role string is not serialized for normal users, and detailed provider configuration is served only through admin-protected endpoints.

## OpenAPI

The backend uses `utoipa` annotations and serves generated OpenAPI JSON at `/api/docs/openapi.json`.
