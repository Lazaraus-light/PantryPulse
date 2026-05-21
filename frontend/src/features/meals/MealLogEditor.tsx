import { Save, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import type { Food, MealLog } from "../../types";
import { dateFromIsoDateTime } from "../../utils/format";
import {
  defaultMealAmountState,
  loggedAtForMealAmount,
  MealAmountControls,
  type MealAmountBasis,
  type MealAmountState,
  servingMultiplierForAmount
} from "../add/MealAmountControls";

export type MealLogEditPayload = {
  meal_type: string;
  logged_at: string;
  serving_multiplier: number;
  pull_from_pantry: boolean;
};

export function MealLogEditor({
  foods,
  meal,
  onCancel,
  onSave
}: {
  foods: Food[];
  meal: MealLog;
  onCancel: () => void;
  onSave: (payload: MealLogEditPayload) => Promise<void>;
}) {
  const basis = useMemo(() => mealBasis(meal, foods), [foods, meal]);
  const [amount, setAmount] = useState<MealAmountState>(() => amountFromMeal(meal, basis));
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setAmount(amountFromMeal(meal, basis));
  }, [basis, meal]);

  async function save() {
    setBusy(true);
    try {
      await onSave({
        meal_type: amount.mealType,
        logged_at: loggedAtForMealAmount(amount),
        serving_multiplier: servingMultiplierForAmount(basis, amount),
        pull_from_pantry: false
      });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="meal-edit-panel">
      <MealAmountControls food={basis} value={amount} onChange={setAmount} />
      <div className="row-actions">
        <button className="primary-button compact-button" disabled={busy} onClick={() => void save()} type="button">
          <Save size={15} />
          Save
        </button>
        <button className="secondary-button compact-button" disabled={busy} onClick={onCancel} type="button">
          <X size={15} />
          Cancel
        </button>
      </div>
    </div>
  );
}

function amountFromMeal(meal: MealLog, basis: MealAmountBasis): MealAmountState {
  return defaultMealAmountState(basis, {
    mealType: meal.meal_type,
    loggedDate: dateFromIsoDateTime(meal.logged_at),
    servings: meal.serving_multiplier,
    grams: Math.max(1, Math.round(basis.serving_size_amount * meal.serving_multiplier))
  });
}

function mealBasis(meal: MealLog, foods: Food[]): MealAmountBasis {
  const food = meal.food_id ? foods.find((entry) => entry.id === meal.food_id) : null;
  if (food) {
    return food;
  }

  const multiplier = meal.serving_multiplier > 0 ? meal.serving_multiplier : 1;
  return {
    serving_size_amount: 1,
    serving_size_unit: "serving",
    calories_per_serving: meal.calories / multiplier,
    protein_g: meal.protein_g / multiplier,
    carbs_g: meal.carbs_g / multiplier,
    fat_g: meal.fat_g / multiplier,
    fiber_g: meal.fiber_g / multiplier
  };
}
