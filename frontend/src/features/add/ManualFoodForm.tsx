import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { NumberField } from "../../components/ui";
import { api } from "../../services/api";

export function ManualFoodForm({
  initialBarcode = "",
  token,
  onLogged,
  onError
}: {
  initialBarcode?: string;
  token: string;
  onLogged: () => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [mealType, setMealType] = useState("snack");
  const [servings, setServings] = useState(1);
  const [name, setName] = useState("");
  const [barcode, setBarcode] = useState(initialBarcode);
  const [calories, setCalories] = useState(350);
  const [protein, setProtein] = useState(25);
  const [carbs, setCarbs] = useState(35);
  const [fat, setFat] = useState(12);
  const [fiber, setFiber] = useState(0);
  const [sugar, setSugar] = useState(0);
  const [sodium, setSodium] = useState(0);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setBarcode(initialBarcode);
  }, [initialBarcode]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const food = await api.createFood(token, {
        barcode: barcode || null,
        name,
        brand: null,
        serving_size_amount: 1,
        serving_size_unit: "serving",
        calories_per_serving: Number(calories),
        protein_g: Number(protein),
        carbs_g: Number(carbs),
        fat_g: Number(fat),
        fiber_g: Number(fiber),
        sugar_g: Number(sugar),
        sodium_mg: Number(sodium)
      });
      await api.createMealLog(token, {
        food_id: food.id,
        meal_type: mealType,
        serving_multiplier: Number(servings)
      });
      setName("");
      setBarcode("");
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
        Food name
        <input value={name} onChange={(event) => setName(event.target.value)} required />
      </label>
      <label>
        Barcode
        <input value={barcode} onChange={(event) => setBarcode(event.target.value)} inputMode="numeric" />
      </label>
      <div className="number-grid">
        <NumberField label="Calories" value={calories} onChange={setCalories} />
        <NumberField label="Protein" value={protein} onChange={setProtein} />
        <NumberField label="Carbs" value={carbs} onChange={setCarbs} />
        <NumberField label="Fat" value={fat} onChange={setFat} />
        <NumberField label="Fiber" value={fiber} onChange={setFiber} />
        <NumberField label="Sugar" value={sugar} onChange={setSugar} />
        <NumberField label="Sodium" value={sodium} onChange={setSodium} />
      </div>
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
      <button className="primary-button" disabled={busy} type="submit">
        <Plus size={18} />
        Save and log
      </button>
    </form>
  );
}
