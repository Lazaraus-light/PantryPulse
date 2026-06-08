# PantryPulse — Security Audit Report

**Date:** 2026-06-05
**Scope:** Full static review of `PantryPulse-main` — Rust/Axum backend, React frontend, Docker/k3s deployment, Android Samsung Health bridge, iOS Apple Health bridge
**Method:** Manual source review (no dynamic testing performed)

---

## Summary

| Severity | Count |
|---|---|
| High | 2 |
| Medium | 4 |
| Low | 3 |
| Positive findings | 5 |

The crypto architecture is genuinely strong. XChaCha20-Poly1305 with authenticated context binding, Argon2 password hashing, HMAC-SHA256 blind indexes, and correct use of platform keystores in both mobile bridges all demonstrate deliberate, well-implemented design. The issues found are primarily configuration and operational gaps rather than fundamental design flaws.

## Remediation Status

Patched on 2026-06-08:

- H1, H2, M1, M2, M3, M4, L1, L2, L3, SR1, SR2, SR4, and SR5.
- SR3 was already implemented before this remediation pass; this pass added audit logging around password changes.
- SR6 remains future scope as recommended by the audit.

---

## High Severity

### H1 — CORS: `CorsLayer::permissive()` in production

**File:** `backend/src/main.rs`

```rust
// current
.layer(CorsLayer::permissive())
```

`CorsLayer::permissive()` allows any origin, any method, any header, and credentials. In production this means any attacker-controlled site can make credentialed cross-origin API requests on behalf of a logged-in user — a complete CORS bypass.

**Fix:**

```rust
use tower_http::cors::CorsLayer;
use axum::http::{HeaderValue, Method, header::{AUTHORIZATION, CONTENT_TYPE}};

let cors = CorsLayer::new()
    .allow_origin("https://pantrypulse.gramzon.no".parse::<HeaderValue>().unwrap())
    .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::DELETE])
    .allow_headers([AUTHORIZATION, CONTENT_TYPE]);

// if you need multiple origins (e.g. local dev + prod):
let cors = CorsLayer::new()
    .allow_origin([
        "https://pantrypulse.no".parse::<HeaderValue>().unwrap(),
        "http://localhost:3000".parse::<HeaderValue>().unwrap(),
    ])
    ...
```

Consider driving the allowed origin from `config.app_mode` so dev permissiveness doesn't require a code change.

---

### H2 — Login rate limit keys raw email into the database

**File:** `backend/src/api/auth.rs`, `login()` function

```rust
let email = payload.email.trim().to_lowercase();
enforce_rate_limit(
    &state,
    "auth.login.email",
    &email,   // ← raw plaintext email stored in auth_rate_limits
    ...
)
```

The per-email rate limit bucket uses the raw lowercased email string as the key. The `enforce_rate_limit` function hashes this with `blind_index("auth.rate_limit.v1", ...)` before writing — but the *input* to that hash is a plaintext scope+email concatenation that ends up derivable from the stored key. More critically, the raw email flows through identically to how other scopes use their identifiers, and in the `auth.login.email` case the identifier itself is PII.

Compare with registration, which correctly computes the blind index first and rate-limits on that:

```rust
// registration (correct)
let email_blind_index = state.crypto.blind_index("users.email.v1", &email)?;
enforce_rate_limit(&state, "auth.register.email", &email_blind_index, ...)
```

**Fix:** Mirror the registration pattern in `login()`:

```rust
let email = payload.email.trim().to_lowercase();
let email_blind_index = state.crypto.blind_index("users.email.v1", &email)?;
enforce_rate_limit(
    &state,
    "auth.login.email",
    &email_blind_index,  // ← use blind index, not raw email
    state.config.auth_login_rate_limit_attempts,
)
.await?;
```

---

## Medium Severity

### M1 — JWT expiry is 7 days with no revocation mechanism

**File:** `backend/src/auth.rs`, `backend/src/config.rs`

Default `JWT_EXPIRATION_SECONDS` is 604,800 (7 days). There is no logout endpoint, no token blocklist, and no refresh token flow. A stolen token remains valid for up to 7 days with no way for a user or admin to invalidate it.

**Recommendations:**

