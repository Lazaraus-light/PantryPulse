# Privacy Policy and Terms of Use: Plan

Related documentation: [README](README.md), [Security](SECURITY.md), [Architecture](ARCHITECTURE.md), [Beta testing](BETA_TESTING.md).

Plan for publishing a privacy policy and terms of use for the public instance at `pantrypulse.gramzon.no`, and for giving self-hosters a template they can adapt. This is an implementation plan, not legal text. Have the final documents reviewed by someone qualified in Norwegian and EU data protection law before relying on them.

## Scope

The privacy policy and terms apply **only to the public instance at `pantrypulse.gramzon.no`**. Each self-hosted PantryPulse server has its own operator, who is the data controller for that server and needs their own terms and privacy policy. Both documents, the in-app pages and the self-hosting docs must say this plainly. The template shipped for self-hosters is a starting point, not a policy that covers them.

## Decisions

| Topic | Decision |
| --- | --- |
| Scope | Documents cover `pantrypulse.gramzon.no` only; self-hosters publish their own (see Scope). |
| Health-data consent | Using `pantrypulse.gramzon.no` requires consenting to the processing of health data. Consent is part of signing up: a required, unticked checkbox, separate from accepting the terms (see section 1). |
| Minimum age | 18+. |
| Erasure | Deleting an account deletes its key at once, so its data can't be read. Audit-log entries about it are scrubbed after 48 hours. The unreadable rows are deleted within 32 days. |
| Backups | The keys in backups are kept for 30 days. After that, a deleted account can't be read from any backup. |
| TheMealDB | The public instance gets a production key as the `THEMEALDB_API_KEY` GitHub Actions secret before leaving beta; the deploy workflow already passes this secret through. Self-hosters bring their own key. |

## 1. Why this matters for PantryPulse

