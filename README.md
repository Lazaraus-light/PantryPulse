# PantryPulse

PantryPulse is a privacy-first, self-hostable food logging and health tracking app built with a React/Vite frontend, Rust/Axum backend, and PostgreSQL storage. The current app includes food logging, macro goals, pantry and shopping workflows, weekly meal planning, recipe leftovers, recipe suggestions, account portability, health sample tracking, Samsung Health and Apple Health bridge scaffolds, admin-only diagnostics, and application-level encryption at rest for user-owned payloads.

## Table Of Contents

- [Project Status](#project-status)
- [Documentation](#documentation)
- [Quick Start With Docker](#quick-start-with-docker)
- [Services](#services)
- [Local Development](#local-development)
- [Verification](#verification)
- [Repository Layout](#repository-layout)

## Project Status

The active build includes:

- Today/Health/+/Diary/Settings navigation with quick-add food logging and goal-aware Today guidance.
- ALTCHA-protected registration with first-account bootstrap and invite-only member signups.
- Meal copy/edit actions, barcode logging by portions or grams, local Tesseract OCR nutrition scanning, and per-user favorites.
- Diary meal history, workout history, health sample history, and weight-goal trend charts.
- Profile-managed weight, height, body fat, birth year, BMI/BMR estimates, and BMR-aware goal suggestions.
- Calorie-percentage macro targets that scale from the calorie goal.
- Private and household shopping lists, pantry inventory with readiness scoring and expiring-soon prompts, recipes, weekly meal planning with repeat/move/skip and batch-plan shortcuts, encrypted recipe leftovers with after-log prompts, use-by dates, and storage grouping, external TheMealDB import, recipe logging, and missing-ingredient shopping actions.
- Account export, import, and password-confirmed account deletion.
- User password changes, reset-token backed recovery endpoints, and admin-issued one-time temporary passwords for invite-only account recovery.
- Health bridge token management for native Samsung Health and Apple Health bridge apps.
- Admin-only provider status, runtime diagnostics, and technical status surfaces.
- Persistent light, dark, OLED dark, and system themes.

For implementation history and current verification notes, see [PROGRESS.md](PROGRESS.md) and [CHANGELOG.md](CHANGELOG.md).

## Documentation

Start here, then move into the document that matches the task:

| Document | Use For |
| --- | --- |
| [BETA_TESTING.md](BETA_TESTING.md) | Invite-only beta tester setup, MVP validation checklist, privacy expectations, backup reminders, and release gates. |
| [API.md](API.md) | REST endpoint inventory, request behavior, auth requirements, and provider notes. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Frontend/backend structure, data model, encryption boundaries, provider architecture, and privacy defaults. |
| [SECURITY.md](SECURITY.md) | Security model, encrypted-at-rest data classes, operator requirements, known gaps, and privacy guardrails. |
| [DOCKER.md](DOCKER.md) | Docker Compose services, environment variables, build/run commands, and container TLS behavior. |
| [DEPLOYMENT.md](DEPLOYMENT.md) | Automated Docker deployment scripts, production checklist, TLS/reverse proxy setup, Raspberry Pi notes, and database backup/restore. |
| [deploy/k3s/README.md](deploy/k3s/README.md) | k3s/Kubernetes manifest setup, image build/import flow, Traefik ingress, TLS, rollout checks, and backup commands. |
| [PROGRESS.md](PROGRESS.md) | Current implementation status, completed phases, API/database changes, verification history, and known issues. |
| [CHANGELOG.md](CHANGELOG.md) | User-facing and engineering change summary. |
| [PantryPulse_Admin_Status_Role_Cleanup_Plan.md](PantryPulse_Admin_Status_Role_Cleanup_Plan.md) | Admin/status/privacy cleanup plan and future iteration backlog. |
| [frontend/src/features/README.md](frontend/src/features/README.md) | Frontend feature ownership boundaries and module organization. |
| [mobile/android-samsung-health-bridge/README.md](mobile/android-samsung-health-bridge/README.md) | Android Samsung Health bridge requirements, build flow, pairing, sync behavior, and local testing notes. |
| [mobile/ios-apple-health-bridge/README.md](mobile/ios-apple-health-bridge/README.md) | iOS Apple HealthKit bridge requirements, build flow, pairing payload, upload mapping, and privacy notes. |

## Quick Start With Docker

For an automated host setup and Docker deployment, see [Automated Docker Deployment](DEPLOYMENT.md#automated-docker-deployment).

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

4. Open `https://localhost:3443`. If a Docker Desktop port link opens `http://localhost:3443`, change the scheme to `https://`.

The first active user becomes an admin. Later registrations are normal users and require an invitation code by default. Registration also requires a short-lived, single-use, self-hosted ALTCHA proof-of-work challenge, and signed-in users can create invitation codes from Settings > Profile.

Do not rotate or lose `DATA_ENCRYPTION_KEY` without a migration plan. User profiles, foods, meal logs, planned meals, recipe leftovers, goals, health samples, OCR/AI drafts, household shared content, shopping list payloads, pantry item payloads, and recipe payloads are encrypted with this key at rest.

The encryption migration intentionally refuses to run if plaintext rows already exist. For pre-release dev data, recreate the database volume; for real data, write a one-off re-encryption migration before upgrading.

## Services

- Frontend: `https://localhost:3443` (`http://localhost:3000` redirects to HTTPS)
- Backend API through frontend proxy: `https://localhost:3443/api`
- OpenAPI JSON through frontend proxy: `https://localhost:3443/api/docs/openapi.json`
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

See [DOCKER.md](DOCKER.md) for containerized development and [DEPLOYMENT.md](DEPLOYMENT.md) for production setup.

## Verification

Frontend verification commands:

```sh
cd frontend
npx playwright install chromium
npm run test
npm run test:e2e
npm run build
```

Backend tests can run with local Rust/Cargo and PostgreSQL, or through Docker when using the project Compose network. Current known verification status is tracked in [PROGRESS.md](PROGRESS.md).

## Repository Layout

- `backend/`: Rust Axum API, domain modules, and SQLx migrations.
- `frontend/`: React/Vite frontend with feature-oriented `components/`, `pages/`, `layouts/`, `contexts/`, `routes/`, `hooks`, `themes`, `utils`, and `features/` folders.
- `mobile/android-samsung-health-bridge/`: Android bridge app that reads Samsung Health SDK data and uploads selected samples through `/api/health/samples`.
- `mobile/ios-apple-health-bridge/`: SwiftUI iOS HealthKit bridge app for Apple Health sample upload through `/api/health/samples`.
- `docker-compose.yml`: self-hostable app stack.
- `.env.example`: runtime configuration template.
- Root Markdown files: documentation linked in [Documentation](#documentation).
