# Frontend Feature Modules

Feature folders provide the target ownership boundaries for PantryPulse UI work:

- `auth`
- `foods`
- `meals`
- `macros`
- `goals`
- `health`
- `households`
- `federation`
- `admin`
- `settings`
- `analytics`
- `ocr`
- `ai`

Shared app defaults currently live in `features/app`. Future feature work should move page-specific state and components into the matching folder instead of growing `App.tsx`.
