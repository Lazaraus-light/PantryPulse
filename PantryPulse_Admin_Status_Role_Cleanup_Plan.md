# PantryPulse — Admin, Status, Registration Wording, and Role Visibility Cleanup Plan

Related documentation: [README](README.md), [Progress](PROGRESS.md), [Architecture](ARCHITECTURE.md), [Security](SECURITY.md), [API](API.md).

## Implementation Status

Core cleanup is implemented:

- Registration UI now uses `User registration` and `Create account`.
- Normal user profile/status UI no longer renders account role labels.
- The authenticated user response exposes `is_admin`; raw role serialization is omitted for non-admin users.
- `Settings > Admin` is hidden from non-admin users.
- Health provider diagnostics were replaced with simple connection prompts.
- Technical status, diagnostics, build details, OpenAPI links, and provider details now live under `Settings > Admin`.
- `Settings > Admin` now has sectioned Overview, Integrations, Diagnostics, and Security views with provider setup summaries.
- Admin provider diagnostics can be searched and filtered by setup state, availability, disabled state, provider type, status, and admin notes.
- The normal-user `Settings > Status` tab was removed.
- `GET /api/admin/provider-status` returns detailed provider diagnostics and requires admin permissions.
- A resumable `Today` setup checklist now guides users through profile metrics, BMR-based goals, first food logging, pantry setup, health data, and household setup while preserving existing flows.
- `Today` now includes next-action shortcuts and one-tap favorite/recent food logging with pantry pull enabled.
- `Today` now surfaces today's planned meals and stored leftovers with direct log actions.
- `Diary` now includes a 7/30 day progress summary for average calories, protein consistency, logged days, average steps, workout minutes, and weight direction using provider data with profile fallback.
- `Settings > Admin` now includes an operations queue, provider health counts, and security/privacy checklist for prioritized admin review.
- `Settings > Recipes` now includes encrypted weekly meal planning, planned-meal logging, repeat/move/skip/edit planner actions, consecutive-day batch planning, encrypted leftover tracking/logging, after-log leftover prompts, use-by defaults, grouped storage views, meal-plan shopping list generation, and account export/import support for planned meals and leftovers.
- `Settings > Pantry` now groups inventory by storage location and shows low-stock, expiry, and depleted indicators in each row.
- Frontend tests cover non-admin role/status hiding and admin provider notes.
- Backend tests cover user role serialization, admin permission checks, and provider-status access.
- Backend account-import unit tests now cover visibility, status, and leftover storage sanitization.
- Backend authorization tests now cover planned-meal and leftover update/log/delete attempts from another authenticated user.
- Playwright E2E tests cover non-admin Settings privacy, admin status/provider details, and Health connection copy.
- Registration now uses database-backed single-use ALTCHA challenge claims plus blind-index throttling for registration, login, and challenge issuance.
- Blind-index throttling now also covers invitation-code validation, barcode lookup, OCR draft creation, AI draft creation, and account import.
- Blind-index throttling now also covers account export, health sample uploads, health provider sync, and external recipe provider calls.

Remaining follow-up:

- Keep normal-user provider messages short and non-technical in Health or Devices only.
- Add a user-flow roadmap that improves first-run setup, daily logging, meal planning, insights, accessibility, and habit support without removing existing pantry, shopping, recipe, health, admin, security, or data-portability functionality.
- Continue broader pantry, shopping, account import, and suggestion interaction authorization tests.
- Add the end-user, security, and privacy improvements listed in the future iteration backlog below.

## Future Iteration Backlog

These items track remaining future work after the admin-only status consolidation.

### Product UX And User Flow Roadmap

PantryPulse should keep its current privacy-first, self-hosted, pantry-aware feature set while making the main user path feel closer to polished nutrition apps.

Comparable app lessons to keep in mind:

