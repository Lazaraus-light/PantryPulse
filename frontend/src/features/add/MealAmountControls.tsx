import { loggedAtForDate, round, todayIso } from "../../utils/format";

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
  loggedDate: string;
  mode: MealAmountMode;
  servings: number;
  grams: number;
};

const mealPreferenceKey = "pantrypulse.lastMealType";
const allowedMealTypes = ["breakfast", "lunch", "dinner", "snack"];

export function defaultMealAmountState(
  food?: MealAmountBasis | null,
  overrides: Partial<MealAmountState> = {}
): MealAmountState {
  return {
    mealType: overrides.mealType ?? defaultMealType(),
    loggedDate: overrides.loggedDate ?? todayIso(),
    mode: "servings",
    servings: overrides.servings ?? 1,
    grams: overrides.grams ?? defaultGramAmount(food),
    ...overrides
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

export function loggedAtForMealAmount(amount: MealAmountState) {
  return loggedAtForDate(amount.loggedDate || todayIso());
}

export function mealAmountActionLabel(amount: MealAmountState, action = "Add") {
  return amount.loggedDate === todayIso()
    ? `${action} to today`
    : `${action} to ${amount.loggedDate}`;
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

  function setMealType(mealType: string) {
    rememberMealType(mealType);
    onChange({ ...value, mealType });
  }

  return (
    <div className="meal-amount-controls">
      <div className="number-grid">
        <label>
          Meal
          <select value={value.mealType} onChange={(event) => setMealType(event.target.value)}>
            <option value="breakfast">Breakfast</option>
            <option value="lunch">Lunch</option>
            <option value="dinner">Dinner</option>
            <option value="snack">Snack</option>
          </select>
        </label>
        <label>
          Date
          <input
            type="date"
            value={value.loggedDate}
            onChange={(event) => onChange({ ...value, loggedDate: event.target.value || todayIso() })}
          />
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

      <div className="amount-shortcuts" aria-label="Quick amount choices">
        <button type="button" onClick={() => onChange({ ...value, mode: "servings", servings: 0.5 })}>
          0.5x
        </button>
        <button type="button" onClick={() => onChange({ ...value, mode: "servings", servings: 1 })}>
          1x
        </button>
        <button type="button" onClick={() => onChange({ ...value, mode: "servings", servings: 1.5 })}>
          1.5x
        </button>
        <button type="button" onClick={() => onChange({ ...value, mode: "servings", servings: 2 })}>
          2x
        </button>
        {gramsAvailable ? (
          <>
            <button type="button" onClick={() => onChange({ ...value, mode: "grams", grams: 100 })}>
              100g
            </button>
            <button type="button" onClick={() => onChange({ ...value, mode: "grams", grams: Math.round(food.serving_size_amount) })}>
              Label
            </button>
          </>
        ) : null}
      </div>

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
  return ["g", "gram", "grams", "gramme", "grammes"].includes(unit.trim().toLowerCase());
}

function defaultMealType() {
  const saved = storedMealType();
  if (saved) {
    return saved;
  }
  const hour = new Date().getHours();
  if (hour < 10) {
    return "breakfast";
  }
  if (hour < 14) {
    return "lunch";
  }
  if (hour < 21) {
    return "dinner";
  }
  return "snack";
}

function storedMealType() {
  if (typeof window === "undefined") {
    return null;
  }
  try {
    const value = window.localStorage.getItem(mealPreferenceKey);
    return value && allowedMealTypes.includes(value) ? value : null;
  } catch {
    return null;
  }
}

function rememberMealType(mealType: string) {
  if (!allowedMealTypes.includes(mealType)) {
    return;
  }
  if (typeof window === "undefined") {
    return;
  }
  try {
    window.localStorage.setItem(mealPreferenceKey, mealType);
  } catch {
    // Ignore storage failures; meal logging should still work.
  }
}
