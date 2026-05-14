import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { NumberField, StatusPill } from "../../components/ui";
import { defaultDraftFood } from "../app/defaults";
import { api } from "../../services/api";
import type { FoodDraftPayload, FoodEntryDraft, Household } from "../../types";

export function OcrReviewForm({
  draft,
  households,
  token,
  onChanged,
  onError
}: {
  draft: FoodEntryDraft;
  households: Household[];
  token: string;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [draftFood, setDraftFood] = useState<FoodDraftPayload>(draft.parsed_food);
  const [visibility, setVisibility] = useState("local");
  const [householdId, setHouseholdId] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setDraftFood(draft.parsed_food ?? defaultDraftFood);
  }, [draft]);

  async function confirmDraft() {
    setBusy(true);
    try {
      await api.confirmDraft(token, draft.id, {
        food: draftFood,
        visibility,
        household_id: visibility === "household" ? householdId : null
      });
      await onChanged("Draft confirmed and food saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="panel nested-panel">
      <div className="section-heading">
        <h2>Review nutrition draft</h2>
        <StatusPill label={draft.status} tone={draft.status === "pending" ? "warn" : "good"} />
      </div>

      <DraftFoodFields value={draftFood} onChange={setDraftFood} />

      {draft.warnings.length > 0 ? (
        <ul className="plain-list compact-list">
          {draft.warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
        </ul>
      ) : null}

      <div className="number-grid review-actions">
        <label>
          Visibility
          <select value={visibility} onChange={(event) => setVisibility(event.target.value)}>
            <option value="local">Local</option>
            <option value="household">Household</option>
          </select>
        </label>
        <label>
          Household
          <select value={householdId} onChange={(event) => setHouseholdId(event.target.value)} disabled={visibility !== "household"}>
            <option value="">Select</option>
            {households.map((household) => (
              <option key={household.id} value={household.id}>
                {household.name}
              </option>
            ))}
          </select>
        </label>
      </div>

      <button className="primary-button" disabled={busy || draft.status !== "pending"} onClick={confirmDraft} type="button">
        <Plus size={18} />
        Save reviewed food
      </button>
    </section>
  );
}

export function DraftFoodFields({
  value,
  onChange
}: {
  value: FoodDraftPayload;
  onChange: (value: FoodDraftPayload) => void;
}) {
  return (
    <div className="form-grid">
      <label>
        Food name
        <input value={value.name} onChange={(event) => onChange({ ...value, name: event.target.value })} />
      </label>
      <label>
        Brand
        <input value={value.brand ?? ""} onChange={(event) => onChange({ ...value, brand: event.target.value || null })} />
      </label>
      <label>
        Barcode
        <input value={value.barcode ?? ""} onChange={(event) => onChange({ ...value, barcode: event.target.value || null })} inputMode="numeric" />
      </label>
      <div className="number-grid">
        <label>
          Serving
          <input value={value.serving_size_amount} onChange={(event) => onChange({ ...value, serving_size_amount: Number(event.target.value) })} type="number" min="0.1" step="0.1" />
        </label>
        <label>
          Unit
          <input value={value.serving_size_unit} onChange={(event) => onChange({ ...value, serving_size_unit: event.target.value })} />
        </label>
        <NumberField label="Calories" value={value.calories_per_serving} onChange={(next) => onChange({ ...value, calories_per_serving: next })} />
        <NumberField label="Protein" value={value.protein_g} onChange={(next) => onChange({ ...value, protein_g: next })} />
        <NumberField label="Carbs" value={value.carbs_g} onChange={(next) => onChange({ ...value, carbs_g: next })} />
        <NumberField label="Fat" value={value.fat_g} onChange={(next) => onChange({ ...value, fat_g: next })} />
        <NumberField label="Fiber" value={value.fiber_g ?? 0} onChange={(next) => onChange({ ...value, fiber_g: next })} />
        <NumberField label="Sugar" value={value.sugar_g ?? 0} onChange={(next) => onChange({ ...value, sugar_g: next })} />
        <NumberField label="Sodium" value={value.sodium_mg ?? 0} onChange={(next) => onChange({ ...value, sodium_mg: next })} />
      </div>
    </div>
  );
}
