import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { api } from "../../services/api";
import type { FoodDraftPayload } from "../../types";
import { defaultDraftFood } from "../app/defaults";
import { DraftFoodFields } from "../ocr/OcrReviewForm";
import {
  defaultMealAmountState,
  isMealAmountValid,
  loggedAtForMealAmount,
  mealAmountActionLabel,
  MealAmountControls,
  type MealAmountState,
  servingMultiplierForAmount
} from "./MealAmountControls";

export function ManualFoodForm({
  defaultLogDate,
  initialBarcode = "",
  token,
  onLogged,
  onChanged,
  onError
}: {
  defaultLogDate: string;
  initialBarcode?: string;
  token: string;
  onLogged: (loggedDate?: string) => Promise<void>;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [draftFood, setDraftFood] = useState<FoodDraftPayload>(() => manualDraft(initialBarcode));
  const [amount, setAmount] = useState<MealAmountState>(
    defaultMealAmountState(draftFood, { loggedDate: defaultLogDate })
  );
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setDraftFood((current) => ({
      ...current,
      barcode: initialBarcode || null
    }));
  }, [initialBarcode]);

  useEffect(() => {
    setAmount((current) => ({
      ...current,
      loggedDate: defaultLogDate
    }));
  }, [defaultLogDate]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    await saveFood(true);
  }

  async function saveFood(logAfterSave: boolean) {
    if (!draftFood.name.trim()) {
      return;
    }
    setBusy(true);
    try {
      const food = await api.createFood(token, {
        ...draftFood,
        barcode: draftFood.barcode || null,
        brand: draftFood.brand || null
      });
      if (logAfterSave) {
        await api.createMealLog(token, {
          food_id: food.id,
          meal_type: amount.mealType,
          serving_multiplier: servingMultiplierForAmount(food, amount),
          logged_at: loggedAtForMealAmount(amount),
          pull_from_pantry: true
        });
        resetForm();
        await onLogged(amount.loggedDate);
      } else {
        resetForm();
        await onChanged("Food saved.");
      }
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  function resetForm() {
    const nextDraft = manualDraft();
    setDraftFood(nextDraft);
    setAmount(defaultMealAmountState(nextDraft, { loggedDate: defaultLogDate }));
  }

  const validForLog = Boolean(draftFood.name.trim()) && isMealAmountValid(draftFood, amount);

  return (
    <form className="form-grid" onSubmit={submit}>
      <DraftFoodFields value={draftFood} onChange={setDraftFood} />
      <MealAmountControls food={draftFood} value={amount} onChange={setAmount} />
      <div className="row-actions">
        <button className="primary-button" disabled={busy || !validForLog} type="submit">
          <Plus size={18} />
          Save and {mealAmountActionLabel(amount, "log").toLowerCase()}
        </button>
        <button
          className="secondary-button"
          disabled={busy || !draftFood.name.trim()}
          onClick={() => void saveFood(false)}
          type="button"
        >
          Save food only
        </button>
      </div>
    </form>
  );
}

function manualDraft(barcode = ""): FoodDraftPayload {
  return {
    ...defaultDraftFood,
    barcode: barcode || null,
    serving_size_amount: 100,
    serving_size_unit: "g",
    calories_per_serving: 350,
    protein_g: 25,
    carbs_g: 35,
    fat_g: 12,
    fiber_g: 0,
    sugar_g: 0,
    sodium_mg: 0
  };
}
