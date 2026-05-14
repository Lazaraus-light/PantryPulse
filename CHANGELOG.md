# Changelog

## 0.1.0 - Phase 1 Foundation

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
