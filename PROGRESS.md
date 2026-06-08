# PantryPulse Progress

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Changelog](CHANGELOG.md), [API](API.md), [Architecture](ARCHITECTURE.md), [Security](SECURITY.md).

## Account Portability, Registration ALTCHA, And Scanner Expansion

### Completed

- Verified account deletion is scoped to the authenticated bearer-token user; the API accepts no target user id and deletes with `auth.user.id`.
- Replaced the built-in arithmetic registration challenge with self-hosted ALTCHA proof-of-work verification.
- Added `GET /api/auth/altcha` and required the widget-generated `altcha` payload for account registration.
- Added database-backed single-use ALTCHA challenge claims and blind-index auth throttling for registration, login, and challenge issuance.
- Extended blind-index throttling to invitation-code validation, barcode lookup, OCR draft creation, AI draft creation, and account import.
- Extended blind-index throttling to account export, health sample uploads, health provider sync, and external recipe provider calls.
- Changed registration defaults and backend enforcement so the first active account can bootstrap without an invite, then later member signups require invitation codes unless public registration is explicitly configured open.
- Changed registration so the first active user becomes admin and every later registration becomes a normal member account.
- Added authenticated invitation creation, listing, and revocation under Settings > Profile.
- Invitation codes can optionally be restricted to one email address and are required for default post-bootstrap member registration without granting admin permissions.
- Added authenticated password changes, reset-token backed password reset endpoints, and admin user management for searching users and issuing one-time temporary passwords that force a password change on next sign-in.
- Added `POST /api/account/import` for restoring a previous `pantrypulse.account_export.v1` file into the currently authenticated account.
- Account import assigns fresh IDs, re-binds ownership to the current user, remaps restored food/pantry/recipe/shopping/household relationships, and skips bridge token secrets plus audit log references.
- Added Settings > Data upload UI so users can export, delete, later create a new account, and import the previous export.
- Added camera barcode scanning to Settings > Pantry for scanned pantry item creation.
- Added camera barcode scanning to Settings > Shopping for scanned shopping item creation.
- Reused the existing local-first/Open Food Facts barcode lookup path for meal, pantry, and shopping scanning.
- Added authenticated meal edit and copy endpoints scoped to the current user.
- Added date-aware Add logging, Diary/Today meal copy/edit controls, smarter meal defaults, and quick portion/gram shortcuts.
- Added Diary activity totals, workout history, and daily health sample history using the selected Diary date.
- Expanded manual Health logging so users without Samsung Health or Garmin sync can log walks/workouts with activity type, duration, optional steps/calories/distance/notes, and readable activity labels in Diary.
- Grouped multi-sample activities in Health and Diary so one walk/workout no longer appears as separate workout, steps, and calories entries.
- Added encrypted profile metrics for user-managed weight, height, and body fat percentage under Settings > Profile.
- Added profile-aware goal suggestions that persist activity level and weekly pace, calculate BMI/BMR from encrypted profile inputs, estimate maintenance calories from BMR, and apply suggested calories/macros only when the user chooses to.
- Added opt-in Health-to-Profile metric updates so weight and body fat samples can update the user's encrypted profile only when explicitly selected.
- Added `GET /api/health/trends` and frontend Health/Diary body trend panels for 7/30/90 day weight and body-fat changes.
- Added a Diary weight path graph that compares logged weight against the user's selected weekly goal pace.
- Updated Diary/Health current body metrics so health-provider samples are preferred and encrypted profile weight/body-fat values are used as the current fallback.
- Added a Diary 7/30 day progress summary for average calories, protein consistency, logged days, average steps, workout minutes, and profile/provider-aware weight direction.
- Expanded Settings > Admin into sectioned Overview, Integrations, Diagnostics, and Security views with provider setup summaries and searchable/filterable admin-only provider diagnostics.
- Added an admin operations queue, provider health counts, and security/privacy checklist so admins can see prioritized actions without exposing diagnostics to normal users.
- Added a resumable Today setup checklist that guides users through profile metrics, BMR-based goals, first food logging, pantry setup, health data, and household setup without removing existing flows.
- Added Today next-action shortcuts for first meal logging, barcode scanning, pantry cooking, health connection prompts, and one-tap logging of favorite/recent foods with pantry pull enabled.
- Added Today meal-plan and leftover panels so users can log today's planned meals or one serving of stored leftovers without going back through Recipes.
- Added encrypted weekly meal planning for foods and recipes, planned-meal logging with pantry pull, repeat/move/skip actions, consecutive-day batch planning, meal-plan shopping list generation from planned recipes, and account export/import support for planned meals.
- Added inline editing for planned meals so date, meal type, servings, and notes can be adjusted directly from the weekly planner.
- Added encrypted recipe leftovers with fridge/freezer/pantry storage labels, grouped leftover inventory, use-by defaults, after-log save prompts, leftover meal logging that decrements remaining servings without another pantry pull, planner/recipe save actions, and account export/import support for leftovers.
- Grouped pantry inventory by storage location and added row-level low-stock, expiry, and depleted status indicators for faster pantry review.
- Added pantry readiness scoring and expiring-soon prompts derived from authenticated accessible pantry items.
- Added goal-aware Today guidance derived from daily meal totals, active goals, pantry expiry context, and recipe suggestions.
- Added k3s/Kubernetes deployment manifests and operator notes for PostgreSQL persistence, backend/frontend workloads, Traefik ingress, TLS, rollout checks, and backups.
- Added cross-platform Docker deployment scripts for macOS, Linux, and Windows with dependency checks/installs, optional GitHub clone/pull, generated invite-only `.env` defaults, Compose build/start, and health checks.
- Added a separate existing-checkout `.env` and Docker Compose helper script, and forwarded ALTCHA/rate-limit environment values from Compose into the backend container.
- Added a separate existing-cluster `.env.k3s` helper script that renders and applies the k3s manifest from generated secrets, configured images, ingress host, TLS secret, namespace, and storage settings.
- Applied security-audit hardening: restricted CORS allow-listing, 24-hour default JWTs with `jti` revocation and logout, global request body limits, background rate-limit cleanup, CSP/security.txt headers, internal-only Compose backend networking, HTTPS-only native bridge pairing, stronger email validation, import section caps, and expanded audit logging for auth/account/bridge events.
- Added backend authorization tests proving another authenticated user cannot update, log, or delete a user's planned meals or leftovers.
- Clarified recipe calorie labels so cards show `kcal per serving` and selected log servings show a live calorie estimate.
- Streamlined the Recipes view so the recipe book is primary, create/import tools are collapsed, saved recipes show per-serving calorie estimates, and shopping actions use the selected serving amount.
- Split the Recipes screen into planner, leftovers, recipe card/suggestion, draft-field, type, and helper modules while preserving existing recipe, meal-planning, leftover, import, and shopping handoff behavior.
- Streamlined frontend daily-use flows: unified Add food search/recent/favorites, grouped Settings tabs, added destructive-action confirmations, compacted pantry rows behind edit mode, added checked-item shopping actions, added recipe filters, added Health logging presets, and removed demo defaults from Household forms.
- Split the Health screen into focused summary, connection prompt, manual logging, entries, and helper modules while preserving the user-facing health metrics/sample workflow and keeping provider diagnostics admin-owned.
- Stabilized recipe planner frontend tests by deriving planned-meal fixture dates from the currently rendered planner week instead of fixed May 2026 dates.
- Confirmed Apple Health should be implemented as a native iOS HealthKit bridge, not direct browser access, with scoped upload into the existing encrypted health sample API.
- Added Apple Health as an `ios_bridge` provider with `APPLE_HEALTH_ENABLED`, Settings > Devices bridge-token support, admin provider diagnostics, and a SwiftUI HealthKit bridge app.
- Connected project documentation through the root README documentation index and added cross-links between API, architecture, security, Docker, deployment, progress, frontend feature, and mobile bridge docs.
- Added an invite-only beta testing guide with tester setup, MVP validation, privacy, backup, bug-reporting, and release-gate checklists.
- Updated API, architecture, security, README, changelog, and progress documentation.

