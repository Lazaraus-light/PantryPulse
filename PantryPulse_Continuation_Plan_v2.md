# PantryPulse — Updated Continuation Plan (Navigation + Unified Log/Scan)

## Navigation Update

The mobile-first navigation should now be:

```text
Today
Health
+
Settings
```

The center `+` button replaces separate:

```text
Log
Scan
```

The `+` action should be visually emphasized:

- slightly larger than other navigation icons
- floating-action-button inspired
- thumb-friendly placement
- optimized for fast food entry

---

# Unified Log + Scan Flow

The `+` button should open a unified logging interface.

This interface becomes the central intake point for:

- food logging
- barcode scanning
- OCR nutrition entry
- quick add macros
- recent foods
- favorite meals
- manual entry

The user should never need to think about:
- "Do I go to log or scan?"

The app should guide them through the fastest possible path.

---

# Unified Add Flow Structure

## `+` Button Opens

```text
Quick Add Sheet / Modal
```

Recommended sections:

```text
Search foods
Recent foods
Favorite foods
Barcode scan
Nutrition scan
Quick add calories/macros
Manual food entry
```

---

# Barcode Scanning Requirements

## Barcode Scanning

Must be implemented without AI.

Recommended frontend library:

```text
@zxing/browser
```

Required flow:

```text
Open camera
Scan barcode
Check:
  user foods
  household foods
  local foods
  Open Food Facts
If found:
  preview import/log
If not found:
  offer manual entry or nutrition scan
```

Barcode scanning is now considered part of MVP.

---

# Nutrition Label Scanning Requirements

## OCR/Nutrition Scanning

The app should support nutrition-label scanning even without AI.

## Initial OCR Plan

Recommended first implementation:

```text
Tesseract OCR
```

This allows:

- local OCR processing
- self-hosted support
- Raspberry Pi compatibility
- no AI dependency required

## OCR Workflow

```text
User photographs nutrition label
OCR extracts text
Backend parses fields
User reviews extracted values
User confirms/corrects values
Food is saved locally
```

---

# OCR Parsing Requirements

## Parse These Fields

- Calories
- Protein
- Carbs
- Sugar
- Fat
- Saturated fat
- Fiber
- Sodium/salt
- Serving size

## Important Rule

OCR results must never auto-save.

User review is always required.

---

# AI Enhancement Behavior

## AI Is Optional

AI should enhance OCR quality and meal parsing, but OCR itself must work without AI.

## Without AI

Nutrition scanning button should be:

```text
Enabled
```

using OCR-only mode.

## With AI

If an AI provider is connected:

```text
OCR text
→ AI cleanup/parsing
→ structured food draft
→ user confirmation
```

---

# Optional Future AI-Only Features

Some future features may remain disabled until AI exists:

```text
Meal photo recognition
Natural language meal understanding
Portion estimation from image
Smart recipe generation
```

These can appear as:

```text
Disabled/greyed-out
"Requires AI provider"
```

But barcode and nutrition scanning themselves should work without AI.

---

# Updated Navigation Architecture

## Replace Current Screen Model

Old:

```ts
"today" | "log" | "scan" | "health" | "settings"
```

New:

```ts
"today" | "add" | "health" | "settings"
```

Where:

```text
add
```

is the unified quick-log experience.

---

# Updated Bottom Navigation Behavior

## Recommended Layout

```text
[Today]   [Health]   [+]   [Settings]
```

OR:

```text
[Today]   [+]   [Health]   [Settings]
```

depending on mobile spacing.

## `+` Button Styling

Requirements:

- visually emphasized
- slightly larger
- circular
- floating-action-button inspired
- primary accent color
- accessible touch size

---

# Updated Frontend Refactor Requirements

## New Required Files

```text
frontend/src/features/add/
  AddSheet.tsx
  AddActions.tsx
  BarcodeScanner.tsx
  NutritionScanner.tsx
  QuickAddForm.tsx
  RecentFoods.tsx
  FavoriteFoods.tsx
  ManualFoodForm.tsx
```

---

# Nutrition Scanner Component

## New OCR Components

```text
frontend/src/features/ocr/
  NutritionScanner.tsx
  OcrReviewForm.tsx
  OcrDraftCard.tsx
```

---

# Backend OCR Continuation

## Backend OCR Requirements

Add OCR processing service abstraction:

```rust
trait OcrProvider {
    async fn extract_text(&self, image_bytes: &[u8]) -> Result<String>;
}
```

## Suggested Providers

```text
tesseract_local
future_ai_enhanced
future_cloud_ocr
```

---

# Updated MVP Definition

## MVP Includes

- Authentication
- Food logging
- Unified add flow
- Barcode scanning
- OCR nutrition scanning
- Goals
- Macros
- Docker deployment
- Themes
- Household foundations
- Open Food Facts readiness

---

# Updated Continuation Priorities

## Highest Priority

### 1. Simplify Navigation

Move secondary features under Settings.

### 2. Replace Log + Scan with Unified Add Flow

Create a single fast intake flow.

### 3. Implement Barcode Scanner

Must be functional in MVP.

### 4. Implement OCR Nutrition Scanner

Must work without AI.

### 5. Split Frontend Into Smaller Feature Files

Reduce frontend complexity.

### 6. Add Open Food Facts Provider

Complete barcode food lookup.

---

# Updated Codex Continuation Prompt

```text
You are continuing development of the existing PantryPulse project.

Navigation changes:
- Remove separate Log and Scan tabs.
- Replace them with a unified "+" add flow.
- The "+" button should be visually emphasized and slightly larger than the other nav icons.
- The add flow becomes the central intake point for food logging.

Bottom navigation should become:
- Today
- Health
- +
- Settings

The "+" add flow should include:
- Search foods
- Recent foods
- Favorite foods
- Barcode scanning
- Nutrition label scanning
- Quick add macros
- Manual food entry

Barcode scanning:
- Must work without AI.
- Use a browser barcode scanning library such as @zxing/browser.
- Lookup order:
  1. User foods
  2. Household foods
  3. Local instance foods
  4. Open Food Facts
  5. Manual/OCR creation

Nutrition label scanning:
- Must work without AI.
- Use OCR (recommended: Tesseract).
- OCR should extract nutrition fields and create a review draft.
- User confirmation is required before saving.

AI:
- AI is optional enhancement only.
- OCR and barcode scanning must function without AI.
- AI can improve OCR cleanup and future meal/photo parsing.

Frontend requirements:
- Split AppPages.tsx into smaller feature/page files.
- Create feature folders for add flow, OCR, settings, goals, households, admin, etc.
- Keep existing backend API behavior unchanged while refactoring frontend.

Do not:
- Add too many bottom navigation tabs.
- Depend on AI for MVP scanning features.
- Auto-save OCR results.
- Remove Docker/self-hosting support.
- Remove Rust backend.
```
