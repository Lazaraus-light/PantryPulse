# PantryPulse

PantryPulse is a privacy-first, self-hostable food logging and health tracking web app. The current codebase starts Phase 1 of the blueprint with a React/Vite frontend, Rust/Axum backend, PostgreSQL storage, Docker Compose, OpenAPI JSON, first-account admin setup, food logging, macro goals, and admin settings foundations. Phase 2 health integration foundations are also present: provider descriptors, encrypted health samples, daily health summaries, manual sample import, mock sync, Android Samsung Health bridge scaffold, and scoped health bridge tokens with QR/payload pairing. Phase 3 adds encrypted OCR/AI food-entry drafts, explicit review-before-save confirmation, household creation, and household food sharing. Phase 4 adds encrypted household shared meals, recipes, challenges, and analytics. The updated frontend now uses Today/Health/+/Diary/Settings navigation, ALTCHA-protected registration, user invitation codes, calorie-percentage macro targets, a unified quick-add flow, persisted favorite foods, browser barcode scanning with direct today logging by portions or grams, pantry and shopping barcode scanning, local Tesseract OCR nutrition scanning, encrypted private/household shopping lists, pantry inventory, pantry-aware recipes, reviewed TheMealDB recipe import, pantry and goal-aware recipe suggestions, recipe nutrition editing, account data export/import/deletion, health device token management, admin-only status/diagnostics with provider details, and persistent light/dark/OLED/system themes.

## Quick Start With Docker

1. Copy the environment template:

   ```sh
   cp .env.example .env
   ```

2. Edit `.env` and replace `JWT_SECRET` with a long random value. Replace `DATA_ENCRYPTION_KEY` with a base64-encoded 32-byte key:

   ```sh
   openssl rand -base64 32
   ```

3. Start the stack:

   ```sh
   docker compose up --build
   ```

4. Open `https://localhost:3443`.

The first activated user becomes an admin. Later registrations are normal users. Registration requires a short-lived, single-use, self-hosted ALTCHA proof-of-work challenge, and signed-in users can create optional invitation codes from Settings > Profile. Registration, login, challenge issuance, invitation validation, barcode lookup, OCR/AI draft creation, and account import are throttled by hashed server-side rate-limit buckets.

Do not rotate or lose `DATA_ENCRYPTION_KEY` without a migration plan. User profiles, foods, meal logs, goals, health samples, OCR/AI drafts, household shared content, shopping list payloads, pantry item payloads, and recipe payloads are encrypted with this key at rest.

The encryption migration intentionally refuses to run if plaintext rows already exist. For pre-release dev data, recreate the database volume; for real data, write a one-off re-encryption migration before upgrading.

## Services

- Frontend: `https://localhost:3443` (`http://localhost:3000` redirects to HTTPS)
- Backend API: `http://localhost:8080/api`
- OpenAPI JSON: `http://localhost:8080/api/docs/openapi.json`
- PostgreSQL: internal Docker service `postgres`

## Local Development

The frontend can run locally with Node:

```sh
cd frontend
npm install
npm run dev
```

The backend requires Rust/Cargo and PostgreSQL:

```sh
cd backend
DATABASE_URL=postgres://pantrypulse:pantrypulse@localhost:5432/pantrypulse \
JWT_SECRET=dev-secret-change-me \
cargo run
```

Frontend verification commands:

```sh
cd frontend
npx playwright install chromium
npm run test
npm run test:e2e
npm run build
```

## Repository Layout

- `backend/`: Rust Axum API and SQLx migrations
- `frontend/`: React/Vite PWA frontend with feature-oriented `components/`, `pages/`, `layouts/`, `contexts/`, `routes/`, `hooks/`, `themes/`, and `features/` folders
- `mobile/android-samsung-health-bridge/`: Android bridge app that reads Samsung Health SDK data and uploads selected samples through `/api/health/samples`
- `docker-compose.yml`: self-hostable app stack
- `.env.example`: runtime configuration template
- `PantryPulse_Project_Blueprint.md`: source blueprint