### API Changes

- Added `GET /api/auth/altcha`.
- Added migration `0012_auth_challenge_rate_limits.sql`.
- Registration now sends an `altcha` payload on `POST /api/auth/register`.
- Added `GET /api/auth/invitations`.
- Added `POST /api/auth/invitations`.
- Added `DELETE /api/auth/invitations/{invitation_id}`.
- Added `POST /api/auth/password/change`.
- Added `POST /api/auth/password/reset/request`.
- Added `POST /api/auth/password/reset/confirm`.
- Added `POST /api/auth/logout`.
- Added `PATCH /api/auth/me`.
- Added `GET /api/admin/users`.
- Added `POST /api/admin/users/{user_id}/temporary-password`.
- Added `POST /api/account/import`.
- Added `GET /api/health/trends`.
- Added `PATCH /api/meals/{meal_log_id}`.
- Added `POST /api/meals/{meal_log_id}/copy`.
- Added `GET /api/meal-plans`.
- Added `POST /api/meal-plans`.
- Added `PATCH /api/meal-plans/{planned_meal_id}`.
- Added `DELETE /api/meal-plans/{planned_meal_id}`.
- Added `POST /api/meal-plans/{planned_meal_id}/log`.
- Added `POST /api/meal-plans/shopping-list`.
- Added `GET /api/leftovers`.
- Added `POST /api/leftovers`.
- Added `PATCH /api/leftovers/{leftover_id}`.
- Added `DELETE /api/leftovers/{leftover_id}`.
- Added `POST /api/leftovers/{leftover_id}/log`.
- Added `GET /api/pantry/score`.
- Added `GET /api/pantry/expiring-soon`.
- Added `GET /api/guidance/today`.
- Extended `PUT /api/goals/current` with encrypted `activity_level` and `goal_pace_kg_per_week`.
- Added migration `0013_meal_plans.sql`.
- Added migration `0014_recipe_leftovers.sql`.
- Added migration `0015_password_recovery.sql`.
- Added migration `0016_auth_token_revocations.sql`.

### Verification

