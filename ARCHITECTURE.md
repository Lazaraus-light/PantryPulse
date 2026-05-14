# Architecture

PantryPulse is split into a React frontend, Rust/Axum backend, and PostgreSQL database.

## Frontend

The frontend is a mobile-first PWA shell built with React, TypeScript, and Vite. It currently implements:

- First-user setup and login
- Daily macro dashboard
- Fast food and meal logging
- Goal editing
- Health provider status, mock sync, and manual sample import
- OCR/AI food-entry draft review
- Household shared meals, recipes, challenges, and analytics
- Admin/privacy status views
- Persistent theme preferences for light, dark, OLED dark, and system modes

Frontend code is now organized by app layer:

- `layouts`: authenticated app shell and navigation
- `pages`: route-level view components
- `components`: reusable UI primitives
- `contexts`: cross-cutting React providers such as themes
- `routes`: route registry and hash-route helpers
- `features`: feature ownership folders for future extraction
- `hooks`, `themes`, and `utils`: shared behavior and formatting

## Backend

The backend is an Axum REST API with SQLx for PostgreSQL access. Modules are separated by product domain:

- `auth`: JWT, password hashing, authenticated extractor
- `api/auth`: registration and login
- `api/foods`: local food database
- `api/meals`: food logs and daily totals
- `api/goals`: nutrition targets
- `api/health`: encrypted health sample import, daily health summaries, provider registry, and mock sync
- `api/ocr`: encrypted OCR draft creation and explicit draft confirmation
- `api/ai`: optional AI food draft creation and AI configuration status
- `api/households`: encrypted household creation, membership listing, shared meals, recipes, challenges, and analytics
- `api/admin`: runtime settings and audit log
- `api/federation`: federation status guardrails
- `health/providers`: adapter interface for future wearable integrations

## Data Model

Core tables:

- `users`
- `foods`
- `meal_logs`
- `goals`
- `admin_settings`
- `audit_logs`
- `households`
- `health_connections`
- `health_samples`
- `household_members`
- `food_entry_drafts`
- `household_shared_meals`
- `household_recipes`
- `household_challenges`
- `household_challenge_checkins`

Private user payloads are stored as authenticated ciphertext (`BYTEA`) and decrypted only in the backend. Fields that need equality lookup, such as email and barcode, use HMAC blind indexes. Exact meal timestamps and macro values are encrypted; a date bucket remains plaintext so the daily dashboard can query efficiently.

Health samples follow the same pattern. Exact sample timestamps and values are encrypted; provider ID and recorded date remain plaintext for adapter bookkeeping and daily dashboard queries.

OCR and AI food-entry drafts are encrypted and stored as pending review records. They can create food records only through the confirmation endpoint, which accepts user-corrected nutrition values.

Household collaboration records are explicit shared artifacts. Shared meal payloads, recipes, challenge descriptions, and challenge check-in values are encrypted. Household IDs, membership rows, challenge metrics, and date buckets remain plaintext so authorization and household analytics can run without exposing personal logs.

## Health Providers

Health providers are exposed through adapter descriptors:

- `mock`: local sync provider for development and API validation
- `health_connect`: Android bridge/import provider
- `samsung_health`: export/import or local bridge provider
- `garmin`: future OAuth provider slot

Native mobile stores require a trusted bridge or export flow. The backend does not assume direct access to Health Connect or Samsung Health from the web app.

## OCR And AI

The Phase 3 implementation provides the review pipeline and draft storage. It includes a deterministic local parser for OCR/plain text and a gated AI draft endpoint. External OCR workers, cloud AI providers, and local model runners are adapter work that can feed the same encrypted draft table.

## Household Collaboration

The Phase 4 implementation keeps personal logs private and adds explicit household content streams. Shared meals and recipes are separate from personal meal logs. Challenges use encrypted check-ins so household members opt into the metric values they share.

## Privacy Defaults

Food entries are created with `visibility='local'`. Federation status is exposed as configuration metadata only; private logs, exact weight, notes, and tokens are never shared automatically.

## OpenAPI

The backend uses `utoipa` annotations and serves generated OpenAPI JSON at `/api/docs/openapi.json`.
