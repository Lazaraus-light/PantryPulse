# Security And Privacy

## Current Security Model

- User-owned records are encrypted in application code before being written to PostgreSQL.
- Encryption uses XChaCha20-Poly1305 authenticated encryption with a base64-encoded 32-byte `DATA_ENCRYPTION_KEY`.
- Email and barcode lookups use HMAC blind indexes, so plaintext values are not stored for lookup.
- Passwords are hashed with Argon2.
- JWTs are signed with `JWT_SECRET`.
- The first active user becomes admin.
- Admin endpoints require backend-enforced admin permissions.
- Runtime setting changes are recorded in `audit_logs`.
- Food records default to local visibility.

## Required Operator Actions

- Replace the default `JWT_SECRET`.
- Replace and securely back up `DATA_ENCRYPTION_KEY`.
- Replace default database credentials.
- Use TLS in production.
- Replace the frontend container's local self-signed fallback certificate with a real certificate before exposing it publicly.
- Restrict database access to trusted services.
- Keep `.env` private.

## Encrypted At Rest

The backend encrypts these payloads before storage:

- User email and display name
- Food names, barcodes, serving data, and nutrition values
- Meal log names, macro snapshots, serving multipliers, meal type, and exact logged timestamps
- Goal targets and goal type
- Health sample values, exact sample timestamps, sample kind, and connection metadata
- Household names
- OCR and AI food-entry drafts, including raw OCR text and parsed nutrition fields
- Household shared meals, recipes, challenge descriptions, and challenge check-in values
- Shopping list names and item details, including item names, quantities, and units
- Pantry item details, including item names, quantities, units, storage locations, low-stock thresholds, and notes
- Recipe details, including names, descriptions, nutrition snapshots, ingredients, ingredient quantities, and instructions

Some operational metadata remains queryable in plaintext, including user IDs, roles, active status, visibility flags, provider IDs, created timestamps, draft status/source, household IDs, challenge metrics, shopping list status, item checked state, pantry item status, pantry expiration date buckets, recipe status, meal date buckets, health sample date buckets, and household shared date buckets. PostgreSQL volume or disk encryption is still recommended for defense in depth.

## Privacy Guardrails

Federation is disabled by default. The system must not automatically share:

- Raw food logs
- Exact body weight
- Private notes
- API tokens

AI and OCR outputs must remain review-before-save. The system does not auto-save OCR or AI-derived entries.
The Phase 3 draft confirmation flow enforces this by storing OCR/AI results as pending encrypted drafts and creating foods only through explicit confirmation.
External recipe provider results follow the same review-before-save rule. The backend returns TheMealDB search/detail data transiently and stores it only when the user imports it as an encrypted local recipe.
Recipe suggestions are computed server-side from decrypted accessible recipes, pantry items, and the user's encrypted goal payload, then returned as scores, suggested servings, and missing-ingredient summaries.
Instance-wide food sharing is admin-only; regular users can keep foods local or share them with households where they are members.
Household analytics are based on explicitly shared household meals, recipes, challenges, and check-ins. Personal meal logs and raw health samples are not automatically included in household analytics.

Normal user UI does not render role labels or admin diagnostics. The user profile API exposes `is_admin` for gating and omits the raw role string for non-admin users. Detailed provider configuration and admin notes are returned only from `/api/admin/provider-status`, which requires admin permissions.

The Samsung Health Android bridge keeps Samsung Health reads on the user's device. It uploads only selected sample kinds to the authenticated user's `/api/health/samples` endpoint, where sample payloads are encrypted at rest. The bridge stores its bearer token with an Android Keystore-backed AES-GCM key; production use should point it at an HTTPS backend with a device-trusted certificate.

## Known Gaps

- Passkeys/WebAuthn are not implemented yet.
- Persistent session/device management is not implemented yet.
- Invitation flow is not implemented yet, so post-first-user registration is blocked unless public registration is enabled.
- Account export/delete flows are not implemented yet.