- `npm run build` succeeds for the frontend.
- `npm run test` passes 39 frontend tests.
- `docker build --target builder -t pantrypulse-backend-builder backend` succeeds after the security-audit patches.
- `docker run --rm pantrypulse-backend-builder cargo test -- --test-threads=1` passes 42 backend tests after the security-audit patches.
- `npm run build` succeeds after the security-audit patches.
- `docker compose config --quiet` succeeds after removing the direct backend host port.
- `docker build --target builder -t pantrypulse-backend-builder backend` succeeds after the pantry readiness endpoints.
- `docker run --rm pantrypulse-backend-builder cargo test api::pantry::tests -- --test-threads=1` passes 3 pantry readiness and expiring-soon unit tests.
- `docker build --target builder -t pantrypulse-backend-builder backend` succeeds after the goal-aware Today guidance API.
- `docker run --rm pantrypulse-backend-builder cargo test api::guidance::tests -- --test-threads=1` passes 2 guidance unit tests.
- `docker run ... cargo test api::auth::tests:: -- --test-threads=1` passes 6 backend auth tests, including the invite-only registration requirement helper.
- `npm run build` and `npm run test` pass after the Recipes component/helper split.
- `npm run test` passes after the Health component split and recipe planner date-stability update.
- Focused `npm run test -- TodayPage.test.tsx RecipesView.test.tsx` passes 14 tests for Today and recipe planning flows.
- `docker run ... cargo test -- --test-threads=1` passes 34 backend tests against the Compose PostgreSQL service.
- `docker run ... cargo test api:: -- --test-threads=1` passes 31 backend API tests, including planned-meal and leftover cross-user authorization coverage.
- Backend account-import sanitization unit tests for visibility, status, and leftover storage values pass in Docker; host-shell Cargo remains unavailable.
- `git diff --check` passes.
- `bash -n scripts/deploy-docker.sh` passes after adding the automated Docker deployment script; PowerShell syntax could not be checked locally because no `pwsh` or `powershell` executable is installed on this host.
- `bash -n scripts/create-env-and-compose.sh` and `scripts/create-env-and-compose.sh --help` pass after adding the separate `.env` and Compose helper.
- `bash -n scripts/create-env-and-k3s.sh` and `scripts/create-env-and-k3s.sh --help` pass after adding the separate `.env.k3s` render/apply helper.
- `docker compose up -d --build` rebuilds and starts Postgres, backend, and frontend.
- `curl http://127.0.0.1:8080/api/health/live` returns `{"status":"ok"}`.
- `curl http://127.0.0.1:8080/api/auth/altcha` returns an ALTCHA challenge.
- `curl http://127.0.0.1:8080/api/auth/invitations` without a token returns `missing authorization header`.
- `curl http://127.0.0.1:8080/api/account/export` without a token returns `missing authorization header`.
- `curl -k https://127.0.0.1:3443/` returns HTTP `200`.
- `docker compose exec ... \d account_invitations` confirms the invitation table and indexes exist.

## Phase 1 Foundation Started

### Completed

- Created project structure for React frontend and Rust backend.
- Added PostgreSQL schema migration for users, foods, meals, goals, admin settings, audit logs, and households.
- Added application-level encryption at rest for user profiles, foods, meal logs, and goals.
- Added HMAC blind indexes for email and barcode lookup without storing plaintext lookup values.
- Implemented first-user-admin registration rule.
- Implemented JWT login and authenticated API access.
- Implemented local food creation/search and meal logging APIs.
- Implemented daily macro totals and editable goals.
- Implemented admin settings foundation.
- Added federation status endpoint with privacy-first defaults.
- Added health provider adapter trait for future integrations.
- Added Docker Compose, service Dockerfiles, and environment template.
- Added required documentation files.

### Remaining

- Add passkeys/WebAuthn.
- Add household membership and shared foods.
- Add OCR review workflow.
- Add health provider implementations.
- Add automated backend and frontend test suites.

### Architecture Decisions

- Use JWT for the first authentication pass; add device/session tables later.
- Store meal macro snapshots at log time inside encrypted meal payloads.
- Default foods to `visibility='local'`.
- Serve OpenAPI JSON from the backend with `utoipa`.
- Keep federation disabled and metadata-only until explicit sharing flows exist.
- Use XChaCha20-Poly1305 for app-level ciphertext and HMAC-SHA256 blind indexes for equality lookups.

### Known Issues

- Host environment currently lacks Rust/Cargo, so backend verification should be run through Docker or on a machine with Rust installed.
- Frontend dependencies must be installed before local Vite commands can run.
- Docker CLI is present in the current environment, but the Docker daemon socket was unavailable during verification.
- Losing `DATA_ENCRYPTION_KEY` makes encrypted user data unrecoverable; key rotation tooling is not implemented yet.

### Technical Debt

- Runtime admin settings are persisted but not yet merged back into effective config for every feature gate.
- Auth currently uses bearer JWTs without persistent session/device records.
- API tests are not yet present.
- Encrypted food search currently decrypts a bounded recent result set and filters in application code.
- Meal date buckets remain plaintext for daily dashboard queries.

### New Dependencies

- Backend: Axum, Tokio, SQLx, Utoipa, Argon2, jsonwebtoken, tower-http, tracing, XChaCha20-Poly1305, HMAC-SHA256.
- Frontend: React, Vite 8, TypeScript 6, lucide-react.

### API Changes

- Added `/api/health/*`.
- Added `/api/auth/*`.
- Added `/api/foods/*`.
- Added `/api/meals/*`.
- Added `/api/goals/*`.
- Added `/api/admin/settings`.
- Added `/api/federation/status`.

### Database Changes

- Added initial PostgreSQL migration `0001_initial.sql`.
- Added encryption migration `0002_encrypt_user_payloads.sql`.
- User-owned payload columns now store ciphertext instead of plaintext nutrition/profile/log data.
- Existing plaintext rows require a manual re-encryption migration before applying `0002_encrypt_user_payloads.sql`.

### Verification

