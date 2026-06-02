import { Save, Trash2, Utensils, X } from "lucide-react";
import { useState } from "react";
import { StatusPill } from "../../components/ui";
import type { RecipeLeftover } from "../../types";
import type { LeftoverPromptDraft } from "./recipeTypes";
import {
  defaultLeftoverExpiresOn,
  formatKcal,
  formatLeftoverExpiry,
  formatServings,
  groupLeftoversByStorage,
  labelStorageLocation,
  leftoverExpiryLabel,
  leftoverExpiryTone
} from "./recipeUtils";

export function AfterLogLeftoverPrompt({
  draft,
  onChange,
  onDismiss,
  onSave
}: {
  draft: LeftoverPromptDraft;
  onChange: (draft: LeftoverPromptDraft) => void;
  onDismiss: () => void;
  onSave: () => void;
}) {
  return (
    <section className="panel leftover-prompt-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">After logging</p>
          <h2>Save leftovers?</h2>
        </div>
        <StatusPill label={draft.title} tone="accent" />
      </div>
      <div className="leftover-prompt-row">
        <label>
          Servings left
          <input
            type="number"
            min={0.1}
            step={0.1}
            value={draft.serving_count}
            onChange={(event) => onChange({ ...draft, serving_count: Number(event.target.value) })}
          />
        </label>
        <label>
          Storage
          <select
            value={draft.storage_location}
            onChange={(event) => onChange({
              ...draft,
              storage_location: event.target.value,
              expires_on: defaultLeftoverExpiresOn(event.target.value)
            })}
          >
            <option value="fridge">Fridge</option>
            <option value="freezer">Freezer</option>
            <option value="pantry">Pantry</option>
            <option value="other">Other</option>
          </select>
        </label>
        <label>
          Use by
          <input
            type="date"
            value={draft.expires_on}
            onChange={(event) => onChange({ ...draft, expires_on: event.target.value })}
          />
        </label>
        <label>
          Notes
          <input value={draft.notes} onChange={(event) => onChange({ ...draft, notes: event.target.value })} />
        </label>
        <button className="primary-button compact-button" type="button" onClick={onSave}>
          <Save size={15} />
          Save
        </button>
        <button className="secondary-button compact-button" type="button" onClick={onDismiss}>
          <X size={15} />
          Skip
        </button>
      </div>
    </section>
  );
}

export function LeftoversPanel({
  leftovers,
  onDelete,
  onLog
}: {
  leftovers: RecipeLeftover[];
  onDelete: (leftover: RecipeLeftover) => void;
  onLog: (leftover: RecipeLeftover, mealType: string, servings: number) => void;
}) {
  const totalServings = leftovers.reduce((total, leftover) => total + leftover.remaining_servings, 0);
  const grouped = groupLeftoversByStorage(leftovers);
  const attentionCount = leftovers.filter((leftover) => leftoverExpiryTone(leftover) === "warn").length;
  const freezerCount = leftovers.filter((leftover) => leftover.storage_location === "freezer").length;

  return (
    <section className="panel leftovers-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Leftovers</p>
          <h2>Ready to log later</h2>
        </div>
        <StatusPill label={`${formatServings(totalServings)} stored`} tone={leftovers.length ? "accent" : "neutral"} />
      </div>
      <div className="leftover-summary-row">
        <StatusPill label={`${attentionCount} need attention`} tone={attentionCount ? "warn" : "good"} />
        <StatusPill label={`${freezerCount} frozen`} tone={freezerCount ? "neutral" : "neutral"} />
      </div>
      {leftovers.length ? (
        <div className="leftover-list">
          {grouped.map((group) => (
            <section className="leftover-storage-group" key={group.storageLocation}>
              <div className="leftover-storage-heading">
                <strong>{labelStorageLocation(group.storageLocation)}</strong>
                <span>{formatServings(group.servings)} stored</span>
              </div>
              {group.leftovers.map((leftover) => (
                <LeftoverRow
                  key={leftover.id}
                  leftover={leftover}
                  onDelete={() => onDelete(leftover)}
                  onLog={(mealType, servings) => onLog(leftover, mealType, servings)}
                />
              ))}
            </section>
          ))}
        </div>
      ) : (
        <p className="empty-state">Save leftovers from recipes or planned meals to log them later.</p>
      )}
    </section>
  );
}

function LeftoverRow({
  leftover,
  onDelete,
  onLog
}: {
  leftover: RecipeLeftover;
  onDelete: () => void;
  onLog: (mealType: string, servings: number) => void;
}) {
  const [mealType, setMealType] = useState("lunch");
  const [servings, setServings] = useState(1);
  const selectedServings = Math.min(Math.max(0.1, servings), leftover.remaining_servings);
  const expiryTone = leftoverExpiryTone(leftover);

  return (
    <article className="leftover-row">
      <div className="leftover-details">
        <span>{labelStorageLocation(leftover.storage_location)}{" \u00b7 "}{formatServings(leftover.remaining_servings)} left</span>
        <strong>{leftover.title}</strong>
        <small>{formatKcal(leftover.calories_per_serving)} / serving{" \u00b7 "}{formatLeftoverExpiry(leftover)}</small>
        {leftover.notes ? <small>{leftover.notes}</small> : null}
      </div>
      <div className="leftover-actions">
        <StatusPill label={leftoverExpiryLabel(leftover)} tone={expiryTone} />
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
          <input type="number" min={0.1} max={leftover.remaining_servings} step={0.1} value={servings} onChange={(event) => setServings(Number(event.target.value))} />
        </label>
        <button className="secondary-button compact-button" type="button" onClick={() => onLog(mealType, selectedServings)}>
          <Utensils size={15} />
          Log
        </button>
        <button className="icon-button danger" type="button" onClick={onDelete} aria-label={`Remove ${leftover.title} leftover`}>
          <Trash2 size={17} />
        </button>
      </div>
    </article>
  );
}
