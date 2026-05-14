import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { api } from "../../services/api";
import type { Food } from "../../types";

export function QuickAddForm({
  foods,
  selectedFoodId = "",
  token,
  onLogged,
  onError
}: {
  foods: Food[];
  selectedFoodId?: string;
  token: string;
  onLogged: () => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [foodId, setFoodId] = useState(selectedFoodId);
  const [mealType, setMealType] = useState("snack");
  const [servings, setServings] = useState(1);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setFoodId(selectedFoodId);
  }, [selectedFoodId]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!foodId) {
      return;
    }
    setBusy(true);
    try {
      await api.createMealLog(token, {
        food_id: foodId,
        meal_type: mealType,
        serving_multiplier: Number(servings)
      });
      await onLogged();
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
      <div className="number-grid">
        <label>
          Meal
          <select value={mealType} onChange={(event) => setMealType(event.target.value)}>
            <option value="breakfast">Breakfast</option>
            <option value="lunch">Lunch</option>
            <option value="dinner">Dinner</option>
            <option value="snack">Snack</option>
          </select>
        </label>
        <label>
          Servings
          <input value={servings} onChange={(event) => setServings(Number(event.target.value))} type="number" min="0.1" step="0.1" />
        </label>
      </div>
      <button className="primary-button" disabled={busy || !foodId} type="submit">
        <Plus size={18} />
        Log selected food
      </button>
    </form>
  );
}
