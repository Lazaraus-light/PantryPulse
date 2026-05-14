import type { FoodEntryDraft, Household } from "../../types";
import { NutritionScanner as OcrNutritionScanner } from "../ocr/NutritionScanner";

export function NutritionScanner({
  drafts,
  households,
  token,
  onChanged,
  onError
}: {
  drafts: FoodEntryDraft[];
  households: Household[];
  token: string;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  return (
    <OcrNutritionScanner
      drafts={drafts}
      households={households}
      token={token}
      onChanged={onChanged}
      onError={onError}
    />
  );
}
