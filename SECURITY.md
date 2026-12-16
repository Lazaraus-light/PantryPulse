# Security And Privacy

Related documentation: [README](README.md), [Beta testing](BETA_TESTING.md), [Architecture](ARCHITECTURE.md), [API](API.md), [Docker](DOCKER.md), [Deployment](DEPLOYMENT.md), [Progress](PROGRESS.md).

## Reporting A Vulnerability

Report security problems privately through [GitHub's private vulnerability reporting](https://github.com/lazaraus-light/PantryPulse/security/advisories/new), not as a public issue. Include the affected version or commit, whether it concerns `pantrypulse.gramzon.no` or a self-hosted server, and steps to reproduce. Don't include real user or health data.

## Current Security Model

- User-owned records are encrypted in application code before being written to PostgreSQL.
- Every user and every household has its own random 256-bit key. Payloads are encrypted with XChaCha20-Poly1305. See [Keys](#keys).
- Email and barcode lookups use HMAC blind indexes with a separate key, so plaintext values are not stored for lookup.
- Passwords are hashed with Argon2.
- JWTs are signed with `JWT_SECRET`, include a per-token `jti`, default to a 24-hour lifetime, and can be revoked through `POST /api/auth/logout`.
- Registration requires a short-lived, single-use, self-hosted ALTCHA proof-of-work challenge.
- Registration, login, ALTCHA challenge issuance, invitation-code validation, barcode lookup, OCR draft creation, AI draft creation, external recipe calls, health sample uploads, health provider sync, and account export/import are throttled with server-side rate-limit buckets stored as HMAC blind indexes rather than raw emails, IP addresses, tokens, barcode values, or provider request values.
- CORS uses an explicit `CORS_ALLOWED_ORIGINS` allow-list; production deployments can leave it empty when browsers use same-origin Traefik routing.
- The backend applies a global request body limit with `MAX_REQUEST_BODY_BYTES`, defaulting to 5 MiB.
- Data is sent over TLS 1.3 with post-quantum key exchange, and health uploads are checked against a SHA-256 hash. See [Data In Motion](#data-in-motion).
- Public TLS is expected to terminate at Traefik. The Docker Compose labels route `https://$TRAEFIK_HOST/api` directly to the backend service and all other host traffic to the frontend service. The k3s ingress follows the same path split.
- The frontend nginx container serves HTTP behind Traefik, sends a Content Security Policy, serves `/.well-known/security.txt`, and keeps a local `/api` fallback proxy for `http://localhost:3000` testing.
- GitHub Actions deployments read runtime secrets from GitHub repository secrets, write generated env files outside the checked-out repository on the target host, and run deployment from the public GitHub mirror checkout.
- The first active user becomes admin.
- Later registrations are member accounts and require an invitation code by default.
- Invitation codes are stored as HMAC blind indexes; invitation email/note metadata is encrypted.
- Password reset tokens and invitation tokens are stored as HMAC blind indexes. Admin-issued temporary passwords are returned only once, force a password change, and are rejected after their first successful login.
- Admin endpoints require backend-enforced admin permissions.
- Runtime setting changes, auth login success/failure, registration, invitation creation/revocation, password changes, account deletion, health sync, and bridge token creation/revocation are recorded in `audit_logs`.
- Food records default to local visibility.

## Required Operator Actions

- Replace the default `JWT_SECRET`.
- Replace and securely back up `DATA_ENCRYPTION_KEY`.
- Replace default database credentials.
- Use TLS in production through Traefik, with a trusted certificate resolver or certificate source.
- Keep Traefik as the only public HTTP(S) entrypoint. Do not publish backend port `8080` or PostgreSQL port `5432` on the public host.
- Rate limits identify clients by the `X-Real-IP` header, or the last `X-Forwarded-For` entry, set by the reverse proxy in front of the backend (the bundled nginx or Traefik). The backend must only be reachable through such a proxy, or clients could pick their own rate-limit identity.
- Restrict database access to trusted services.
- Keep `.env`, `.env.production`, generated k3s env files, SSH keys, kubeconfigs, and database backups out of Git.
- For GitHub Actions deployment, store production runtime values only in GitHub repository secrets and let the workflow write `/opt/pantrypulse/runtime/*` on the target host. Do not commit generated runtime env files to either the private Gitea repo or the public GitHub mirror.
- Use a least-privilege SSH deploy key for GitHub Actions. Pin the production SSH host key with `DEPLOY_KNOWN_HOSTS` when possible, and rotate the key if a runner, repository secret, or deploy account is suspected to be compromised.
- Before mirroring to a public repository, remove proprietary SDKs, local binaries, generated archives, and any accidentally tracked secrets from the Git index. The Samsung Health Data SDK in `mobile/android/libs/` is gitignored and should not be public unless its license allows redistribution.
- Set `ALTCHA_HMAC_SECRET` and `ALTCHA_HMAC_KEY_SECRET` to long random values if you want ALTCHA secret rotation independent of `JWT_SECRET`.
- Set `CORS_ALLOWED_ORIGINS` only for trusted browser origins that need direct cross-origin API access.
- Tune `AUTH_RATE_LIMIT_WINDOW_SECONDS`, `AUTH_REGISTER_RATE_LIMIT_ATTEMPTS`, `AUTH_LOGIN_RATE_LIMIT_ATTEMPTS`, `AUTH_ALTCHA_RATE_LIMIT_ATTEMPTS`, `AUTH_INVITATION_RATE_LIMIT_ATTEMPTS`, `BARCODE_LOOKUP_RATE_LIMIT_ATTEMPTS`, `OCR_DRAFT_RATE_LIMIT_ATTEMPTS`, `AI_DRAFT_RATE_LIMIT_ATTEMPTS`, `EXTERNAL_RECIPE_RATE_LIMIT_ATTEMPTS`, `HEALTH_SAMPLE_RATE_LIMIT_ATTEMPTS`, `HEALTH_SYNC_RATE_LIMIT_ATTEMPTS`, `ACCOUNT_EXPORT_RATE_LIMIT_ATTEMPTS`, and `ACCOUNT_IMPORT_RATE_LIMIT_ATTEMPTS` for the deployment's expected traffic.

## Keys

| Key | Protects | Stored |
| --- | --- | --- |
| `DATA_ENCRYPTION_KEY` (root key) | The keys below | Outside the database: the `pantrypulse_secrets` volume, `.env`, or a Kubernetes secret |
| User key | The user's own records | `data_keys`, wrapped |
| Household key | Records shared with that household | `data_keys`, wrapped |
| Instance key | Foods shared with everyone on the server, invitations | `data_keys`, wrapped |
| Index key | Blind indexes for emails, barcodes, tokens and rate-limit buckets | `data_keys`, wrapped |

**Wrapping.** A stored key is encrypted with XChaCha20-Poly1305 under a key derived (HKDF-SHA256) from an ML-KEM-1024 shared secret, an X25519 shared secret and a secret derived from the root key. The wrapped key is bound to its id and owner, so it can't be moved to another user. The private ML-KEM and X25519 keys are derived from the root key, so there is one secret to back up.

**Quantum computers.** Known quantum attacks don't break 256-bit symmetric encryption such as XChaCha20-Poly1305 with a random key, and that alone protects the data at rest. ML-KEM-1024 (FIPS 203) is an additional layer in the key wrapping, not what the protection depends on. It uses the RustCrypto `ml-kem` crate, which has not had an independent audit; a flaw in it would not weaken the other two inputs.

**Payloads.** A payload is stored as `PPENC2`, the key id, a 24-byte nonce and the ciphertext. The key id and the type of record are authenticated. Data from older versions (`PPENC1`, encrypted directly with the root key) is re-encrypted at the first start of the new version. A root key that encrypted such data is kept, wrapped, as a `legacy` key, so phone-sync tokens from before the upgrade keep working until they expire.

**Deletion.** See [Account Deletion](#account-deletion).

**Limits.** The server reads the data to do its work. Someone who has both the database and the root key, or who controls the running server, can read everything. Keep database backups and the root key in different places.

## Account Deletion

| When | What happens |
| --- | --- |
| At once | The user's key is deleted and the user is marked as erased, in one transaction. What is left in the database can't be decrypted. Sessions and phone-sync tokens stop working, and the password hash and email lookup value are cleared. Data that other keys protect is deleted: private foods, challenge check-ins, and the invitation the user accepted. |
| After 48 hours | The user's id and email lookup values are removed from `audit_logs`. Until then they are kept to investigate abuse. |
| Within 32 days | A job that runs every 30 days deletes the remaining rows, including plaintext dates and status fields. Accounts deleted less than 48 hours before a run wait for the next one. |
| After 30 days | Backups made with `scripts/backup.sh` no longer contain the key. See [Deleted accounts in backups](DEPLOYMENT.md#deleted-accounts-in-backups). |

**Households.** Pantry items, recipes and shopping lists shared with a household go to another member and stay readable through the household's key. A household without members is deleted with its key.

**Safeguard.** The job deletes a user only if the key is gone and the user is marked as erased. A user without a key or marker points to damage. It is reported in the backend log and nothing is deleted.

**Restored backups.** The backend keeps a record of erased users outside the database, in the `pantrypulse_erasures` volume. At startup, before it answers requests, it erases again every listed user that a backup brought back. The record holds one-way hashes of random user ids, so it doesn't show who the users were.

**Limits.** The key table is rewritten after each deletion, so PostgreSQL's table file no longer contains the key. Traces can remain for a while in the write-ahead log and in free space on the disk. They are still protected with `DATA_ENCRYPTION_KEY`.

## Data In Motion

**Encryption.** Self-hosted servers accept only TLS 1.3. The key exchange is X25519MLKEM768, a hybrid of X25519 and the post-quantum ML-KEM-768, so traffic recorded today can't be decrypted later with a quantum computer. Clients without ML-KEM fall back to X25519 or a NIST curve, which protects against today's attackers only. They aren't refused, because that would lock out older phones.

**No unencrypted uploads.** The web app refuses to send health samples, profile measurements and account imports over plain HTTP, except to a server on the same computer. The Android app and the iOS bridge accept only `https://` servers, and the iOS bridge doesn't follow redirects.

**Android app.** Android's built-in TLS doesn't offer post-quantum key exchange to apps (tested on Android 17), so the app brings [Conscrypt](https://github.com/google/conscrypt) for health sync. Android, or the security code the user accepted, still decides which certificates are trusted. TLS fixes for these connections come with app updates, so Conscrypt must be kept current. It doesn't contact any server of its own. On Android 11 and newer, it reports the result, TLS version, cipher and duration of each connection to Android's statistics service on the phone.

**Hash.** The apps send a SHA-256 hash of each health sample upload in a `Content-Digest` header (RFC 9530). The backend compares it before it stores anything and rejects a mismatch. Uploads without a hash, from apps older than this version, are still accepted. A later version will require it, and the changelog will announce that one release ahead.

**Tested key exchange** (2026-12-16, against the self-hosted frontend image):

| Client | Result |
| --- | --- |
| Chrome 157, Chromium 159 | TLS 1.3, X25519MLKEM768 |
| Firefox 159 | TLS 1.3, X25519MLKEM768 |
| WebKit 27.2 (Safari's engine) | TLS 1.3, X25519MLKEM768 |
| iOS bridge upload code, run on macOS 27.2 | TLS 1.3, X25519MLKEM768 |
| iOS bridge on an iPhone | Not tested |
| Android app, health sync and server check (Galaxy SM-S938B, Android 17) | TLS 1.3, X25519MLKEM768 |
| Android app, pages (same phone, WebView 159) | TLS 1.3, X25519MLKEM768 |
| Firefox 162 on Android (same phone) | TLS 1.3, X25519MLKEM768 |
| Android app on Android 10 to 16 | Not tested. The app brings its own TLS library for health sync, so the result shouldn't depend on the Android version. Pages depend on the installed WebView. |

| Server | Result |
| --- | --- |
| Self-hosted frontend image | Prefers X25519MLKEM768 and refuses TLS 1.2. CI checks this. |
| Traefik 3.7 and 2.11 (latest), and 3.5 in k3s, default settings | Prefer X25519MLKEM768 but still allow TLS 1.2. See [TLS And Reverse Proxy](DEPLOYMENT.md#tls-and-reverse-proxy) to refuse it. |
| Traefik 3.0 and 3.3 | No post-quantum key exchange. Update Traefik. |

**Limits.**

- The hash detects damage and accidental changes. It doesn't stop an attacker who controls the TLS endpoint, because they can calculate a new one.
- Certificates use classical signatures. A future quantum computer could forge one to impersonate a server, but not decrypt traffic recorded earlier.
- Behind Traefik, requests travel as plain HTTP from Traefik to the containers. On one host they stay in Docker's internal network. If Traefik runs on another host, or k3s has several nodes, encrypt the network between them, for example with k3s's `--flannel-backend=wireguard-native`.

## Encrypted At Rest

The backend encrypts these payloads before storage:

- User email, display name, weight, height, body fat percentage, birth year, and sex used for BMR
- Food names, barcodes, serving data, and nutrition values
- Meal log names, macro snapshots, serving multipliers, meal type, and exact logged timestamps
- Goal targets and goal type
- Goal activity level and weekly pace
- Health sample values, exact sample timestamps, sample kind, and connection metadata
- Household names
- OCR and AI food-entry drafts, including raw OCR text and parsed nutrition fields
- Household shared meals, recipes, challenge descriptions, and challenge check-in values
- Shopping list names and item details, including item names, quantities, and units
- Pantry item details, including item names, quantities, units, storage locations, low-stock thresholds, and notes
- Recipe details, including names, descriptions, nutrition snapshots, ingredients, ingredient quantities, and instructions
- Planned meal details, including meal type, title snapshots, serving amounts, notes, and macro snapshots
- Recipe leftover details, including leftover titles, remaining servings, notes, and macro snapshots

Some operational metadata remains queryable in plaintext, including user IDs, roles, active status, visibility flags, provider IDs, created timestamps, draft status/source, household IDs, challenge metrics, shopping list status, item checked state, pantry item status, pantry expiration date buckets, recipe status, meal date buckets, planned meal date/status and linked food/recipe IDs, recipe leftover storage/status/expiration buckets and linked recipe IDs, health sample date buckets, household shared date buckets, and which user, household and root-key fingerprint each wrapped key belongs to. PostgreSQL volume or disk encryption is still recommended for defense in depth.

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
Pantry readiness and expiring-soon responses are computed server-side from the authenticated user's accessible pantry items and return only application-level counts, reasons, next actions, and item summaries.
Daily guidance is computed server-side from the authenticated user's own meal totals, active goal, accessible pantry context, and recipe suggestions. It returns macro balances and application-level prompts; it does not expose raw diagnostics or other users' records.
Meal-plan shopping generation follows the same server-side privacy boundary: planned recipe records, recipes, and pantry items are decrypted only in the backend, and the resulting shopping list item payloads are encrypted before storage.
Leftover logging uses encrypted recipe leftover snapshots and updates the encrypted remaining serving count server-side. It does not pull pantry inventory a second time because the original recipe or planned-meal logging already consumed ingredients.
Instance-wide food sharing is admin-only; regular users can keep foods local or share them with households where they are members.
Household analytics are based on explicitly shared household meals, recipes, challenges, and check-ins. Personal meal logs and raw health samples are not automatically included in household analytics.

Normal user UI does not render role labels or admin diagnostics. The user profile API exposes `is_admin` for gating and omits the raw role string for non-admin users. User-managed profile metrics, including BMR/BMI inputs, are encrypted at rest and returned only to the authenticated user. Detailed provider configuration and admin notes are returned only from `/api/admin/provider-status`, which requires admin permissions.

Account export, import, and deletion are authenticated backend operations. Account exports decrypt only the requesting user's encrypted payloads into a downloadable JSON document and omit raw health bridge token secrets. Account import restores a prior export into the currently authenticated account with fresh record IDs, re-bound ownership, remapped relationships where possible, including planned meal food/recipe links and leftover recipe links, and freshly encrypted payloads. Imports are capped by global body size and per-section item limits to reduce large-payload abuse. Account deletion has no target-user parameter: it uses the bearer token's user id, requires the current password plus an explicit `DELETE` confirmation, cascades private user-owned records, deletes private local foods owned by the user, and relies on foreign-key `SET NULL` for shared records that should remain in households or instance-wide data.

User invitations are optional signup aids, not an authorization elevation path. The raw invitation token is visible only in the creation response, the backend stores only a blind index for lookup, and registration marks a valid token as accepted inside the same transaction that creates the user. Email-scoped invitations compare encrypted/blind indexed email values and reject registration for a different email address.

Password reset requests return a generic response so account existence is not disclosed. Reset tokens expire after 30 minutes, are stored by blind index, and are marked used after a successful reset. PantryPulse does not include outbound email delivery yet, so production deployments should use admin-assisted recovery from Settings > Admin > Users until a trusted mailer is configured. Admin-generated temporary passwords should be copied once, shared out of band, and treated like secrets.

ALTCHA challenges are stored by blind index after issuance and marked used after successful registration verification. Reusing the same solved payload is rejected even if the signed proof-of-work remains within its cryptographic expiry window.

Native health bridges keep Samsung Health or Apple Health reads on the user's device. They upload only selected sample kinds to the authenticated user's `/api/health/samples` endpoint, where sample payloads are encrypted at rest. Bridge tokens are random, stored server-side as blind indexes plus encrypted metadata, scoped to health sample writes for one provider, revocable from `Settings > Devices`, and not accepted by normal app endpoints. The pairing QR code and pairing payload contain the raw bridge token and should be treated as secrets. The Samsung bridge stores its token with an Android Keystore-backed AES-GCM key; the Apple Health bridge stores its token in Keychain. Bridge pairing now rejects non-HTTPS backend URLs, and production bridges should point at an HTTPS backend with a device-trusted certificate.

Health weight and body fat samples do not automatically overwrite profile metrics. Updating profile metrics from Health requires an explicit user action, and the profile update uses the authenticated profile endpoint for the current user only.

Health trend responses are scoped to the authenticated user. The backend uses plaintext health sample date buckets to find the requested range, then decrypts only matching samples before returning latest weight/body-fat values and period summaries.

## Known Gaps

- Passkeys/WebAuthn are not implemented yet.
- Persistent session/device management is not implemented yet. Changing or resetting a password ends all sessions, but there is no per-device sign-out list.
- The backend image is based on `debian:trixie-slim`. Base packages with unpatched upstream CVEs (util-linux, systemd libraries, sqlite, perl) are present but not used by the server, which runs without root, capabilities or a writable filesystem. A distroless runtime image would remove them.
- Audit log retention and erasure on account deletion are not implemented yet; see [PRIVACY_TERMS_PLAN.md](PRIVACY_TERMS_PLAN.md).

## Security Review 2026-11-27

Static review of the backend, frontend, Android app and deployment files, followed by live testing of a deployed self-hosted stack (scripted account, session, authorization and rate-limit tests, `testssl.sh`, Trivy image scans, container inspection).

| Severity | Finding | Fix |
| --- | --- | --- |
| High | Per-IP rate limits used the first `X-Forwarded-For` entry, which the client controls. Rotating it bypassed the login, registration and ALTCHA limits (confirmed live: 14 attempts, no limit). | Use the proxy-set `X-Real-IP`, else the last `X-Forwarded-For` entry. Live: limited from attempt 2 after earlier attempts. |
| Medium | Changing or resetting a password, or an admin temporary password, did not end existing sessions; a stolen token stayed valid for up to 24 hours. | New `users.sessions_valid_after`, set on every password change; tokens carry `iat_ms` and older ones are rejected. Password change returns a fresh token. |
| Medium | Registration revealed whether an email had an account ("email is already registered") before checking the invitation on invite-only instances. | Invitation checked first. |
| Medium | axum 0.8 upgrade: multi-line `/:param` routes would have panicked at startup. | Converted; a router-construction test now catches this. |
| Low | Login answered faster for unknown emails. | Dummy Argon2 verification for unknown or inactive accounts. |
| Low | Barcode lookup put unvalidated input into the Open Food Facts URL path; outbound HTTP had no timeouts. | Digits-only barcodes (6-20); shared HTTP client with 5 s connect and 15 s total timeouts. |
| Low | Containers ran as root with default capabilities and unbounded logs. | Backend runs as UID 10001 with no capabilities and a read-only filesystem; nginx keeps four capabilities; `no-new-privileges` everywhere; log rotation. |
| Low | nginx version banner, weak `Referrer-Policy`, no `Permissions-Policy`, TLS 1.2 CBC suites. | `server_tokens off`, `no-referrer`, camera-only `Permissions-Policy`, AEAD-only TLS 1.2 suites. |
| Info | Invitation, reset and temporary-password tokens were built from UUIDv4 bytes. | Generated directly from the OS RNG. |

Verified as sound: JWT validation (rejects `alg: none` and altered claims), per-user authorization on every ID-addressed endpoint (no cross-user access to meals, pantry or admin APIs), generic error responses, encrypted-at-rest formats (ciphertext, blind indexes and password hashes written before the dependency upgrade still decrypt and verify), no dynamic SQL (sqlx 0.9 now enforces this at compile time), TLS 1.2/1.3 only with forward secrecy, and no tracked secrets.
