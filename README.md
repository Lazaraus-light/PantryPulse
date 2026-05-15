# PantryPulse

PantryPulse is a privacy-first, self-hostable food logging and health tracking web app. The current codebase starts Phase 1 of the blueprint with a React/Vite frontend, Rust/Axum backend, PostgreSQL storage, Docker Compose, OpenAPI JSON, first-user-admin registration, food logging, macro goals, and admin settings foundations. Phase 2 health integration foundations are also present: provider descriptors, encrypted health samples, daily health summaries, manual sample import, and mock sync. Phase 3 adds encrypted OCR/AI food-entry drafts, explicit review-before-save confirmation, household creation, and household food sharing. Phase 4 adds encrypted household shared meals, recipes, challenges, and analytics. The updated frontend now uses Today/Health/+/Diary/Settings navigation, calorie-percentage macro targets, a unified quick-add flow, persisted favorite foods, browser barcode scanning, local Tesseract OCR nutrition scanning, encrypted private/household shopping lists, pantry inventory, pantry-aware recipes, TheMealDB recipe import, a dedicated Status settings area, and persistent light/dark/OLED/system themes.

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

The first activated user becomes an admin. After that, registration follows `REGISTRATION_MODE` and `ALLOW_PUBLIC_REGISTRATION`.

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

## Repository Layout

- `backend/`: Rust Axum API and SQLx migrations
- `frontend/`: React/Vite PWA frontend with feature-oriented `components/`, `pages/`, `layouts/`, `contexts/`, `routes/`, `hooks/`, `themes/`, and `features/` folders
- `docker-compose.yml`: self-hostable app stack
- `.env.example`: runtime configuration template
- `PantryPulse_Project_Blueprint.md`: source blueprint