- `docker compose config` succeeds.
- `npm run build` succeeds for the frontend.
- `npm audit --audit-level=high` reports zero vulnerabilities after Vite dependency updates.
- Backend compile and formatting checks are pending because Rust/Cargo/rustfmt are not installed and Docker daemon access is unavailable.

## Phase 2 Health Integration Foundation

### Completed

- Added encrypted health sample storage.
- Added encrypted health connection metadata storage.
- Added health provider descriptors for Mock, Health Connect, Samsung Health, Apple Health, and Garmin.
- Added direct mock provider sync for local validation.
- Added manual health sample import endpoint for bridge/export flows.
- Added Android Samsung Health bridge scaffold for phone-side permissions, daily sample reads, and encrypted backend upload.
- Added Apple Health provider support and a native SwiftUI iOS HealthKit bridge for scoped encrypted sample upload.
- Added scoped health bridge tokens with blind-index lookup, encrypted metadata, expiry, revocation, and Settings > Devices QR/payload pairing management.
- Added backend tests for bridge token creation, expiry, revocation, scoped sample writes, and rejection as normal session tokens.
- Mark Samsung Health bridge uploads as connected after successful backend sample insert.
- Added daily health summary endpoint with decrypted totals.
- Added frontend Health tab with provider status, mock sync, manual sample entry, daily totals, and sample list.
- Updated OpenAPI annotations for health provider and sample endpoints.
- Updated documentation for provider modes, encrypted health storage, and remaining bridge work.

### Remaining

- Build the Android Health Connect bridge/export flow.
- Validate and harden Samsung Health bridge builds on a physical Android device.
- Validate and harden the Apple Health bridge on a physical iPhone with a signed HealthKit-capable app ID.
- Add Garmin OAuth, token encryption, and provider API sync.
- Add provider-specific deduplication tests.
- Add sleep/intake/workout insights.

### Architecture Decisions

- Store exact health sample values, sample kinds, and sample timestamps in encrypted payloads.
- Keep `provider_id` and `recorded_date` plaintext for adapter bookkeeping and daily dashboard queries.
- Use HMAC blind indexes for provider source sample IDs to support idempotent sync without storing source IDs.
- Treat native mobile health stores as bridge/import providers from the web app.

### Known Issues

- Health Connect, Samsung Health, and Apple Health are not directly readable from the web frontend; they need a trusted bridge or export flow.
- Garmin is represented as an adapter slot, but OAuth/token sync is not implemented.

### Technical Debt

- Runtime admin settings for health providers are accepted but not yet merged into effective feature flags.
- Health trend queries decrypt bounded ranges in the backend; broader analytics still need aggregation limits and pagination if ranges grow beyond the current 90-day cap.

### API Changes

- Added `GET /api/health/providers`.
- Added `GET /api/health/daily`.
- Added `GET /api/health/trends`.
- Added `POST /api/health/samples`.
- Added `GET /api/health/bridge-tokens`.
- Added `POST /api/health/bridge-tokens`.
- Added `DELETE /api/health/bridge-tokens/{token_id}`.
- Added `POST /api/health/sync`.

### Database Changes

- Added migration `0003_health_integrations.sql`.
- Added migration `0010_health_bridge_tokens.sql`.
- Added `health_connections`.
- Added `health_samples`.
- Added `health_bridge_tokens`.

### Verification

- `docker compose config` succeeds.
- `npm run build` succeeds for the frontend.
- `npm audit --audit-level=high` reports zero vulnerabilities.
- `docker run --network pantrypulse_default ... cargo test api::health::tests:: -- --test-threads=1` passes bridge token integration tests against PostgreSQL when `PANTRYPULSE_TEST_DATABASE_URL` is set.
- `docker compose up -d --build` succeeds and serves the rebuilt backend/frontend stack.
- Host-side Rust formatting checks remain pending because Rust/Cargo/rustfmt are not installed locally.

## Phase 3 OCR, AI, And Household Sharing Foundation

### Completed

- Added encrypted food-entry draft storage for OCR and AI review flows.
- Added local OCR/plain-text nutrition parser for draft creation.
- Added AI status endpoint and gated AI draft creation endpoint.
- Enforced review-before-save by creating foods only through draft confirmation.
- Added household membership table.
- Added encrypted household creation and listing APIs.
- Added household food sharing through food visibility updates.
- Tightened household and instance visibility checks for draft confirmation and food sharing.
- Added frontend Scan tab for OCR text parsing, AI drafts, draft review, confirmation, and household creation.
- Updated API, architecture, security, deployment, Docker, README, changelog, and progress documentation.

### Remaining

- Add real OCR service container integration.
- Add nutrition label image upload/object storage flow.
- Add OCR confidence scoring and per-field provenance.
- Implement cloud/local/custom AI provider adapters.
- Add household invitations and member management.
- Add automated backend tests for OCR/AI drafts and household sharing.

### Architecture Decisions

- Store raw OCR text, AI prompts, parsed nutrition fields, and draft warnings as encrypted draft payloads.
- Keep draft `source` and `status` plaintext for review queues.
- Keep OCR and AI output as drafts until explicit confirmation.
- Household names are encrypted; household membership IDs remain plaintext for authorization checks.

### Known Issues

- The OCR parser is heuristic text parsing, not a real OCR engine.
- AI provider calls are not implemented; enabled local/custom AI modes currently use the same draft parser path.
- Household sharing has owner-created households only; invite flow is not implemented.

