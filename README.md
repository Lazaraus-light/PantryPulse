# PantryPulse

[![CI](https://github.com/lazaraus-light/PantryPulse/actions/workflows/ci.yml/badge.svg)](https://github.com/lazaraus-light/PantryPulse/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/lazaraus-light/PantryPulse?include_prereleases&sort=semver)](https://github.com/lazaraus-light/PantryPulse/releases)
[![License](https://img.shields.io/github/license/lazaraus-light/PantryPulse)](LICENSE.MD)

[![Backend dependencies](https://deps.rs/repo/github/lazaraus-light/PantryPulse/status.svg?path=backend)](https://deps.rs/repo/github/lazaraus-light/PantryPulse?path=backend)
[![React](https://img.shields.io/github/package-json/dependency-version/lazaraus-light/PantryPulse/react?filename=frontend%2Fpackage.json&logo=react)](frontend/package.json)
[![Vite](https://img.shields.io/github/package-json/dependency-version/lazaraus-light/PantryPulse/dev/vite?filename=frontend%2Fpackage.json&logo=vite)](frontend/package.json)
[![TypeScript](https://img.shields.io/github/package-json/dependency-version/lazaraus-light/PantryPulse/dev/typescript?filename=frontend%2Fpackage.json&logo=typescript)](frontend/package.json)
[![Rust](https://img.shields.io/badge/Rust-axum%200.8%20%C2%B7%20sqlx%200.9-orange?logo=rust)](backend/Cargo.toml)
[![Android](https://img.shields.io/badge/Android-10%2B%20%C2%B7%20Health%20Connect-3DDC84?logo=android)](mobile/android/README.md)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-16-4169E1?logo=postgresql)](docker-compose.yml)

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
- An Android app (APK on GitHub Releases) that works with the public instance or a home server and syncs Health Connect data, plus an Apple Health bridge scaffold.
- Admin-only provider status, runtime diagnostics, and technical status surfaces.
- Persistent light, dark, OLED dark, and system themes.

For implementation history and current verification notes, see [PROGRESS.md](PROGRESS.md) and [CHANGELOG.md](CHANGELOG.md).

## Documentation

Start here, then move into the document that matches the task:

| Document | Use For |
| --- | --- |
| [PRIVACY_TERMS_PLAN.md](PRIVACY_TERMS_PLAN.md) | Plan for the privacy policy and terms of use on the public instance, including GDPR health-data requirements and gaps to close. |
| [BETA_TESTING.md](BETA_TESTING.md) | Invite-only beta tester setup, MVP validation checklist, privacy expectations, backup reminders, and release gates. |
| [API.md](API.md) | REST endpoint inventory, request behavior, auth requirements, and provider notes. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Frontend/backend structure, data model, encryption boundaries, provider architecture, and privacy defaults. |
| [SECURITY.md](SECURITY.md) | Security model, encrypted-at-rest data classes, operator requirements, known gaps, and privacy guardrails. |
| [DOCKER.md](DOCKER.md) | Docker Compose services, environment variables, build/run commands, and Traefik routing behavior. |
| [DEPLOYMENT.md](DEPLOYMENT.md) | Automated Docker deployment scripts, production checklist, TLS/reverse proxy setup, Raspberry Pi notes, and database backup/restore. |
| [deploy/k3s/README.md](deploy/k3s/README.md) | k3s/Kubernetes manifest setup, image build/import flow, Traefik ingress, TLS, rollout checks, and backup commands. |
| [PROGRESS.md](PROGRESS.md) | Current implementation status, completed phases, API/database changes, verification history, and known issues. |
| [CHANGELOG.md](CHANGELOG.md) | User-facing and engineering change summary. |
| [frontend/src/features/README.md](frontend/src/features/README.md) | Frontend feature ownership boundaries and module organization. |
| [mobile/android/README.md](mobile/android/README.md) | Android app: install, server choice and home-server trust, Health Connect sync, build, and release signing. |
| [mobile/ios-apple-health-bridge/README.md](mobile/ios-apple-health-bridge/README.md) | iOS Apple HealthKit bridge requirements, build flow, pairing payload, upload mapping, and privacy notes. |

## Quick Start With Docker

Self-hosting on your own computer or Raspberry Pi (amd64 or arm64) needs only Docker:

1. Download `docker-compose.yml` from the [latest release](https://github.com/lazaraus-light/PantryPulse/releases/latest) into an empty folder.
2. In that folder, run:

   ```sh
   docker compose up -d
   ```

3. Open `https://<this-computer's-ip>` from any device on your network and accept the certificate warning once. The certificate is self-signed because the server is local-only.

No configuration is needed. On first start, an `init` container generates the database password, encryption key, and other secrets into the `pantrypulse_secrets` Docker volume, and creates a self-signed HTTPS certificate. Optional overrides (ports, pinned version, extra certificate hostnames, or your own secrets) go in a `.env` file next to `docker-compose.yml`; see the comments at the top of that file.

To build from this checkout instead of pulling release images, run `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`. The public instance uses `docker-compose.traefik.yml`; see [DOCKER.md](DOCKER.md).

The first active user becomes an admin. Later registrations are normal users and require an invitation code by default. Registration also requires a short-lived, single-use, self-hosted ALTCHA proof-of-work challenge, and signed-in users can create invitation codes from Settings > Profile.

**Back up both the database and the `pantrypulse_secrets` volume, in different places.** See [Backups](DEPLOYMENT.md#backups). Losing `DATA_ENCRYPTION_KEY` makes the data unreadable; to replace it, see [DOCKER.md](DOCKER.md#replacing-the-encryption-key). User profiles, foods, meal logs, planned meals, recipe leftovers, goals, health samples, OCR/AI drafts, household shared content, shopping list payloads, pantry item payloads, and recipe payloads are encrypted at rest with a separate key per user and household, and `DATA_ENCRYPTION_KEY` protects those keys. If the database exists but the key is missing, `init` refuses to start rather than generating a new key.

The encryption migration intentionally refuses to run if plaintext rows already exist. For pre-release dev data, recreate the database volume; for real data, write a one-off re-encryption migration before upgrading.

## Services

- Frontend: `https://<this-computer's-ip>`, reachable from your local network
- Backend API: the same address followed by `/api`
- OpenAPI JSON: the same address followed by `/api/docs/openapi.json`
- PostgreSQL: internal Docker service `postgres`

The setup scripts in `scripts/` publish the app on this computer only, at `http://localhost:3000` and `https://localhost:3443`. To upgrade an existing server, see [Upgrading](DOCKER.md#upgrading).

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
- `mobile/android/`: Android app (web app plus Health Connect sync) that uploads samples through `/api/health/samples`.
- `mobile/ios-apple-health-bridge/`: SwiftUI iOS HealthKit bridge app for Apple Health sample upload through `/api/health/samples`.
- `docker-compose.yml`: zero-config self-hosted stack using release images; `docker-compose.build.yml` builds from source; `docker-compose.traefik.yml` is the public Traefik deployment.
- `.env.example`: runtime configuration template.
- Root Markdown files: documentation linked in [Documentation](#documentation).
