# Changelog

## 0.1.0 - Phase 1 Foundation

- Added simplified Today/Health/+/Diary/Settings navigation with a unified quick-add flow.
- Added a Diary screen for date navigation, daily macro totals, grouped meal history, and meal deletion.
- Moved technical status indicators from the authenticated topbar into Settings > Status.
- Added encrypted private and household shopping lists with backend APIs and Settings UI for list/item management.
- Added encrypted private and household pantry inventory with Settings UI and shopping item move-to-pantry support.
- Added encrypted private and household recipes with pantry-ready highlighting, recipe meal logging, pantry consumption, and missing-ingredient shopping list actions.
- Added TheMealDB external recipe search, review, and import flow.
- Added pantry and goal-aware recipe suggestions with suggested serving sizes, pantry/goal scoring, logging, and missing-ingredient shopping actions.
- Added saved recipe editing and reviewed nutrition/ingredient fields during external recipe import.
- Added an Android Samsung Health bridge scaffold that reads selected Samsung Health samples and uploads them through the encrypted health sample API.
- Cleaned up registration wording, hid role labels from normal users, moved Health provider diagnostics into Settings, and added admin-only provider status.
- Added Playwright E2E coverage for admin/non-admin Settings visibility and Health/Status provider copy.
- Changed macro target editing to protein/carbs/fat calorie percentages that scale from target calories.
- Added per-user favorite foods with backend persistence and quick-add UI toggles.
- Added backend unit tests for Open Food Facts barcode import mapping.
- Added frontend macro conversion tests and GoalsView coverage for percentage-based macro targets.
- Updated the frontend nginx container to serve HTTPS with HTTP redirect and a development self-signed fallback certificate.
- Added browser barcode scanning, local-first barcode lookup, and Open Food Facts import drafts.
- Added browser Tesseract OCR nutrition-label scanning that creates review drafts without AI.
- Refactored the frontend into layout, page, route, context, component, feature, hook, theme, and utility layers with persistent light/dark/OLED/system themes.
- Updated the backend Docker builder image to `rust:1.88-bookworm`.
- Added Phase 4 household collaboration with encrypted shared meals, recipes, challenges, check-ins, analytics, and frontend Household workspace.
- Added Phase 3 OCR/AI review foundation with encrypted food-entry drafts, AI status, draft confirmation, household creation, and household food sharing.
- Added Phase 2 health provider foundation with encrypted health samples, provider registry, mock sync, and frontend Health tab.
- Added application-level encryption at rest for user profile, food, meal log, and goal payloads.
- Added HMAC blind indexes for email and barcode lookups.
- Added React/Vite mobile-first frontend scaffold.
- Added Rust/Axum backend scaffold.
- Added PostgreSQL SQLx migration.
- Added first-user-admin email/password authentication.
- Added local food creation, food search, meal logging, daily macro totals, and goals APIs.
- Added admin runtime settings foundation and audit log table.
- Added federation status endpoint with privacy guardrails.
- Added Dockerfiles, Docker Compose, environment template, and project documentation.