### Technical Debt

- Runtime admin settings are still not merged into effective feature flags.
- Shared food visibility is implemented, but no frontend control exists for sharing existing non-draft foods.
- Draft confirmation creates a food but does not yet preserve field-level OCR confidence metadata.

### API Changes

- Added `GET /api/ocr/drafts`.
- Added `POST /api/ocr/drafts`.
- Added `POST /api/ocr/drafts/{draft_id}/confirm`.
- Added `GET /api/ai/status`.
- Added `POST /api/ai/food-drafts`.
- Added `GET /api/households`.
- Added `POST /api/households`.
- Added `PATCH /api/foods/{food_id}/share`.

### Database Changes

- Added migration `0004_phase3_ocr_ai_households.sql`.
- Added `household_members`.
- Added `food_entry_drafts`.

### Verification

- `docker compose config` succeeds.
- `npm run build` succeeds for the frontend.
- `npm audit --audit-level=high` reports zero vulnerabilities.
- Backend compile and formatting checks remain pending because Rust/Cargo/rustfmt are not installed and Docker daemon access is unavailable.
- Vite dev server reports ready at `http://localhost:5174/`.
- `docker compose build backend` is blocked by the missing Docker daemon socket at `/Users/gramzon/.docker/run/docker.sock`.

## Phase 4 Household Features

### Completed

- Added encrypted household shared meal storage and API endpoints.
- Added encrypted household recipe storage and API endpoints.
- Added encrypted household challenge and challenge check-in storage.
- Added household analytics computed from explicit shared household records.
- Added frontend Household workspace for shared meals, recipes, challenges, check-ins, and analytics.
- Kept personal meal logs and health samples out of household analytics by default.
- Updated API, architecture, security, README, changelog, and progress documentation.

### Remaining

- Add household invitations and member management.
- Add shared meal-to-personal-log copying.
- Add recipe editing, deleting, and recipe-to-food conversion.
- Add challenge leaderboards and richer participant display names.
- Add automated backend tests for shared meals, recipes, challenges, and analytics.

### Architecture Decisions

- Store shared household collaboration payloads as encrypted records separate from personal meal logs.
- Keep household IDs, membership IDs, challenge metrics, and date buckets plaintext for authorization and bounded analytics.
- Treat challenge check-ins as explicit shared values, rather than reading private health samples automatically.
- Compute household analytics from shared meals, recipes, and challenges only.

### Known Issues

- Household membership is still owner-only because invitations are not implemented.
- Challenge progress displays user-submitted totals, but not member-level leaderboards.
- Shared recipes are create/list only in this phase.

### Technical Debt

- Household features are concentrated in `api/households`; split submodules as behavior grows.
- Shared meal logging does not yet create personal meal log entries.
- Challenge check-in timestamps reuse `created_at` on update; a separate `updated_at` column would be clearer.

### API Changes

- Added `GET /api/households/{household_id}/analytics`.
- Added `GET /api/households/{household_id}/shared-meals`.
- Added `POST /api/households/{household_id}/shared-meals`.
- Added `GET /api/households/{household_id}/recipes`.
- Added `POST /api/households/{household_id}/recipes`.
- Added `GET /api/households/{household_id}/challenges`.
- Added `POST /api/households/{household_id}/challenges`.
- Added `POST /api/households/{household_id}/challenges/{challenge_id}/checkins`.

### Database Changes

- Added migration `0005_phase4_household_features.sql`.
- Added `household_shared_meals`.
- Added `household_recipes`.
- Added `household_challenges`.
- Added `household_challenge_checkins`.

### Verification

- `docker compose config` succeeds.
- `npm run build` succeeds for the frontend.
- `npm audit --audit-level=high` reports zero vulnerabilities.
- Backend compile and formatting checks remain pending because Rust/Cargo/rustfmt are not installed and Docker daemon access is unavailable.
- `docker compose build backend` is blocked by the missing Docker daemon socket at `/Users/gramzon/.docker/run/docker.sock`.

## Updated Blueprint Stabilization And Frontend Refactor

### Completed

- Updated the backend Docker builder image to `rust:bookworm`.
- Split `App.tsx` from a monolithic file into app orchestration plus page, layout, route, component, context, hook, feature, theme, and utility layers.
- Added a persistent theme system with `system`, `light`, `dark`, and `oled` preferences.
- Added CSS variable theme tokens for light, dark, and OLED dark modes.
- Added lightweight hash-based route synchronization for the existing app screens.
- Added feature folder scaffolding matching the updated blueprint boundaries.
- Split live page views into focused page/feature modules.

### Remaining

- Continue moving deeper subcomponents out of larger feature views as they grow.
- Add route-level code splitting when the app grows beyond the current prototype.
- Expand barcode scanning/Open Food Facts coverage with tests and richer import metadata.
- Add import/export, privacy dashboard, and session/device management.

### Refactors

- `frontend/src/App.tsx` now owns app-level state and screen orchestration only.
- `frontend/src/pages/AppPages.tsx` is now a compatibility re-export only.
- `frontend/src/pages/AuthPage.tsx` owns authentication UI.
- `frontend/src/pages/TodayPage.tsx` owns the daily dashboard.
- `frontend/src/features/goals/GoalsView.tsx`, `features/health/HealthView.tsx`, `features/households/HouseholdView.tsx`, and `features/admin/AdminView.tsx` own their feature views.
- `frontend/src/layouts/AppLayout.tsx` owns the authenticated shell, status strip, theme selector, and bottom navigation.
- `frontend/src/contexts/ThemeContext.tsx` owns theme preference persistence and applied theme state.
- `frontend/src/routes/routes.tsx` owns screen definitions and hash route parsing.