1. **Add a `/api/auth/logout` endpoint** that records the token's `jti` (JWT ID) in a short-lived blocklist table and checks it in `decode_token`. The blocklist only needs entries until the token's `exp`, so it stays small.
2. **Add `jti` to `Claims`** — generate a `Uuid::new_v4()` per token issue and store it in the JWT.
3. **Reduce default expiry** to something like 24h for standard sessions, with opt-in "remember me" at 7 days.
4. **Consider a refresh token pattern** — short-lived access tokens (15–60 min) + long-lived refresh tokens stored server-side, enabling true revocation.

```rust
// Claims with jti
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: String,
    pub exp: usize,
    pub jti: String,  // add this
}
```

---

### M2 — No Content-Security-Policy header

**File:** `frontend/nginx.conf`

The nginx config sets HSTS, `X-Content-Type-Options`, `X-Frame-Options`, and `Referrer-Policy` — but no `Content-Security-Policy`. Without CSP, any XSS vulnerability can exfiltrate tokens, make API calls, or inject content. Given that PantryPulse handles health data, a strict CSP should be considered mandatory.

**Recommended starting point:**

```nginx
add_header Content-Security-Policy "
  default-src 'self';
  script-src 'self';
  style-src 'self' 'unsafe-inline';
  img-src 'self' data: blob:;
  connect-src 'self';
  font-src 'self';
  object-src 'none';
  base-uri 'self';
  form-action 'self';
  frame-ancestors 'none';
" always;
```

Start permissive and tighten after testing. The `frame-ancestors 'none'` also makes the existing `X-Frame-Options: DENY` redundant (but keep it for older browser fallback).

---

### M3 — Backend port 8080 exposed on host in Docker Compose

**File:** `docker-compose.yml`

```yaml
backend:
  ports:
    - "8080:8080"  # ← binds to 0.0.0.0 on the host
```

This exposes the API directly on the host without TLS, without the nginx security headers, and without the HSTS redirect. Anyone who can reach the host on port 8080 bypasses nginx entirely. The backend only needs to be reachable by the frontend container via the internal Docker network.

**Fix:** Remove the host port binding and add explicit networks:

```yaml
services:
  postgres:
    networks:
      - internal

  backend:
    # remove the ports: section entirely
    networks:
      - internal

  frontend:
    ports:
      - "3000:80"
      - "3443:443"
    networks:
      - internal

networks:
  internal:
    driver: bridge
```

---

### M4 — iOS bridge accepts non-HTTPS URLs

**File:** `mobile/ios-apple-health-bridge/PantryPulseAppleHealthBridge/App/Models.swift`

```swift
var normalizedBaseURL: URL? {
    let trimmed = baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty else { return nil }
    return URL(string: trimmed.trimmingCharacters(in: CharacterSet(charactersIn: "/")))
    // ↑ no scheme validation — accepts file://, http://, data:, etc.
}
```

A malicious QR code could point the bridge at a plaintext `http://` endpoint. The bearer token sent in the `Authorization` header would be transmitted unencrypted and capturable by any network observer between the device and the server.

**Fix:** Enforce HTTPS in `normalizedBaseURL` and in `validated()`:

```swift
var normalizedBaseURL: URL? {
    let trimmed = baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
        .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    guard !trimmed.isEmpty,
          let url = URL(string: trimmed),
          url.scheme == "https"          // ← add this
    else { return nil }
    return url
}

func validated() throws -> BridgePairingPayload {
    guard type == pairingPayloadType else {
        throw BridgeError.invalidPairing("Unsupported pairing payload.")
    }
    guard providerID == appleHealthProviderId else {
        throw BridgeError.invalidPairing("Unsupported provider: \(providerID).")
    }
    guard let url = normalizedBaseURL, url.scheme == "https" else {
        throw BridgeError.invalidPairing("Backend URL must use HTTPS.")
    }
    guard !token.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
        throw BridgeError.invalidPairing("Pairing payload is missing a token.")
    }
    return self
}
```

The Android bridge (`PantryPulseClient.kt`) has the same gap — no scheme validation on the pairing URL before use.

---

## Low Severity

### L1 — Email validation is a `contains('@')` check

**Files:** `backend/src/api/auth.rs` — `register()` and `create_invitation()`

```rust
if !email.contains('@') {
    return Err(AppError::bad_request("email address is invalid"));
}
```