- MyFitnessPal-level speed: fast search, barcode logging, saved meals/recipes, reminders, and clear daily targets.
- Cronometer-level confidence: trustworthy nutrition details, trend views, biometrics, and deeper nutrient insight where the data exists.
- YAZIO-level habit flow: guided setup, visual progress, simple recipes, grocery list handoff, optional lifestyle tracking, and motivating but non-judgmental feedback.
- PantryPulse-specific advantage: private encrypted storage, account export/import/delete, household support, admin observability, pantry readiness, shopping-list handoff, and self-hosted deployment.

Do not remove or weaken existing functionality while improving flow:

- Keep the Rust backend, Docker support, PostgreSQL storage, encryption-at-rest model, ALTCHA registration, invitations, account export/import/delete, and admin-only diagnostics.
- Keep the current main navigation: `Today`, `Health`, `Add`, `Diary`, `Settings`.
- Keep barcode scanning, nutrition label OCR, manual food creation, favorites/recent foods, portion and gram logging, pantry pull on meal logging, and recipe logging.
- Keep private and household pantry, shopping, recipes, meal logging, health samples, bridge tokens, Samsung/Apple bridge scaffolds, Garmin/Health Connect provider slots, and admin provider diagnostics.
- Keep normal-user UI free of role labels, runtime details, provider diagnostics, OpenAPI links, missing environment variable names, and technical status panels.

#### Target First-Run Flow

1. User registers or logs in.
2. App offers a short setup checklist:
   - profile basics: name, weight, height, birth year, sex-for-BMR, optional body fat
   - goal: weight loss, maintenance, weight gain, or muscle gain
   - activity level and weekly pace
   - optional first pantry scan or manual pantry item
   - optional health device setup
   - optional household/invitation setup
3. User lands on `Today` with a clear next action:
   - `Add food`
   - `Scan barcode`
   - `Log again`
   - `Plan meal`
   - `Connect health data`

Best-practice requirements:

- Onboarding must be skippable and resumable.
- Goal suggestions must remain editable and must not silently overwrite user-entered targets.
- Profile metrics should explain why they are used: BMI, BMR, maintenance calories, goal suggestions, and weight trend projection.
- No setup screen should require household, provider, pantry, or recipe use before basic food logging works.

#### Target Daily Logging Flow

`Today` should become the fastest path for repeat use.

Recommended flow:

1. Show calorie and macro progress at a glance.
2. Show the most useful next action based on current state:
   - no meals today: `Add first meal`
   - recently logged foods exist: `Log again`
   - recipes are pantry-ready: `Cook from pantry`
   - shopping list has checked items: `Move checked to pantry`
   - device not connected: small `Connect device` prompt
3. Let users copy/edit/delete meals without leaving Today.
4. Add `usual meals` or `log again` shortcuts for common combinations.
5. Keep a lightweight weekly summary reachable from Today or Diary.

Acceptance criteria:

- A returning user can log a recent food in two or three taps.
- A scanned barcode can still be applied directly to a meal, pantry, or shopping list.
- Portion and gram controls remain available for label-accurate logging.
- Manual food entry remains available whenever lookup or scanning fails.

#### Target Diary Flow

Diary should be the history and trend surface, not just a duplicate of Health.

Recommended flow:

1. Date navigation remains prominent.
2. Meal history stays grouped by meal type.
3. Workout history and other health samples remain visible.
4. Weight graph shows actual trend against the selected goal pace.
5. Add weekly/monthly summaries:
   - average calories
   - protein consistency
   - logged days
   - exercise minutes
   - weight movement versus expected goal path
6. Add optional notes/mood/symptoms only if they do not crowd out food logging.

Acceptance criteria:

- Diary makes it obvious whether the user is moving toward their goal.
- Health entries are not duplicated between grouped activity rows and raw sample rows.
- The user can edit or copy a past meal and preserve pantry-pull behavior.

#### Target Recipes, Meal Planning, Pantry, And Shopping Flow

This is PantryPulse's main differentiator and should stay central.

Recommended flow:

1. Recipes remain searchable and filterable by pantry readiness.
2. Recipe cards keep per-serving calorie estimates and selected-serving calorie estimates.
3. Users can log a recipe and optionally pull ingredients from pantry.
4. Users can add missing recipe ingredients to shopping with selected servings.
5. Add weekly meal planning:
   - assign recipes or foods to future dates and meal types
   - log planned meals to Diary
   - generate shopping list from planned meals
   - preserve pantry-ready highlighting
6. Extend leftovers and batch-cooking support:
   - current slice supports encrypted leftover records, remaining servings, fridge/freezer/pantry storage labels, use-by defaults, grouped storage views, after-log save prompts, and logging leftovers later
   - next slice should add richer freezer inventory views, persistent reminder settings, and notification surfaces
   - build on the current repeat, move, skip, and consecutive-day batch-planning shortcuts
7. Improve pantry quality of life:
   - low-stock reminders
   - expiration grouping
   - quick restock from shopping history
   - unit conversion and quantity normalization where reasonable
8. Improve shopping quality of life:
   - group by category/aisle if known
   - keep checked-item actions
   - move checked items to pantry in bulk
   - preserve barcode scan-to-list

Acceptance criteria:

- A user can go from recipe suggestion to shopping list without manually retyping ingredients.
- A user can see which recipes are cookable with pantry items.
- A user can convert shopping progress into pantry inventory without duplicate typing.

#### Target Health And Device Flow

Health should stay user-centered and non-technical.

Recommended flow:

1. Show steps, calories burned, workout minutes, sleep, weight, and body-fat trend.
2. Show provider connection prompts in plain language.
3. Keep manual health logging for users without sync.
4. Add provider-specific onboarding steps for Samsung Health, Apple Health, Health Connect, Garmin, and mock/demo mode.
5. Add user-facing sync history:
   - last successful import
   - samples imported
   - provider connected/not connected
   - action needed, without env vars or stack details
6. Keep technical provider diagnostics under Admin only.

Acceptance criteria:

- A non-admin user never sees provider configuration details.
- A user without device sync can still log useful health data manually.
- Weight/body-fat samples can update encrypted profile metrics only by explicit user action.

#### Target Data, Privacy, And Trust Flow

Data ownership should be visible but not scary.

Recommended flow:

1. Keep data export, import, and account deletion in Settings > Data.
2. Add import preview before writing:
   - record counts
   - skipped records
   - conflict handling
   - ownership rebinding summary
3. Add deletion checklist:
   - download reminder
   - password confirmation
   - `DELETE` confirmation
   - clear post-delete sign-out
4. Add privacy dashboard:
   - encrypted data classes
   - shared household data classes
   - provider data sent/received
   - account export contents

Acceptance criteria:

- Users understand what data is stored, encrypted, shared, exported, imported, and deleted.
- Account deletion remains scoped to the authenticated user only.
- Account import never overwrites another user's data.

#### General UX Best Practices

- Prefer progressive disclosure: keep advanced fields collapsed unless needed.
- Every empty state should include the next useful action.
- Keep destructive actions confirmed and reversible only where the backend supports reversal.
- Use consistent button labels: `Add`, `Log`, `Save`, `Import`, `Export`, `Delete`.
- Use short human copy for normal users and reserve operational language for Admin.
- Preserve local form input during temporary network errors where possible.
- Show loading states close to the affected action, not only as a global bar.
- Keep touch targets large enough for mobile and keyboard focus visible for desktop.
- Add keyboard and screen-reader coverage for Add, Diary, Settings, Recipes, Pantry, Shopping, Health, Data, and Admin.
- Avoid adding fasting, mood, water, reminders, or AI photo features in a way that slows down the core food logging path.

### Status Consolidation Under Admin

`Settings > Status` should not remain a normal user-facing tab. Technical status, diagnostics, runtime configuration, provider details, OpenAPI links, build information, and privacy guardrail counts should live under:

```text
Settings > Admin > Status
```