### Technical Debt

- `HouseholdView` is still large because shared meals, recipes, and challenges are implemented together; split it into subcomponents when editing those workflows next.
- The router is intentionally lightweight hash routing; `react-router-dom` can replace it when dependency expansion is approved.
- Legacy Log and Scan page components were removed after the unified add flow replaced them.

### API Changes

- None.

### Database Changes

- None.

### Docker Changes

- Changed backend Docker builder image from floating `rust:bookworm` to `rust:1.88-bookworm`.

### Verification

- `npm run build` succeeds for the frontend.

## Continuation Plan V2 Navigation And Unified Add

### Completed

- Replaced the bottom navigation model with `Today`, `Health`, `+`, and `Settings`.
- Added an emphasized circular `+` navigation action for the unified intake flow.
- Added a unified quick-add surface covering search, recent foods, favorites placeholder, barcode scan, nutrition scan, quick log, and manual entry.
- Added `@zxing/browser` barcode scanning from the device camera.
- Added `tesseract.js` browser OCR so nutrition label scanning works without AI.
- Kept OCR results as review drafts; extracted OCR text is never auto-saved as a food.
- Added a backend barcode lookup endpoint that checks encrypted local/user-accessible foods before returning an Open Food Facts import draft.
- Added a backend OCR provider abstraction for local Tesseract, future AI enhancement, and future cloud OCR.
- Moved Goals, Household, and Admin behind the Settings screen.
- Split `AppPages.tsx` into focused page and feature modules; the old file now only re-exports active views.
- Removed obsolete pre-v2 Log and Scan page implementations.
- Added scanner reliability handling for unsupported cameras, denied permissions, camera-in-use errors, duplicate barcode debounce, in-flight lookup protection, stale result clearing, and clear not-found fallbacks into manual entry or nutrition scan.
- Added direct barcode-to-today meal logging with shared portion/gram amount controls and macro previews.
- Added per-user favorite foods with `food_favorites`, `PATCH /api/foods/{food_id}/favorite`, `is_favorite` food responses, and quick-add favorite toggles.
- Added Settings > Data account export and password-confirmed account deletion backed by `/api/account/export` and `DELETE /api/account`.
- Changed macro targets to use frontend calorie percentages for protein, carbs, and fat, with grams derived from target calories for the existing backend API.
- Added backend unit tests for Open Food Facts barcode import draft mapping.
- Added frontend Vitest coverage for macro percentage conversion and GoalsView calorie-scaled save payloads.
- Updated frontend nginx to serve HTTPS, redirect HTTP to HTTPS, and provide a development self-signed fallback certificate that can be replaced by mounted production certificates.
- Updated bottom navigation to `Today`, `Health`, `+`, `Diary`, and `Settings`.
- Added a Diary screen with previous/next day navigation, date selection, daily macro totals, grouped meal timeline, and meal deletion.
- Moved authenticated technical indicators into admin-only Settings > Admin, including instance/API/provider/privacy/build/diagnostic details.
- Simplified the authenticated topbar to the product label, current page title, and compact backend status dot.

### Remaining

- Add Playwright/mobile-device scanner flow coverage with mocked camera and barcode results.
- Add backend support for diary edit, copy meal, repeat meal, and copy-day actions.
- Add tests for favorite permissions and shared/instance favorite behavior.
- Expand frontend validation coverage beyond macro conversion into full form error-state coverage.
- Add field-level OCR confidence/provenance when the OCR provider abstraction is wired to backend image processing.
- Add scanner error-state tests and backend tests for barcode lookup/Open Food Facts mapping.
- Add household invitations and member management.

### API Changes

- Added `GET /api/foods/barcode/{barcode}/lookup`.
- Added `PATCH /api/foods/{food_id}/favorite`.

### Dependency Changes

- Added `@zxing/browser`.
- Added `tesseract.js`.

### Verification

- `npm run build` succeeds for the frontend.
- `npm run test` passes for frontend macro conversion and GoalsView coverage.
- `npm audit --audit-level=high` reports zero vulnerabilities after adding frontend test dependencies.
- `npm install @zxing/browser tesseract.js` completed with zero npm vulnerabilities.
- `docker compose build frontend` succeeds with HTTPS nginx configuration.
- `docker run ... pantrypulse-frontend nginx -t` succeeds when the Compose `backend` hostname is mapped.
- `docker compose build backend` succeeds using `rust:1.88-bookworm`.
- `docker run ... cargo test` passes for backend unit tests.

## Navigation Diary And Shopping List Foundation

### Completed

- Added `Diary` to the bottom navigation and kept `+` centered in the five-item nav.
- Moved technical authenticated status visuals into admin-only `Settings > Admin`.
- Added a Diary screen with day navigation, macro totals, grouped meal history, and meal deletion using existing meal APIs.
- Added encrypted shopping list storage with private and household visibility.
- Added shopping list item storage with encrypted item names, quantities, and units.
- Added shopping list APIs for list create/read/update/delete and item add/update/delete/check-off behavior.
- Added `Settings > Shopping` UI for creating private/household lists, adding manual or food-based items, checking items off, editing quantity/unit, and removing items.
- Added move-to-pantry support for checked or purchased shopping items.

