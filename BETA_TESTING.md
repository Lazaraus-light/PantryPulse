# PantryPulse Invite-Only Beta Testing

This guide is the source of truth for inviting test users, validating the MVP flows, and reporting issues without exposing private food or health data.

## Beta Goal

PantryPulse is ready for invite-only testers when a new invited user can:

- create an account with an invitation code
- set profile metrics and goals
- add, scan, or create food entries
- log meals and review Today and Diary
- use pantry, shopping lists, recipes, meal planning, and leftovers in basic form
- export account data and understand the backup expectations
- use the app on a phone without seeing admin roles, internal diagnostics, or deployment details

## Access Model

- Public member registration is disabled by default.
- The first active account can register without an invitation and becomes the admin bootstrap account.
- Later accounts are normal member accounts and require invitation codes unless the operator explicitly enables public registration.
- Normal users should see `User registration`, not role labels, admin badges, first-user-admin wording, provider diagnostics, or technical status panels.
- Admins can create, review, and revoke invitations from Settings > Profile.
- Admins can search users from Settings > Admin > Users and issue a one-time temporary password when a tester needs account recovery.
- Invitation tokens are shown only when created. Copy them at creation time and treat them as secrets.
- Invitations can be email-scoped, expire, and be revoked before use.

## Tester Checklist

Use this checklist for each beta account:

- Register with an invite code and log in.
- Open Today and complete the setup checklist enough to set profile metrics and goals.
- Confirm Today shows goal-aware guidance with remaining calories/protein and useful next actions.
- Add a manual food, log it, then confirm it appears in Today and Diary.
- Use barcode scan or barcode lookup for a meal item when camera access is available.
- Create or update a pantry item and move at least one shopping item into pantry.
- Confirm the pantry readiness score and use-soon prompts respond to low stock and use-by dates.
- Create a shopping list item, mark it checked, and clear or move it.
- Create or import a recipe, log a serving, and add missing ingredients to shopping.
- Plan at least one meal for the week, then log, move, or skip it.
- Save a leftover after logging a recipe and log one leftover serving.
- Add a manual Health sample, such as a walk, workout, weight, or steps.
- Export account data from Settings > Data.
- Change the account password from Settings > Profile.
- Sign out and confirm the previous session no longer works after logout.
- On mobile, confirm primary workflows fit without horizontal scrolling or confusing admin-only UI.

## Privacy Expectations

PantryPulse is privacy-first and self-hostable, but beta testers should still avoid sharing sensitive records in bug reports unless they intentionally choose to include them.

- Food logs, goals, profile metrics, health samples, pantry items, shopping lists, recipes, planned meals, and leftovers are encrypted at rest.
- The deployment operator must keep `DATA_ENCRYPTION_KEY` backed up. Losing it makes encrypted user data unrecoverable.
- Account export decrypts the requesting user's data into a local JSON file. Handle exports as private files.
- Admin diagnostics are for operators only. Normal users should not see provider internals, role strings, or deployment status.
- OCR, AI, and external recipe results are review-before-save. Testers should verify drafts before saving.
- Native health bridge pairing payloads contain raw bridge tokens and should be treated like passwords.
- Invitation tokens, password reset tokens, and admin-generated temporary passwords should be copied once, shared out of band, and treated like secrets.

## Backup And Restore

For every invite-only test deployment:

- Back up the PostgreSQL volume before destructive testing.
- Back up `DATA_ENCRYPTION_KEY` and `JWT_SECRET` outside the repository.
- Ask testers to export their account data before account deletion or database reset testing.
- Restore account exports only into the currently authenticated user's account.
- Use [DEPLOYMENT.md](DEPLOYMENT.md) for database backup and restore commands.

## Known Beta Limits

The invite-only MVP does not require these to be production-complete:

- full Garmin, Samsung Health, or Apple Health production sync
- native mobile app releases
- advanced AI coaching or chat
- public federation or social feeds
- price tracking
- complete external recipe provider coverage

AI must remain optional. PantryPulse should remain useful with manual food logging, barcode/Open Food Facts lookup, pantry, shopping lists, recipes, meal planning, leftovers, export, and admin-managed invites.

## Bug Reports

Keep reports short and reproducible:

- browser and device
- app page or workflow
- exact steps
- expected result
- actual result
- screenshot only if it does not reveal private data
- whether the account is admin or normal user, without sharing role labels from the UI

Admins can include relevant Settings > Admin diagnostics when they are safe to share. Normal testers should not be asked to paste private food logs, health logs, account exports, bridge tokens, invitation tokens, or environment secrets into issue reports.

## Release Gate

Before inviting testers, verify:

- Docker Compose builds and starts.
- Frontend build and tests pass.
- Backend auth tests pass, including invite-only registration behavior.
- Public registration remains disabled by default after the first active account.
- Sign-out revokes the active session token server-side.
- Password change works, and admin-generated temporary passwords force password change on next sign-in.
- Normal users cannot see admin/status diagnostics.
- Core logging from Add to Today and Diary works.
- Account export is available and backup instructions are linked.
