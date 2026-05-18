import { round } from "../../utils/format";

export type MealAmountBasis = {
  serving_size_amount: number;
  serving_size_unit: string;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g?: number | null;
};

export type MealAmountMode = "servings" | "grams";

export type MealAmountState = {
  mealType: string;
  mode: MealAmountMode;
  servings: number;
  grams: number;
};

export function defaultMealAmountState(food?: MealAmountBasis | null): MealAmountState {
  return {
    mealType: "snack",
    mode: "servings",
    servings: 1,
    grams: defaultGramAmount(food)
  };
}

export function canUseGramAmount(food?: MealAmountBasis | null) {
  return Boolean(food && food.serving_size_amount > 0 && isGramUnit(food.serving_size_unit));
}

export function servingMultiplierForAmount(food: MealAmountBasis, amount: MealAmountState) {
  if (amount.mode === "grams" && canUseGramAmount(food)) {
    return Math.max(amount.grams, 0) / food.serving_size_amount;
  }
  return Math.max(amount.servings, 0);
}

export function isMealAmountValid(food: MealAmountBasis, amount: MealAmountState) {
  return servingMultiplierForAmount(food, amount) > 0;
}

export function mealAmountPreview(food: MealAmountBasis, amount: MealAmountState) {
  const multiplier = servingMultiplierForAmount(food, amount);
  return {
    calories: food.calories_per_serving * multiplier,
    protein_g: food.protein_g * multiplier,
    carbs_g: food.carbs_g * multiplier,
    fat_g: food.fat_g * multiplier,
    fiber_g: (food.fiber_g ?? 0) * multiplier
  };
}

export function MealAmountControls({
  food,
  value,
  onChange
}: {
  food: MealAmountBasis;
  value: MealAmountState;
  onChange: (value: MealAmountState) => void;
}) {
  const gramsAvailable = canUseGramAmount(food);
  const activeMode = value.mode === "grams" && gramsAvailable ? "grams" : "servings";
  const preview = mealAmountPreview(food, { ...value, mode: activeMode });

  function setMode(mode: MealAmountMode) {
    onChange({
      ...value,
      mode,
      grams: value.grams > 0 ? value.grams : defaultGramAmount(food)
    });
  }

  return (
    <div className="meal-amount-controls">
      <div className="number-grid">
        <label>
          Meal
          <select value={value.mealType} onChange={(event) => onChange({ ...value, mealType: event.target.value })}>
            <option value="breakfast">Breakfast</option>
            <option value="lunch">Lunch</option>
            <option value="dinner">Dinner</option>
            <option value="snack">Snack</option>
          </select>
        </label>
        <label>
          Amount type
          <span className="amount-toggle">
            <button
              className={activeMode === "servings" ? "active" : ""}
              onClick={() => setMode("servings")}
              type="button"
            >
              Portions
            </button>
            <button
              className={activeMode === "grams" ? "active" : ""}
              disabled={!gramsAvailable}
              onClick={() => setMode("grams")}
              type="button"
            >
              Grams
            </button>
          </span>
        </label>
      </div>

      {activeMode === "grams" ? (
        <label>
          Grams
          <input
            value={value.grams}
            onChange={(event) => onChange({ ...value, mode: "grams", grams: Number(event.target.value) })}
            type="number"
            min="1"
            step="1"
          />
        </label>
      ) : (
        <label>
          Portions
          <input
            value={value.servings}
            onChange={(event) => onChange({ ...value, mode: "servings", servings: Number(event.target.value) })}
            type="number"
            min="0.1"
            step="0.1"
          />
        </label>
      )}

      <p className="amount-preview">
        {round(preview.calories)} kcal · {round(preview.protein_g)}p / {round(preview.carbs_g)}c / {round(preview.fat_g)}f
        <span>1 portion = {round(food.serving_size_amount)} {food.serving_size_unit}</span>
      </p>
    </div>
  );
}

function defaultGramAmount(food?: MealAmountBasis | null) {
  return canUseGramAmount(food) ? Math.round(food!.serving_size_amount) : 100;
}

function isGramUnit(unit: string) {
  return ["g", "gram", "grams"].includes(unit.trim().toLowerCase());
}
