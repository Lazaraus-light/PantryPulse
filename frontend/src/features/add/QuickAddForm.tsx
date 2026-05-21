import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { api } from "../../services/api";
import type { Food } from "../../types";
import {
  defaultMealAmountState,
  isMealAmountValid,
  loggedAtForMealAmount,
  mealAmountActionLabel,
  MealAmountControls,
  type MealAmountState,
  servingMultiplierForAmount
} from "./MealAmountControls";

export function QuickAddForm({
  defaultLogDate,
  foods,
  selectedFoodId = "",
  token,
  onLogged,
  onError
}: {
  defaultLogDate: string;
  foods: Food[];
  selectedFoodId?: string;
  token: string;
  onLogged: (loggedDate?: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [foodId, setFoodId] = useState(selectedFoodId);
  const [amount, setAmount] = useState<MealAmountState>(
    defaultMealAmountState(null, { loggedDate: defaultLogDate })
  );
  const [busy, setBusy] = useState(false);
  const selectedFood = foods.find((food) => food.id === foodId);

  useEffect(() => {
    setFoodId(selectedFoodId);
  }, [selectedFoodId]);

  useEffect(() => {
    setAmount(defaultMealAmountState(selectedFood, { loggedDate: defaultLogDate }));
  }, [selectedFood?.id, defaultLogDate]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!foodId || !selectedFood || !isMealAmountValid(selectedFood, amount)) {
      return;
    }
    setBusy(true);
    try {
      await api.createMealLog(token, {
        food_id: foodId,
        meal_type: amount.mealType,
        serving_multiplier: servingMultiplierForAmount(selectedFood, amount),
        logged_at: loggedAtForMealAmount(amount),
        pull_from_pantry: true
      });
      await onLogged(amount.loggedDate);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="form-grid" onSubmit={submit}>
      <label>
        Food
        <select value={foodId} onChange={(event) => setFoodId(event.target.value)} required>
          <option value="">Choose food</option>
          {foods.map((food) => (
            <option key={food.id} value={food.id}>
              {food.name}
            </option>
          ))}
        </select>
      </label>
      {selectedFood ? (
        <MealAmountControls food={selectedFood} value={amount} onChange={setAmount} />
      ) : null}
      <button
        className="primary-button"
        disabled={busy || !foodId || !selectedFood || !isMealAmountValid(selectedFood, amount)}
        type="submit"
      >
        <Plus size={18} />
        {mealAmountActionLabel(amount)}
      </button>
    </form>
  );
}