Implementation status: completed for the current frontend surface.

Completed changes:

- Remove the `Status` settings tab for normal users.
- Move status content into an admin-owned status/diagnostics view.
- Keep `ProviderStatusList` admin-only.
- Keep a simple backend reachability indicator in the app shell if needed, without exposing runtime or provider diagnostics.
- Keep Health and Devices focused on user actions such as connecting Samsung Health, Garmin, Health Connect, and bridge tokens.
- Add E2E coverage proving normal users cannot see a Status tab, provider diagnostics, build details, OpenAPI links, admin notes, or runtime configuration.
- Keep backend tests proving direct requests for detailed provider status data require admin permissions.

Acceptance criteria:

- Normal users see no `Status` tab in Settings.
- Normal users receive only user-safe connection prompts and cannot fetch admin status details.
- Admin users see an `Admin > Status` or `Admin > Diagnostics` section with provider, runtime, API, build, federation, and integration information.
- Existing `/api/admin/provider-status` remains admin-only.
- Any public health check endpoint returns only minimal availability data and no configuration details.

### End-User Improvements

Priority improvements for future product iterations:

- Simplify Settings into task-focused areas: Profile, Goals, Household, Pantry, Shopping, Recipes, Devices, Theme, Data, and Admin for admins only.
- Add a first-run setup path for goals, pantry basics, device connection, and optional household/invitation setup.
- Add `Log again`, `usual meals`, and recent-meal shortcuts to Today and Add.
- Add weekly and monthly Diary summaries for calories, macros, protein consistency, logged days, activity, and weight movement versus goal path.
- Add lightweight reminders only after the core flows are stable: meal logging, water, weigh-ins, pantry expiry, and low stock.
- Add optional water tracking if it stays simple and does not crowd out food logging.
- Consider optional fasting, mood, symptom, and notes tracking only after food logging, recipe planning, and health sync are smooth.
- Improve account data import with a preview step, conflict summary, skipped-record details, and a confirmation before writing restored data.
- Improve account deletion with clearer warnings, export reminder, password confirmation, and a post-delete sign-out path that does not leak stale local state.
- Polish invitation UX with copyable invite links, accepted/revoked/expired states, optional email delivery, and clearer recipient restrictions.
- Improve barcode scan flows with one-tap retry, manual fallback, quantity presets, and clear source labels for local foods versus Open Food Facts drafts.
- Add pantry quality-of-life behavior: low-stock reminders, expiration grouping, quick restock from shopping lists, stale item cleanup, and better unit conversion.
- Add recipe and meal-planning quality-of-life behavior: weekly planning, leftovers, batch cooking, shopping-list grouping by aisle/category, and serving-size adjustments.
- Improve health-device onboarding with provider-specific setup steps for Samsung Health, Health Connect, Garmin, and mock/demo mode.
- Add sync history that uses user-friendly wording instead of diagnostics, such as last successful import and items imported.
- Improve accessibility with keyboard coverage, screen-reader labels, focus states, error summaries, and mobile touch-target checks.
- Improve offline and poor-network behavior with clear retry states and local draft protection for forms.

### Security And Privacy Improvements

Priority improvements for future security and privacy iterations:

- Move all technical status surfaces under Admin and remove normal-user access to runtime, build, provider, and diagnostics details.
- Review all status, provider, AI, OCR, health, recipe-provider, and federation endpoints for least-privilege response shapes.
- Add passkeys/WebAuthn or another phishing-resistant second factor for admin accounts.
- Add persistent session and device management with refresh-token rotation, per-device revocation, and visible last-used metadata.
- Extend rate limiting and throttling beyond the currently covered auth, invitation, barcode, OCR, AI draft, recipe provider, health upload/sync, and account data surfaces to any new provider integrations as they are added.
- Continue hardening ALTCHA with operational monitoring and stale challenge cleanup policies.
- Add a CSRF strategy before using cookie-based auth, or document why bearer-token storage remains the chosen model.
- Expand audit logs for admin status access, settings changes, invitation creation/revocation, account import/export, account deletion, bridge-token creation/revocation, and failed authorization checks.
- Add encryption key rotation and re-encryption tooling for `DATA_ENCRYPTION_KEY`.
- Add backup and restore guidance that covers encrypted PostgreSQL data, environment keys, and user export/import boundaries.
- Add a privacy dashboard showing what data classes are stored, what is encrypted, what is shared with households, and what may be sent to third-party providers.
- Review third-party provider minimization for Open Food Facts, TheMealDB, OCR, AI providers, Garmin, Samsung Health, and Health Connect.
- Ensure provider tokens, bridge tokens, invitation tokens, ALTCHA payloads, and exported account data are never logged.
- Add dependency scanning, container scanning, and secret scanning to CI.
- Add security-header checks for CSP, HSTS, frame restrictions, referrer policy, and permissions policy.
- Add tests proving account deletion only targets the authenticated user and does not accept user-supplied target IDs.
- Add import safety tests that prove restored data is re-owned by the authenticated account and cannot overwrite another user's data.

### Future Implementation Order

1. Add first-run setup checklist and resumable onboarding for profile, goals, pantry, devices, and household.
2. Add Today `Log again`/`usual meals` shortcuts and lightweight next-action prompts.
3. Add Diary weekly/monthly summaries and improve goal-progress storytelling.
4. Add batch-cooking inventory views, freezer reminders, and leftover reminder improvements.
5. Improve pantry/shopping quality of life: expiry groups, low-stock reminders, quick restock, checked-to-pantry bulk flow, and unit normalization.
6. Add user-safe connection summaries and sync history to Health and Devices.
7. Add privacy dashboard, data retention controls, and account import preview.
8. Add session/device management and admin MFA/passkey support.
9. Add CI security scanning and expand authorization, privacy, accessibility, and end-to-end user-flow regression tests.

## Purpose

This plan updates the latest PantryPulse direction with the completed admin/privacy cleanup and the next product UX roadmap.

The original cleanup covered five specific changes:

1. Provider status should not live under `Health`.
2. Technical status should move out of normal settings and into the admin panel.
3. Provider statuses should be visible in the admin panel.
4. First-user-admin registration wording should be simplified to `User registration`.
5. Normal users should not see role information or any role/admin visibility.

The continuing goal is to keep the regular user experience clean, fast, and privacy-preserving while giving admins a proper operational view and preserving PantryPulse's current pantry, shopping, recipe, health, household, data-portability, and self-hosted deployment functionality.

---

# Current Issue Summary

## Provider Status

Previous behavior:

```text
Technical status is still available as Settings > Status for normal users.
```

Current behavior:

```text
Technical status is under Settings > Admin only.
```

## Status Placement

Previous behavior:

```text
Settings > Status is a regular settings tab.
```

Current behavior:

```text
Status and diagnostics live under Settings > Admin.
```

This keeps regular users focused on food, health, pantry, shopping, recipes, devices, and account data instead of runtime diagnostics.

## Registration Wording

Current wording mentions:

```text
First user admin registration
```

This is too implementation-specific and can confuse users.

## Role Visibility

Current UI exposes user role information to normal users.

This should be hidden.

Normal users should not see:

```text
role
admin/user labels
permission labels
first user admin messaging
admin-only hints
```

---

# Desired Behavior

## Normal User Experience

Normal users should see a simple app experience:

```text
Today
Health
+
Diary
Settings
```

They should not see technical/admin concepts.

They should not see:

```text
Admin role
User role
First-user-admin language
Status tab
Provider diagnostic blocks
Developer status cards
Runtime/build details
OpenAPI links
```

## Admin Experience

Admins should see operational tools under:

```text
Settings > Admin
```

Admins may see:

```text
admin status
provider status
integration status
runtime config
registration mode
federation mode
OCR status
AI provider status
Open Food Facts status
TheMealDB status
health provider availability
```