### Remaining

- Add backend tests for shopping list private/household authorization rules.
- Add diary edit, copy meal, repeat meal, and copy-day backend endpoints.

### API Changes

- Added `GET /api/shopping-lists`.
- Added `POST /api/shopping-lists`.
- Added `GET /api/shopping-lists/{list_id}`.
- Added `PATCH /api/shopping-lists/{list_id}`.
- Added `DELETE /api/shopping-lists/{list_id}`.
- Added `POST /api/shopping-lists/{list_id}/items`.
- Added `PATCH /api/shopping-lists/{list_id}/items/{item_id}`.
- Added `DELETE /api/shopping-lists/{list_id}/items/{item_id}`.
- Added `POST /api/shopping-lists/{list_id}/items/{item_id}/move-to-pantry`.

### Database Changes

- Added migration `0007_shopping_lists.sql`.
- Added `shopping_lists`.
- Added `shopping_list_items`.

### Verification

- `npm run test` passes for the frontend.
- `npm run build` succeeds for the frontend.
- `docker run ... cargo test` passes for backend unit tests.
- `docker compose config` succeeds.
- `docker compose build backend` succeeds.
- `docker compose build frontend` succeeds.
- `docker compose up -d` starts backend, frontend, and PostgreSQL successfully.

## Phase 6 Recipes Implementation

### Completed

- Added encrypted first-class recipe storage with private and household visibility.
- Added recipe APIs for create/read/update/delete.
- Added pantry-aware recipe responses that mark ingredient availability and highlight recipes where every ingredient is covered by pantry inventory.
- Added recipe logging that creates meal log snapshots and pulls scaled ingredient quantities from matching pantry items.
- Added regular food meal logging pantry consumption for matching food-based pantry items.
- Added missing-ingredient shopping list flow that adds pantry gaps to an existing list or creates a recipe list.
- Added `Settings > Recipes` UI for creating recipes, viewing pantry-ready recipes, logging recipes, deleting recipes, and adding missing ingredients to shopping.
- Re-pinned the backend Docker builder image to `rust:1.88-bookworm` to match Docker documentation.

### Remaining

- Add backend authorization tests for recipe private/household access and owner-only editing.
- Add frontend tests for recipe creation, pantry-ready highlighting, logging, and shopping actions.
- Add richer pantry quantity normalization and unit conversion for recipe matching.
- Add recipe editing UI.

### API Changes

- Added `GET /api/recipes`.
- Added `POST /api/recipes`.
- Added `GET /api/recipes/{recipe_id}`.
- Added `PATCH /api/recipes/{recipe_id}`.
- Added `DELETE /api/recipes/{recipe_id}`.
- Added `POST /api/recipes/{recipe_id}/log`.
- Added `POST /api/recipes/{recipe_id}/add-missing-to-shopping-list`.
- Extended `POST /api/meals` with optional `pull_from_pantry`.

### Database Changes

- Added migration `0009_recipes.sql`.
- Added `recipes`.
- Added `shopping_list_items_recipe_idx`.

### Verification

- `docker run ... cargo test` passes for backend unit tests.
- `npm run test` passes for the frontend.
- `npm run build` succeeds for the frontend.
- `docker compose config` succeeds.
- `docker compose build backend` succeeds.
- `docker compose build frontend` succeeds.
- `cargo fmt --check` could not run because the `rust:1.88-bookworm` image does not include `cargo-fmt`.

## Phase 7 External Recipe Providers

### Completed

- Added `RECIPE_PROVIDERS_ENABLED` and `THEMEALDB_API_KEY` configuration.
- Added external recipe provider endpoints for provider status, search, detail review, and import.
- Added TheMealDB V1 integration using search, filter, and lookup endpoints.
- Kept external provider results transient until explicit user import.
- Added `Settings > Recipes` import UI for searching TheMealDB, reviewing ingredients, choosing visibility, and importing into encrypted local recipes.
- Updated Docker, deployment, API, architecture, security, README, changelog, and plan documentation for external recipe providers.

### Remaining

- Add provider trait/module split before adding a second provider.
- Add provider-specific tests with mocked HTTP responses.

### API Changes

- Added `GET /api/recipes/external/providers`.
- Added `GET /api/recipes/external/search`.
- Added `GET /api/recipes/external/{provider}/{external_id}`.
- Added `POST /api/recipes/external/{provider}/{external_id}/import`.

### Configuration Changes

- Added `RECIPE_PROVIDERS_ENABLED`.
- Added `THEMEALDB_API_KEY`.

### Verification

- `docker run ... cargo test` passes for backend unit tests.
- `npm run test` passes for the frontend.
- `npm run build` succeeds for the frontend.
- `docker compose config --quiet` succeeds.
- `docker compose build backend frontend` succeeds.
- `docker compose up -d` starts Postgres, backend, and frontend.
- `curl http://127.0.0.1:8080/api/health/live` returns `{"status":"ok"}`.
- `curl -k -I https://127.0.0.1:3443` returns `200`.

## Admin Status Role Cleanup

### Completed

