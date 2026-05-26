# Frontend Feature Modules

Related documentation: [Project README](../../../README.md), [Architecture](../../../ARCHITECTURE.md), [API](../../../API.md), [Progress](../../../PROGRESS.md).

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
- `analytics`
- `ocr`
- `pantry`
- `ai`

Shared app defaults currently live in `features/app`. The unified add flow lives in `features/add`, reusable nutrition review/OCR components live in `features/ocr`, and active Goals, Health, Household, Recipes, and Admin screens now live in their feature folders. Recipe-owned UI includes recipe management plus weekly meal planning, repeat/move/skip planner actions, batch planning, encrypted leftovers with after-log prompts, use-by dates, storage grouping, and meal-plan shopping actions. Technical status and diagnostics are admin-owned, not a normal user-facing feature area. Future feature work should keep page-specific state and components in the matching folder instead of growing `App.tsx` or `pages`.