---

# Navigation and Settings Placement

## Health Page

The Health page should focus on user health data only.

It should show:

```text
steps
weight
workouts
calories burned
sync summaries
recent health samples
```

It should not show technical provider status blocks unless they are presented in a user-friendly way.

Allowed user-facing provider message examples:

```text
Garmin is not connected.
Samsung Health is not connected.
Health Connect is not connected.
```

Avoid technical/admin-style diagnostics here.

---

# Settings > Admin > Status

`Settings > Status` should be retired as a normal user-facing settings tab.

Technical status should move under the admin panel.

Recommended placement:

```text
Settings > Admin > Status
```

or:

```text
Settings > Admin > Diagnostics
```

It should include:

```text
App mode
Local-only/federation status
Backend/API status
Provider availability
Open Food Facts status
TheMealDB status
OCR status
AI provider status
Health provider status
Build/version info
OpenAPI docs link
Diagnostics
```

Normal users should not see this section or receive these details from the backend.

---

# Settings > Admin

## Add Provider Status To Admin Panel

Provider status should be visible under:

```text
Settings > Admin
```

Admin should include an integrations/status section.

Recommended section:

```text
Admin > Provider Status
```

or:

```text
Admin > Integrations
```

## Admin Provider Status Should Include

```text
Open Food Facts
TheMealDB
OCR provider
AI provider
Health Connect
Samsung Health
Garmin
Mock health provider
Recipe providers
Food providers
```

## Admin Provider Status Should Show

For each provider:

```text
Enabled/disabled
Configured/not configured
Available/unavailable
Last sync/check if available
Required environment variable missing if applicable
Admin action needed
```

Example:

```text
Open Food Facts: enabled, reachable
Garmin: disabled, credentials not configured
AI provider: disabled
OCR: enabled, local Tesseract mode
TheMealDB: configured, reachable
```

---

# Role Visibility Rules

## Normal Users

Normal users should not see role information anywhere.

Hide from normal users:

```text
role badge
admin/user label
permission text
first-user-admin message
role field in profile
role in header/topbar
role in status cards
role in settings profile
```

## Admin Users

Admins may see role information only in admin-specific areas.

Allowed locations:

```text
Settings > Admin
Future user-management screen
```

## Suggested Rule

Frontend should use:

```ts
if (currentUser.is_admin) {
  showAdminOnlyInformation();
}
```

Do not display raw role strings to normal users.

---

# Registration Wording Change

## Current Problem

The phrase:

```text
First user admin registration
```

should be removed from the user-facing UI.

## Replacement Wording

Use:

```text
User registration
```

## Acceptable Supporting Text

For normal users:

```text
Create your PantryPulse account.
```

or:

```text
Register a user account to get started.
```

For admin-only documentation/status:

```text
The first activated user is granted admin permissions automatically.
```

This can exist in docs or admin-only status, but not in the regular registration UI.

---

# First-User Admin Behavior

## Keep Behavior

Do not remove the first-user-admin system.

The backend should still do:

```text
If there are no activated users, the first activated user becomes admin.
```

## Change Only Wording and Visibility

The implementation remains.

The user-facing registration page should simply say:

```text
User registration
```

---

# Frontend Implementation Tasks

## Task 1 — Update Registration UI

Search for:

```text
First user admin registration
first user
admin registration
```

Replace user-facing text with:

```text
User registration
```

or:

```text
Create user account
```

Do not expose first-user-admin behavior to normal users.

---

## Task 2 — Remove Role Visibility For Normal Users

Audit these likely areas:

```text
Topbar
Profile settings
Settings page
Status page
Health page
Admin page entry cards
User/session display components
```

Normal users should not see role labels.

---

## Task 3 — Restrict Admin UI

Ensure admin-only sections are only shown when:

```text
currentUser.is_admin === true
```

or equivalent backend-derived boolean.

Do not rely only on CSS hiding.

