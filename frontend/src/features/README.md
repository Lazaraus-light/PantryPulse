# Frontend Feature Modules

Feature folders provide the target ownership boundaries for PantryPulse UI work:

- `auth`
- `add`
- `foods`
- `diary`
- `meals`
- `macros`
- `goals`
- `health`
- `households`
- `federation`
- `admin`
- `settings`
- `shopping`
- `recipes`
- `status`
- `analytics`
- `ocr`
- `pantry`
- `ai`

Shared app defaults currently live in `features/app`. The unified add flow lives in `features/add`, reusable nutrition review/OCR components live in `features/ocr`, and active Goals, Health, Household, Status, and Admin screens now live in their feature folders. Future feature work should keep page-specific state and components in the matching folder instead of growing `App.tsx` or `pages`.