This allows addresses like `@`, `a@`, `@b`, `@@@@`, and arbitrarily long strings. Not directly exploitable with the current feature set, but fragile — particularly if email sending is added in future, as these addresses would cause delivery failures that are hard to trace.

**Fix:** Use a minimal but correct RFC 5322 check. A simple regex or the `email_address` crate covers the common cases without adding complexity:

```toml
# Cargo.toml
email_address = "0.2"
```

```rust
use email_address::EmailAddress;

if !EmailAddress::is_valid(&email) {
    return Err(AppError::bad_request("email address is invalid"));
}
```

---

### L2 — Rate limit cleanup runs synchronously on every request

**File:** `backend/src/rate_limit.rs`

```rust
sqlx::query(
    r#"DELETE FROM auth_rate_limits
       WHERE updated_at < now() - ($1::bigint * interval '1 second')"#,
)
.bind(retention_seconds)
.execute(&state.pool)
.await?;
```

This DELETE runs before every rate-limit check — on every login attempt, registration, altcha challenge, health sync, barcode lookup, and so on. Under moderate load this creates unnecessary write contention on the `auth_rate_limits` table and adds latency to every protected endpoint.

**Options:**

1. **Probabilistic cleanup** — only run the DELETE ~1% of the time using a random check.
2. **Background task** — spawn a `tokio::task` on startup that runs the cleanup on an interval (e.g. every 5 minutes).

```rust
// Option 1: probabilistic (minimal change)
if rand::random::<u8>() < 3 {  // ~1.2% of requests
    sqlx::query("DELETE FROM auth_rate_limits WHERE updated_at < now() - ($1::bigint * interval '1 second')")
        .bind(retention_seconds)
        .execute(&state.pool)
        .await?;
}
```

---

### L3 — Audit logging is sparse

**Files:** `backend/src/api/admin.rs`, rest of `backend/src/api/`

Currently, only `admin.settings.patch` is written to `audit_logs`. Security-relevant events with no audit trail include:

- Login (success and failure)
- Registration
- Account deletion
- Password changes (no endpoint exists yet — see structural recommendation SR4)
- Bridge token creation and revocation
- Health data sync
- Admin role changes

**Fix:** Add audit log writes to all security-relevant actions. Suggested actions to log:

```
auth.login.success        { user_id }
auth.login.failure        { email_blind_index, reason }
auth.register             { user_id }
auth.invitation.created   { created_by, invitation_id }
auth.invitation.revoked   { created_by, invitation_id }
account.deleted           { user_id }
account.password_changed  { user_id }
health.bridge_token.created { user_id, token_id, provider_id }
health.bridge_token.revoked { user_id, token_id }
admin.role.changed        { actor_id, target_user_id, old_role, new_role }
```

---

## Structural Security Recommendations

These are not bugs but architectural additions that should be planned before the app handles production user data at scale.

### SR1 — Introduce a security middleware layer

Consider consolidating security enforcement in one place rather than per-handler. A middleware that runs before routing can:

- Enforce request size limits (prevent large-payload DoS — Axum's `DefaultBodyLimit` is not set)
- Add security headers universally (avoids forgetting them on new routes)
- Log all requests with response status for anomaly detection

```rust
// backend/src/main.rs — add body size limit
use axum::extract::DefaultBodyLimit;

let app = api::router()
    .layer(DefaultBodyLimit::max(5 * 1024 * 1024))  // 5 MB
    .layer(TraceLayer::new_for_http())
    .layer(cors)
    .with_state(state);
```

---

### SR2 — Add a dedicated `/api/auth/logout` endpoint

```
POST /api/auth/logout
Authorization: Bearer <token>
→ 204 No Content
```

Requires a `jti` claim in JWTs (see M1). On logout, record the `jti` in a `revoked_tokens` table with a TTL equal to the token's expiry. Check this table in `decode_token`.

```sql
CREATE TABLE IF NOT EXISTS revoked_tokens (
  jti TEXT PRIMARY KEY,
  revoked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX ON revoked_tokens (expires_at);
```

---

### SR3 — Add a change-password endpoint

There is currently no way to change a password without deleting and re-creating an account. This is a significant usability and security gap.

```
PATCH /api/auth/me/password
Authorization: Bearer <token>
{ "current_password": "...", "new_password": "..." }
→ 204 No Content
```

Requirements:
- Verify `current_password` before accepting the new one
- Enforce the existing minimum 10-character rule on the new password
- On success, revoke all existing tokens for the user (or at least log the event)
- Rate-limit this endpoint (suggest reusing `auth_login_rate_limit_attempts`)

---

### SR4 — Consider a security.txt and responsible disclosure policy

`SECURITY.md` exists and has good content. For production, also serve `/.well-known/security.txt` from nginx pointing to the same policy. This is a low-effort signal that you take security seriously and gives researchers a clear path.

```nginx
location /.well-known/security.txt {
    return 200 "Contact: security@your-domain.example\nExpires: 2027-01-01T00:00:00.000Z\n";
    add_header Content-Type text/plain;
}
```

---

### SR5 — Protect the account import endpoint against zip-bomb/large-payload attacks

**File:** `backend/src/api/account.rs`, `import_account()`

The import endpoint accepts arbitrary JSON (`Value`) and iterates over many sections. There is no size check on the payload before beginning work. A large crafted import payload could consume significant memory and DB time.

**Recommendations:**
- Enforce `DefaultBodyLimit` globally (SR1) — this covers the import endpoint too
- Add a count cap per section during import (e.g. refuse if any section has > 10,000 items)
- Consider processing the import in the background rather than synchronously in the request

---

### SR6 — Implement token binding for health bridge tokens (future)

Health bridge tokens (`pp_hb_*`) currently authenticate based on the token alone. If a token is leaked (e.g. via a log), it can be replayed from any IP.

A future hardening option is to bind bridge tokens to the pairing device's IP range or a device fingerprint during creation, and validate that binding on use. This is a significant scope addition — flag for post-v1 consideration.

---

## Positive Findings

The following are explicitly called out as well-implemented:

| Area | Detail |
|---|---|
| Encryption at rest | XChaCha20-Poly1305 with per-context AAD on all PII — profiles, health samples, foods, goals, invitations, bridge tokens |
| Password hashing | Argon2id with `OsRng` salt via `argon2` crate — correct defaults |
| Blind indexes | HMAC-SHA256 with domain-separated context strings, preventing cross-field correlation |
| Mobile token storage | Android Keystore (AES-GCM, randomized encryption required); iOS Keychain with `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly` |
| SQL injection | All queries use sqlx parameterized bindings throughout — no raw string interpolation found |
| Auth rate limiting | Multi-layer: IP + identifier limits on login, register, altcha, and invite paths. Advisory lock on registration prevents race conditions. ALTCHA proof-of-work deters automation |
| ALTCHA replay prevention | Challenges are single-use (claimed via `used_at`) and TTL-bound — correctly prevents challenge reuse |
| Invitation system | Blind-indexed tokens, expiry, revocation, email-binding, and idempotent claim under transaction — well-designed |
| Production secret enforcement | `JWT_SECRET` and `DATA_ENCRYPTION_KEY` defaults are rejected when `APP_MODE=production` |

---

## Checklist for Claude Code

The following can be used as a task list. Items are ordered by recommended fix priority.

```
[x] H1  Replace CorsLayer::permissive() with domain-restricted CorsLayer
[x] H2  Use email blind index (not raw email) as login rate limit key
[x] M1  Add jti claim to JWTs; implement /api/auth/logout with token revocation
[x] M2  Add Content-Security-Policy header to nginx.conf
[x] M3  Remove backend ports: "8080:8080" from docker-compose.yml; add networks
[x] M4  Enforce https:// scheme in iOS bridge normalizedBaseURL and validated()
[x] M4  Enforce https:// scheme in Android bridge pairing URL validation
[x] L1  Replace contains('@') email validation with a proper RFC 5322 check
[x] L2  Move rate limit cleanup to background task or probabilistic trigger
[x] L3  Add audit log writes for login, register, account deletion, bridge token events
[x] SR1 Set DefaultBodyLimit globally in main.rs (suggest 5MB)
[x] SR2 Implement /api/auth/logout endpoint (depends on M1/jti)
[x] SR3 Implement PATCH /api/auth/me/password endpoint
[x] SR4 Serve /.well-known/security.txt from nginx
[x] SR5 Add per-section count cap in import_account()
[ ] SR6 (future) Investigate device binding for health bridge tokens
```