---

## Task 4 — Move Provider Status Out Of Health And Normal Settings

Health should not be the primary place for provider diagnostics.

Move technical provider status to:

```text
Settings > Admin > Status
```

Health and Devices can retain only simplified connection prompts.

Remove or hide the normal-user `Settings > Status` tab.

---

## Task 5 — Expand Provider Status In Admin

Create or update:

```text
frontend/src/features/admin/
```

Recommended components:

```text
AdminProviderStatus.tsx
AdminIntegrationsPanel.tsx
AdminRuntimeSettings.tsx
```

Provider status can reuse the existing status list component, but Admin should own the technical status surface.

---

## Task 6 — Reuse Status Components

Avoid duplicating provider status logic.

Recommended shared component:

```text
frontend/src/features/admin/ProviderStatusList.tsx
```

Use it in:

```text
Settings > Admin > Status
Settings > Admin > Integrations
```

Render differently if needed:

```text
compact mode for Admin overview
detailed mode for Admin diagnostics
```

Example props:

```ts
<ProviderStatusList adminProviders={adminProviderStatus} />
```

---

# Backend/API Requirements

## Provider Status Endpoint

If not already available, add or extend an endpoint:

```text
GET /api/admin/provider-status
```

Do not expose detailed provider status through a normal-user endpoint.

If a non-admin health check exists, keep it limited to coarse availability only.

## Admin-Only Provider Details

Some details should only be returned to admins:

```text
missing env variable names
configuration warnings
provider diagnostics
last error details
```

Normal status endpoints should return safe summaries only.

---

# Security Requirements

## Never Send Admin-Only Details To Normal Users

Normal users should not receive:

```text
detailed provider configuration
missing environment variable names
internal error traces
admin role data
other users' roles
```

## Backend Should Enforce Permissions

Do not rely only on frontend hiding.

Admin endpoints must require admin access.

---

# Suggested API Shape

## Public/Safe Health Check

```text
GET /api/healthz
```

Safe for unauthenticated infrastructure checks.

Returns:

```json
{
  "status": "ok"
}
```

No provider list, runtime configuration, build details, OpenAPI links, environment variable names, or admin notes should be returned here.

## Admin Provider Status

```text
GET /api/admin/provider-status
```

Admin only.

Returns:

```json
{
  "providers": [
    {
      "id": "open_food_facts",
      "name": "Open Food Facts",
      "enabled": true,
      "configured": true,
      "available": true,
      "last_checked_at": "2026-05-15T12:00:00Z",
      "admin_notes": []
    },
    {
      "id": "garmin",
      "name": "Garmin",
      "enabled": false,
      "configured": false,
      "available": false,
      "admin_notes": ["GARMIN_CLIENT_ID is not configured"]
    }
  ]
}
```

---

# UI Copy Guidelines

## Registration

Use:

```text
User registration
```

Avoid:

```text
First user admin registration
Admin registration
First account becomes admin
```

## Role

For normal users, avoid role language entirely.

Use:

```text
Account
Profile
Settings
```

Instead of:

```text
Role: User
Permissions: User
Admin: false
```

## Provider Status

For normal users:

```text
Garmin is not connected.
```

For admins:

```text
Garmin is disabled and credentials are not configured.
```

---

# Codex Continuation Prompt

