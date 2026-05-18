# PantryPulse — Admin, Status, Registration Wording, and Role Visibility Cleanup Plan

## Implementation Status

Core cleanup is implemented:

- Registration UI now uses `User registration` and `Create account`.
- Normal user profile/status UI no longer renders account role labels.
- The authenticated user response exposes `is_admin`; raw role serialization is omitted for non-admin users.
- `Settings > Admin` is hidden from non-admin users.
- Health provider diagnostics were replaced with simple connection prompts.
- `Settings > Status` and `Settings > Admin` currently reuse provider status UI; future work should consolidate technical status under `Settings > Admin`.
- `GET /api/admin/provider-status` returns detailed provider diagnostics and requires admin permissions.
- Frontend tests cover non-admin role hiding and admin provider notes.
- Backend tests cover user role serialization, admin permission checks, and provider-status access.
- Playwright E2E tests cover non-admin Settings privacy, admin provider details, normal Status summaries, and Health connection copy. This coverage must be revised when Status becomes admin-only.

Remaining follow-up:

- Move all technical status and diagnostics into `Settings > Admin > Status`; remove `Settings > Status` from normal user settings navigation.
- Keep normal-user provider messages short and non-technical in Health or Devices only.
- Continue broader meal planning, authorization coverage, and suggestion interaction tests.
- Add the end-user, security, and privacy improvements listed in the future iteration backlog below.

## Future Iteration Backlog

These items are planning notes only. No app code should be changed from this section until a future implementation pass.

### Status Consolidation Under Admin

`Settings > Status` should not remain a normal user-facing tab. Technical status, diagnostics, runtime configuration, provider details, OpenAPI links, build information, and privacy guardrail counts should live under:

```text
Settings > Admin > Status
```

Planned changes:

- Remove the `Status` settings tab for normal users.
- Move the existing `StatusView` content into an admin-owned status/diagnostics view.
- Keep `ProviderStatusList` reusable, but render technical details only from Admin.
- Keep a simple backend reachability indicator in the app shell if needed, without exposing runtime or provider diagnostics.
- Keep Health and Devices focused on user actions such as connecting Samsung Health, Garmin, Health Connect, and bridge tokens.
- Add E2E coverage proving normal users cannot see a Status tab, provider diagnostics, build details, OpenAPI links, admin notes, or runtime configuration.
- Add backend tests proving direct requests for detailed status data require admin permissions.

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
- Add rate limiting and throttling for registration, login, CAPTCHA verification, invitation validation, barcode lookup, OCR parsing, AI draft generation, and import endpoints.
- Harden CAPTCHA with replay protection backed by server-side challenge storage or signed single-use challenge tracking.
- Add a CSRF strategy before using cookie-based auth, or document why bearer-token storage remains the chosen model.
- Expand audit logs for admin status access, settings changes, invitation creation/revocation, account import/export, account deletion, bridge-token creation/revocation, and failed authorization checks.
- Add encryption key rotation and re-encryption tooling for `DATA_ENCRYPTION_KEY`.
- Add backup and restore guidance that covers encrypted PostgreSQL data, environment keys, and user export/import boundaries.
- Add a privacy dashboard showing what data classes are stored, what is encrypted, what is shared with households, and what may be sent to third-party providers.
- Review third-party provider minimization for Open Food Facts, TheMealDB, OCR, AI providers, Garmin, Samsung Health, and Health Connect.
- Ensure provider tokens, bridge tokens, invitation tokens, CAPTCHA tokens, and exported account data are never logged.
- Add dependency scanning, container scanning, and secret scanning to CI.
- Add security-header checks for CSP, HSTS, frame restrictions, referrer policy, and permissions policy.
- Add tests proving account deletion only targets the authenticated user and does not accept user-supplied target IDs.
- Add import safety tests that prove restored data is re-owned by the authenticated account and cannot overwrite another user's data.

### Future Implementation Order

1. Consolidate Status under `Settings > Admin`.
2. Remove the normal-user `Settings > Status` tab and update tests.
3. Split Admin into clear panels: Overview, Status, Integrations, Security, Users/Invitations, and Diagnostics.
4. Add user-safe connection summaries to Health and Devices where needed.
5. Add session/device management and admin MFA/passkey support.
6. Add privacy dashboard, data retention controls, and import preview.
7. Add CI security scanning and expand authorization/privacy regression tests.

## Purpose

This plan updates the latest PantryPulse direction with five specific changes:

1. Provider status should not live under `Health`.
2. Technical status should move out of normal settings and into the admin panel.
3. Provider statuses should be visible in the admin panel.
4. First-user-admin registration wording should be simplified to `User registration`.
5. Normal users should not see role information or any role/admin visibility.

The goal is to keep the regular user experience clean while giving admins a proper operational view.

---

# Current Issue Summary

## Provider Status

Current behavior:

```text
Technical status is still available as Settings > Status for normal users.
```

Health has been simplified, but normal Settings still exposes operational concepts that should be admin-only.

## Status Placement

Current behavior:

```text
Settings > Status is a regular settings tab.
```

Future behavior:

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
frontend/src/features/status/ProviderStatusList.tsx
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
<ProviderStatusList mode="admin" />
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

1. Technical status is currently still available as a normal Settings tab.
   Move technical status/diagnostics into:
   - Settings > Admin > Status
   - Settings > Admin > Integrations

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

Implementation guidance:

- Keep Health focused on user health data.
- Health may show simple connection prompts, but not provider diagnostics.
- Create a reusable ProviderStatusList component if useful.
- Reuse it under Admin only for technical status.
- Use admin-only endpoints for detailed provider diagnostics.
- Public health checks should return only coarse availability.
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

Priorities:
1. Privacy
2. Clean normal-user UI
3. Admin observability
4. Clear wording
5. Maintainability
```

---

# Recommended Implementation Order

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