- **GDPR applies.** The public instance is run from Norway (EEA), so the GDPR and the Norwegian Personal Data Act (personopplysningsloven) apply. The supervisory authority is Datatilsynet.
- **Most of the data is health data.** Weight, body fat, BMR inputs, sleep, steps, workouts and detailed food logs are "data concerning health", a special category under GDPR Article 9. Processing it needs **explicit consent** (Art. 9(2)(a)), and it raises the bar for security, retention and breach handling.
- **Consent can be a condition of using the service, but not implied by use.** Because PantryPulse cannot work without processing this data, it is reasonable to require the consent to use the instance. The GDPR still requires the consent to be explicit: a clear affirmative statement that the user gives, kept distinguishable from accepting the terms (Art. 7(2)), and possible to withdraw (here by turning off health sync or deleting the account). Treating the use of the service as consent would not meet that standard, so the decision above is implemented as a sign-up checkbox rather than a sentence in the terms.
- **The Android app reads Health Connect.** Health Connect's permission screen opens the app's rationale screen (`PermissionsRationaleActivity`), which must link to the PantryPulse privacy policy. The privacy policy should in turn point to how Health Connect itself handles data: [Get started with Health Connect](https://support.google.com/android/answer/12201227) and the [Google Privacy Policy](https://policies.google.com/privacy).
- **Third-party data has its own terms.** Link to them from the terms and the privacy policy:
  - Open Food Facts: [terms of use](https://world.openfoodfacts.org/terms-of-use). Its database is licensed under the [Open Database License (ODbL)](https://opendatacommons.org/licenses/odbl/1-0/), which requires attribution wherever its data is shown.
  - TheMealDB: [API terms](https://www.themealdb.com/api.php). The test key `1` is for development and educational use only; a public release needs a supporter key.

## 2. Facts the documents must state (from the code)

| Topic | What PantryPulse does today | Source |
| --- | --- | --- |
| Account data | Email, display name, Argon2id password hash. Email and profile are encrypted at rest; the email is also stored as an HMAC blind index for login lookup. | `auth.rs`, `crypto.rs`, `data_keys.rs` |
| Health and diet data | Profile metrics, food logs, meal plans, goals, pantry, shopping lists, recipes, leftovers, household content and health samples, all encrypted at rest (XChaCha20-Poly1305, one key per user and household). Dates, IDs and status fields stay plaintext for queries. | [ARCHITECTURE.md](ARCHITECTURE.md) |
| Health Connect | Steps, active calories, exercise minutes, sleep, weight and body fat, only after the user turns on sync and grants each permission. Sent only to the server the user chose. | `mobile/android` |
| OCR and barcodes | OCR runs in the browser; only extracted text reaches the server. Barcode lookups go from the **server** to Open Food Facts, so Open Food Facts sees the server, not the user. | `features/ocr`, `api/foods.rs` |
| Recipe search | Search terms go from the server to TheMealDB. | `api/recipes.rs` |
| AI drafts | Off by default. If an operator enables a custom AI endpoint, the text is sent there. | `api/ai.rs` |
| Logs | The audit log records actions such as logins, failures and registrations, with user IDs and blind-indexed emails. **It is kept forever today.** Rate-limit buckets hold blind-indexed IPs and emails for about an hour. nginx and backend container logs contain IP addresses and request paths; the self-hosting compose file now rotates them (3 × 10 MB per service). | `audit.rs`, `rate_limit.rs`, `docker-compose.yml` |
| Browser storage | The session token is kept in `localStorage`. There are no analytics, trackers or advertising cookies. This is strictly necessary storage, so no cookie banner is needed. | `App.tsx` |
| User rights | Export (`/api/account/export`), import, profile editing and password-confirmed deletion already exist. | `api/account.rs` |

## 3. Gaps to close before publishing

1. **Audit log retention.** Add a cleanup job, for example 180 days for security events, and document the period.
2. **Erasure completeness.** Done (`erasure.rs`). The user's key is deleted at once. After 48 hours, the user's id and email blind indexes are removed from `audit_logs`; the 48 hours leave time to investigate abuse, such as an account deleted right after an attack. The remaining rows are deleted by a job that runs every 30 days. See [Account Deletion](SECURITY.md#account-deletion).
3. **Container log retention.** Done for the self-hosting compose file. The public host's Docker daemon or Traefik logs also need rotation configured (`max-size`/`max-file`).
4. **Backups (decided: 30 days for keys).** `scripts/backup.sh` keeps keys in separate files and deletes them after 30 days. The public host still needs a schedule for it, and its volume or VM snapshots need the same limit. The privacy policy must say that a deleted account stays in backups, protected by its key, for up to 30 days.
5. **Consent records.** Health-data consent is implemented: `users.health_data_consent` with `health_data_consent_updated_at`, required for registering or viewing health data and body measurements. Withdrawal shows that registered data must be removed and deletes it after 48 hours (`health_consent.rs`). Still missing: recording which terms and privacy policy version a user accepted.
6. **Minimum age (decided: 18+).** Add an "I am 18 or older" confirmation at sign-up and state the limit in the terms.
7. **TheMealDB key (decided).** The public instance uses a production key from the GitHub Actions secret. For self-hosting, `docker-compose.yml` and `scripts/write-runtime-env.sh` currently default to the test key (`THEMEALDB_API_KEY=1`) with recipe search turned on, and the backend falls back to `1` when the key is empty. Change this so recipe search is off unless the operator sets their own key, and say so in the self-hosting docs.

## 4. Document contents

Both documents open with the scope statement: they cover `pantrypulse.gramzon.no` only, and self-hosted servers are run by their own operators under their own terms.

### Privacy policy

- Who the controller is (operator name or contact for `pantrypulse.gramzon.no`) and how to reach them.
- The data categories from section 2 and the purpose of each.
- Legal bases: the contract (Art. 6(1)(b)) for running the account; explicit consent given at sign-up (Art. 9(2)(a)) for health data and Health Connect sync; legitimate interest (Art. 6(1)(f)) for security logging and abuse prevention.
- Recipients and processors: the hosting provider if not self-run, Open Food Facts and TheMealDB (receiving only barcodes and search terms, from the server), the optional AI endpoint, and no advertisers. Link to their terms (section 1) and to Health Connect's documentation for Android users.
- International transfers: state whether any processor is outside the EEA.
- Retention: the periods from section 3, including the deletion timeline in [SECURITY.md](SECURITY.md#account-deletion).
- Security measures, in plain language: encryption at rest, invite-only registration, rate limiting, password hashing.
- User rights: access, rectification, erasure, portability, restriction, objection, withdrawing consent (turn off health sync or delete the account), complaining to Datatilsynet. Point to the in-app export and delete features.
- Breach notification: notify Datatilsynet within 72 hours and affected users without undue delay when there is high risk.
- Changes: how users are told about a new version.

### Terms of use

- Invite-only beta, provided as is, with no availability guarantee and possible data resets announced in advance.
- **Not medical advice.** Calorie targets, BMR and macro suggestions are estimates; users with medical conditions should consult a professional.
- Eligibility: 18 or older, one account per person, and consent to health-data processing as a condition of using the instance.
- Acceptable use: no abuse, scraping, attacks or illegal content, and responsibility for content shared in households.
- Ownership: users own their data; the code is MIT-licensed open source, separate from these service terms.
- Suspension and termination, including how users can export first.
- Liability limited to the extent Norwegian consumer law allows.
- Governing law: Norway.
- Third-party attribution and links: Open Food Facts (ODbL) and TheMealDB.

## 5. Implementation in the app

| Step | Change |
| --- | --- |
| Pages | Add public `#/privacy` and `#/terms` routes, readable without signing in. Store the text as Markdown in `frontend/src/legal/` with a version string, and render it as plain text components (no raw HTML). |
| Scope banner | Pages show which server they belong to. On `pantrypulse.gramzon.no` they show the public instance's documents; on any other server they show the self-hosting template with "This server is run by … under its own terms", so a self-hosted server never displays the public instance's policy as its own. |
| Instance details | Add operator name, contact email and jurisdiction to backend config (`LEGAL_OPERATOR_NAME`, `LEGAL_CONTACT_EMAIL`) and expose them via a public `/api/instance` endpoint, so self-hosters get correct pages without editing code. |
| Self-hosting docs | State in README and DOCKER.md that self-hosters are the controllers for their servers and must publish their own terms and privacy policy, starting from the template. |
| Links | Footer links on the sign-in and registration screens, in Settings, and in the Android setup screen. The Health Connect rationale screen links to the privacy policy on the server the app is connected to. |
| Consent | Registration gets three required, unticked checkboxes: accept the terms and privacy policy; explicitly consent to health-data processing; confirm 18 or older. Store `policy_version`, `terms_version`, `health_consent_at` and `accepted_at` per user (new migration). |
| Updates | When the version changes, show a blocking "updated terms" screen after login until the user accepts or exports and deletes. |
| Health sync | Before turning on sync, the This phone panel checks that the health-data consent is on record. |
| Retention jobs | Add the audit-log cleanup from section 3 as a background task next to the existing rate-limit cleanup. The 48-hour deletion scrub is done (`erasure.rs`). |
| Third-party attribution | Show "Data from Open Food Facts (ODbL)" with a link wherever barcode results appear, and a TheMealDB credit on external recipe results. |
| Security contact | Replace the placeholder `security.txt` contact (`pantrypulse.local`) in `nginx.conf` with the real contact, and point its `Policy` at the privacy page. |

## 6. Order of work

1. Fill in the controller identity and contact email. The other decisions are recorded above.
2. Close the gaps in section 3 (code and host configuration).
3. Draft both documents from section 4 and get them legally reviewed.
4. Build the pages, config, links and consent records from section 5.
5. Existing beta users accept the new terms and give health-data consent on next login; new users do so at registration.
6. Keep a short record of processing activities (GDPR Art. 30) and a simple DPIA for the health data, since special-category data is processed systematically.
