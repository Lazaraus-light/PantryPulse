Closes #<!-- issue number, if there is one -->

## What changed

## Why

## How I tested it

<!-- Tick what applies and remove the rest. -->

- [ ] Backend: `cargo test` in `backend/` (set `PANTRYPULSE_TEST_DATABASE_URL` to also run the database tests)
- [ ] Frontend: `npm test` and `npm run build` in `frontend/`
- [ ] Android: `./gradlew testHealthconnectDebugUnitTest assembleHealthconnectDebug` in `mobile/android/`
- [ ] Tried it in a running stack: `docker compose -f docker-compose.yml -f docker-compose.build.yml up -d --build`

## Checklist

- [ ] No passwords, tokens, invitation codes, `.env` contents or real user or health data in the diff, screenshots or logs
- [ ] Database changes are new migrations; existing migrations are not edited
- [ ] Encrypted payload changes keep existing data readable
- [ ] Docs updated if behavior changed (README, API.md, SECURITY.md, CHANGELOG.md)
