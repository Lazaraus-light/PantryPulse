# PantryPulse — Admin, Status, Registration Wording, and Role Visibility Cleanup Plan

## Implementation Status

Core cleanup is implemented:

- Registration UI now uses `User registration` and `Create account`.
- Normal user profile/status UI no longer renders account role labels.
- The authenticated user response exposes `is_admin`; raw role serialization is omitted for non-admin users.
- `Settings > Admin` is hidden from non-admin users.
- Health provider diagnostics were replaced with simple connection prompts.
- `Settings > Status` and `Settings > Admin` reuse provider status UI.
- `GET /api/admin/provider-status` returns detailed provider diagnostics and requires admin permissions.
- Frontend tests cover non-admin role hiding and admin provider notes.
- Backend tests cover user role serialization, admin permission checks, and provider-status access.
- Playwright E2E tests cover non-admin Settings privacy, admin provider details, normal Status summaries, and Health connection copy.

Remaining follow-up:

- Phase 8 saved-recipe suggestions and recipe nutrition editing are implemented; continue with broader meal planning, authorization coverage, and suggestion interaction tests.

## Purpose

This plan updates the latest PantryPulse direction with four specific changes:

1. Provider status should no longer live only under `Health`.
2. Provider statuses should also be visible in the admin panel.
3. First-user-admin registration wording should be simplified to `User registration`.
4. Normal users should not see role information or any role/admin visibility.

The goal is to keep the regular user experience clean while giving admins a proper operational view.

---

# Current Issue Summary

## Provider Status

Current behavior:

```text
Provider status is still visible under Health.
```

This makes the Health page feel partially technical/admin-oriented.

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
Provider diagnostic blocks
Developer status cards
```

## Admin Experience

Admins should see additional tools under:

```text
Settings > Admin
Settings > Status
```

Admins may see:

```text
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

# Settings > Status

`Settings > Status` remains the main place for technical status.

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

---

# Settings > Admin

## Add Provider Status To Admin Panel

Provider status should also be visible under:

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
Settings > Status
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

## Task 4 — Move Provider Status Out Of Health

Health should not be the primary place for provider diagnostics.

Move technical provider status to:

```text
Settings > Status
Settings > Admin
```

Health can retain only simplified connection prompts.

---

## Task 5 — Add Provider Status To Admin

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

Provider status can reuse status fetching logic from `Settings > Status`.

---

## Task 6 — Reuse Status Components

Avoid duplicating provider status logic.

Recommended shared component:

```text
frontend/src/features/status/ProviderStatusList.tsx
```

Use it in:

```text
Settings > Status
Settings > Admin
```

But render differently if needed:

```text
compact mode for Status
admin mode for Admin
```

Example props:

```ts
<ProviderStatusList mode="status" />
<ProviderStatusList mode="admin" />
```

---

# Backend/API Requirements

## Provider Status Endpoint

If not already available, add or extend an endpoint:

```text
GET /api/admin/provider-status
```

or reuse:

```text
GET /api/status/providers
```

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

## Public/Safe Status

```text
GET /api/status
```

Safe for normal users.

Returns:

```json
{
  "app_mode": "local",
  "federation_enabled": false,
  "providers": [
    {
      "name": "Open Food Facts",
      "enabled": true,
      "status": "available"
    }
  ]
}
```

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

1. Provider status is currently still shown under Health.
   Move technical provider status/diagnostics into:
   - Settings > Status
   - Settings > Admin

2. Add provider status visibility to the admin panel.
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
   - Settings > Status
   - future user-management screens

6. Enforce this both in the frontend and backend.
   Do not rely only on CSS hiding.

Implementation guidance:

- Keep Health focused on user health data.
- Health may show simple connection prompts, but not provider diagnostics.
- Create a reusable ProviderStatusList component if useful.
- Reuse it in Settings > Status and Settings > Admin.
- Use admin-only endpoints for detailed provider diagnostics.
- Public status endpoints should return safe summaries only.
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
4. Add provider status section to Settings > Status.
5. Add provider status section to Settings > Admin.
6. Add/secure admin-only provider status endpoint if needed.
7. Update docs and progress notes.
```

---

# Final Desired Result

After this change:

- Normal users see a clean, non-technical app.
- Registration simply says `User registration`.
- Role labels are not visible to normal users.
- Health is focused on health data, not diagnostics.
- Status holds general system state.
- Admin holds detailed operational provider state.