```text
You are continuing development of the existing PantryPulse project.

Do not rewrite the project from scratch.

Current requested changes:

1. Technical status, diagnostics, and provider details belong under:
   - Settings > Admin > Overview
   - Settings > Admin > Integrations
   - Settings > Admin > Diagnostics
   - Settings > Admin > Security

2. Keep provider status visibility in the admin panel.
   Admins should be able to see provider availability/configuration for:
   - Open Food Facts
   - TheMealDB
   - OCR
   - AI provider
   - Health Connect
   - Samsung Health
   - Garmin
   - Mock health provider
   - recipe providers
   - food providers

3. Registration UI wording should not say:
   - First user admin registration
   Replace this with:
   - User registration

4. Normal users should not see role visibility.
   Remove/hide all role labels, role badges, admin/user labels, and permission text from the normal user UI.

5. Admin-only role/provider/configuration information may appear only under:
   - Settings > Admin
   - future user-management screens

6. Normal users should not see:
   - a Status settings tab
   - runtime configuration
   - build details
   - OpenAPI diagnostics
   - provider admin notes
   - missing environment variable names

7. Enforce this both in the frontend and backend.
   Do not rely only on CSS hiding.

Next product/user-flow direction:

1. Keep the current main navigation:
   - Today
   - Health
   - Add
   - Diary
   - Settings

2. Add a resumable first-run setup checklist:
   - profile metrics
   - BMR/BMI-based goals
   - pantry basics
   - health device connection
   - optional household/invitation setup

3. Improve Today as the fastest daily-use surface:
   - Log again
   - Usual meals
   - Scan barcode
   - Cook from pantry
   - Move checked shopping items to pantry
   - lightweight next-action prompts

4. Improve Diary as the history and trend surface:
   - meal history
   - workout history
   - health sample history
   - weight graph versus goal pace
   - weekly/monthly summaries
   - protein and calorie consistency

5. Improve Recipes, Pantry, and Shopping as the app's differentiator:
   - pantry-ready highlighting
   - per-serving calorie estimates
   - selected-serving shopping list actions
   - weekly meal planning
   - leftovers and batch cooking
   - low-stock and expiration workflows
   - checked shopping items to pantry

6. Improve Health without exposing diagnostics:
   - plain-language provider connection prompts
   - manual logging for users without sync
   - provider-specific onboarding
   - sync history with user-safe wording

7. Improve Data and Privacy:
   - import preview
   - deletion checklist
   - privacy dashboard
   - clear encrypted/shared/provider data explanations

Implementation guidance:

- Keep Health focused on user health data.
- Health may show simple connection prompts, but not provider diagnostics.
- Create a reusable ProviderStatusList component if useful.
- Reuse it under Admin only for technical status.
- Use admin-only endpoints for detailed provider diagnostics.
- Public health checks should return only coarse availability.
- Prefer progressive disclosure for dense forms and advanced fields.
- Every empty state should offer the next useful action.
- Keep existing food logging, pantry, shopping, recipe, health, household, data, admin, security, and deployment functionality intact.
- Do not add fasting, mood, water, reminders, or AI photo features in a way that slows down core food logging.
- Update documentation after changes.

Documentation updates required:

- README.md
- API.md
- ARCHITECTURE.md
- SECURITY.md
- PROGRESS.md
- CHANGELOG.md

Do not:
- remove the first-user-admin backend behavior
- expose roles to normal users
- expose detailed provider config to normal users
- remove Docker support
- remove Rust backend
- remove current health functionality
- remove current pantry, shopping, recipe, household, account data, import/export/delete, invitation, barcode, OCR, or admin functionality
- expose diagnostics or roles to normal users while improving UX

Priorities:
1. Privacy
2. Clean normal-user UI
3. Fast daily logging
4. Pantry-aware recipes and shopping flow
5. Clear health and goal progress
6. Admin observability
7. Maintainability
```

---

# Implemented Order

```text
1. Replace registration wording.
2. Remove role labels from normal UI.
3. Move provider diagnostics out of Health.
4. Move technical Status into Settings > Admin.
5. Remove Settings > Status from normal user navigation.
6. Add/secure admin-only provider status endpoint if needed.
7. Add tests proving normal users cannot see or fetch admin status details.
8. Update docs and progress notes.
```

---

# Final Desired Result

After this change:

- Normal users see a clean, non-technical app.
- Registration simply says `User registration`.
- Role labels are not visible to normal users.
- Health is focused on health data, not diagnostics.
- Status and diagnostics live under Admin.
- Admin holds detailed operational provider state.