- Replaced user-facing first-user-admin registration wording with `User registration` and `Create account`.
- Changed authenticated user responses to expose `is_admin` and omit the raw role string for non-admin users.
- Removed normal-user role visibility from profile and status screens.
- Hid the `Settings > Admin` tab for non-admin users.
- Moved technical provider status out of the Health screen; Health now shows user-friendly connection prompts and health samples.
- Removed the normal-user `Settings > Status` tab and moved technical status, diagnostics, build details, OpenAPI links, and provider details under `Settings > Admin`.
- Kept provider status rendering admin-only through the `/api/admin/provider-status` endpoint.
- Added admin-only provider diagnostics for Open Food Facts, TheMealDB, OCR, AI, recipe providers, food providers, and health providers.
- Added frontend tests for non-admin role/status hiding and admin-only provider status rendering.
- Added Playwright E2E coverage for non-admin Settings privacy, admin status/provider details, and Health connection copy.
- Added backend tests for user role serialization, admin permission checks, and `/api/admin/provider-status`.
- Updated API, architecture, security, README, changelog, and progress documentation.

### Remaining

- Continue Phase 8 beyond saved-recipe suggestions with richer nutrition editing and future meal planning.

### API Changes

- Added `GET /api/admin/provider-status`.
- Updated authenticated user JSON to include `is_admin`; raw `role` is serialized only for admin users.

### Verification

- `npm run build` succeeds for the frontend.
- `npm run test` passes 10 frontend tests.
- `npm run test:e2e` passes 4 Chromium E2E tests.
- `docker run ... cargo test` passes 9 backend unit tests.
- `git diff --check` passes.
- `docker compose config --quiet` succeeds.
- `docker compose build backend frontend` succeeds.
- `docker compose up -d` starts Postgres, backend, and frontend.
- `curl http://127.0.0.1:8080/api/health/live` returns `{"status":"ok"}`.
- `curl -k -I https://127.0.0.1:3443` returns `200`.
- `curl http://127.0.0.1:8080/api/admin/provider-status` without a token returns `missing authorization header`.

## Phase 8 Pantry And Goal-Aware Recipe Suggestions

### Completed

- Added `GET /api/recipes/suggestions` for authenticated saved-recipe suggestions.
- Suggestions score accessible encrypted recipes against current pantry coverage and the user's active calorie/macro goal.
- Suggestions return a suggested serving size, pantry score, goal score, total score, reasons, and missing ingredients for the suggested serving.
- Reused existing pantry availability, recipe logging, and missing-ingredient shopping list flows.
- Added `Settings > Recipes` Suggestions UI with log-suggested and add-missing actions.
- Added saved recipe editing for nutrition, servings, visibility, ingredients, and instructions.
- Added reviewed nutrition, ingredient, and instruction fields to external recipe import before encrypted recipe save.
- Extended `POST /api/recipes/external/{provider}/{external_id}/import` with optional reviewed recipe fields.
- Added backend and frontend regression tests for reviewed import and recipe editing.
- Updated OpenAPI registration, API docs, architecture, security notes, README, changelog, and progress documentation.

### Remaining

- Add broader meal-plan generation across multiple days and meals.
- Add backend authorization tests with real private/household recipe fixtures.
- Add frontend tests for suggestion rendering and suggested-serving actions.
- Add unit conversion so pantry scoring handles compatible units beyond exact unit strings.

### API Changes

- Added `GET /api/recipes/suggestions`.
- Extended `POST /api/recipes/external/{provider}/{external_id}/import` to accept reviewed servings, nutrition, ingredients, and instructions.

### Verification

- `npm run build` succeeds for the frontend.
- `npm run test` passes 12 frontend tests.
- `npm run test:e2e` passes 4 Chromium E2E tests when allowed to bind the Playwright dev server to localhost.
- `docker run ... cargo test` passes 14 backend unit tests.
- `git diff --check` passes.
- `docker compose up -d --build` rebuilds and starts Postgres, backend, and frontend.
- `curl http://127.0.0.1:8080/api/health/live` returns `{"status":"ok"}`.
- `curl -k -I https://127.0.0.1:3443` returns `200`.
- `curl http://127.0.0.1:8080/api/recipes/suggestions` without a token returns `401`.
- `cargo fmt --check` in a temporary Rust container reports existing formatting drift across backend files; no whole-backend formatting rewrite was applied in this feature pass.

## Pantry Foundation

### Completed

- Added encrypted pantry item storage with private and household visibility.
- Added pantry APIs for item create/read/update/delete, low-stock status, expiration dates, and depleted/restored status.
- Added `Settings > Pantry` UI for creating food-linked or manual pantry items, editing quantity/unit/location/threshold, tracking low-stock and expiring items, and deleting items.
- Added shopping list item conversion into pantry inventory while marking the shopping item checked and linking it to the created pantry item.

### Remaining

- Add backend tests for pantry private/household authorization rules.
- Add richer quantity normalization and unit conversion for pantry matching.
- Add low-stock shopping suggestions from pantry thresholds.
- Add expiry reminders and stale/depleted item cleanup workflows.

### API Changes

- Added `GET /api/pantry`.
- Added `POST /api/pantry`.
- Added `GET /api/pantry/{item_id}`.
- Added `PATCH /api/pantry/{item_id}`.
- Added `DELETE /api/pantry/{item_id}`.

### Database Changes

- Added migration `0008_pantry_items.sql`.
- Added `pantry_items`.
- Added `shopping_list_items.pantry_item_id` indexing for move-to-pantry links.

### Verification

- `npm run test` passes for the frontend.
- `npm run build` succeeds for the frontend.
- `docker run ... cargo test` passes for backend unit tests.
