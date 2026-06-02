import { Activity, Plus } from "lucide-react";
import type { FormEventHandler } from "react";
import type { HealthProvider } from "../../types";
import {
  activityOptions,
  canSubmitManual,
  isProfileMetricKind,
  type HealthPreset,
  type ManualHealthMode
} from "./healthManual";

type HealthManualLogPanelProps = {
  activityType: string;
  busy: boolean;
  calories: string;
  canSyncMock: boolean;
  distance: string;
  distanceUnit: string;
  durationMinutes: string;
  mode: ManualHealthMode;
  notes: string;
  providerId: string;
  recordedAt: string;
  sampleProviderOptions: HealthProvider[];
  unit: string;
  updateProfileMetric: boolean;
  value: string;
  onActivityTypeChange: (value: string) => void;
  onApplyPreset: (preset: HealthPreset) => void;
  onCaloriesChange: (value: string) => void;
  onDistanceChange: (value: string) => void;
  onDistanceUnitChange: (value: string) => void;
  onDurationMinutesChange: (value: string) => void;
  onModeChange: (mode: ManualHealthMode) => void;
  onNotesChange: (value: string) => void;
  onProviderIdChange: (value: string) => void;
  onRecordedAtChange: (value: string) => void;
  onStepsChange: (value: string) => void;
  onSubmit: FormEventHandler<HTMLFormElement>;
  onSyncMock: () => void;
  onUnitChange: (value: string) => void;
  onUpdateProfileMetricChange: (value: boolean) => void;
  onValueChange: (value: string) => void;
  steps: string;
};

export function HealthManualLogPanel({
  activityType,
  busy,
  calories,
  canSyncMock,
  distance,
  distanceUnit,
  durationMinutes,
  mode,
  notes,
  providerId,
  recordedAt,
  sampleProviderOptions,
  steps,
  unit,
  updateProfileMetric,
  value,
  onActivityTypeChange,
  onApplyPreset,
  onCaloriesChange,
  onDistanceChange,
  onDistanceUnitChange,
  onDurationMinutesChange,
  onModeChange,
  onNotesChange,
  onProviderIdChange,
  onRecordedAtChange,
  onStepsChange,
  onSubmit,
  onSyncMock,
  onUnitChange,
  onUpdateProfileMetricChange,
  onValueChange
}: HealthManualLogPanelProps) {
  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Log health data</h2>
        {canSyncMock ? (
          <button className="text-button inline" disabled={busy} onClick={onSyncMock} type="button">
            Sync demo data
          </button>
        ) : (
          <Activity size={20} />
        )}
      </div>
      <div className="amount-shortcuts health-presets" aria-label="Health logging presets">
        <button type="button" onClick={() => onApplyPreset("walk")}>
          30 min walk
        </button>
        <button type="button" onClick={() => onApplyPreset("strength")}>
          Strength
        </button>
        <button type="button" onClick={() => onApplyPreset("weight")}>
          Weigh-in
        </button>
        <button type="button" onClick={() => onApplyPreset("sleep")}>
          Sleep
        </button>
      </div>
      <form className="form-grid" onSubmit={onSubmit}>
        <div className="number-grid">
          <label>
            Entry
            <select value={mode} onChange={(event) => onModeChange(event.target.value as ManualHealthMode)}>
              <option value="walk">Walk</option>
              <option value="workout">Workout</option>
              <option value="steps">Steps</option>
              <option value="calories_burned">Calories burned</option>
              <option value="sleep_minutes">Sleep minutes</option>
              <option value="weight">Weight</option>
              <option value="body_fat_percent">Body fat</option>
            </select>
          </label>
          <label>
            Provider
            <select value={providerId} onChange={(event) => onProviderIdChange(event.target.value)}>
              <option value="manual">Manual</option>
              {sampleProviderOptions.map((provider) => (
                <option key={provider.id} value={provider.id}>
                  {provider.display_name}
                </option>
              ))}
            </select>
          </label>
          <label>
            When
            <input type="datetime-local" value={recordedAt} onChange={(event) => onRecordedAtChange(event.target.value)} />
          </label>
          {mode === "walk" || mode === "workout" ? (
            <>
              <label>
                Activity
                <select value={activityType} onChange={(event) => onActivityTypeChange(event.target.value)}>
                  {activityOptions.map((activity) => (
                    <option key={activity.value} value={activity.value}>
                      {activity.label}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Minutes
                <input value={durationMinutes} onChange={(event) => onDurationMinutesChange(event.target.value)} type="number" min="0" step="1" required />
              </label>
              <label>
                Steps
                <input value={steps} onChange={(event) => onStepsChange(event.target.value)} type="number" min="0" step="1" />
              </label>
              <label>
                Calories
                <input value={calories} onChange={(event) => onCaloriesChange(event.target.value)} type="number" min="0" step="1" />
              </label>
              <label>
                Distance
                <input value={distance} onChange={(event) => onDistanceChange(event.target.value)} type="number" min="0" step="0.01" />
              </label>
              <label>
                Distance unit
                <select value={distanceUnit} onChange={(event) => onDistanceUnitChange(event.target.value)}>
                  <option value="km">km</option>
                  <option value="mi">mi</option>
                  <option value="m">m</option>
                </select>
              </label>
            </>
          ) : (
            <label>
              Value
              <input value={value} onChange={(event) => onValueChange(event.target.value)} type="number" min="0" step="0.1" required />
            </label>
          )}
          <label>
            Unit
            <input value={unit} onChange={(event) => onUnitChange(event.target.value)} disabled={mode === "walk" || mode === "workout"} />
          </label>
          <label>
            Notes
            <input value={notes} onChange={(event) => onNotesChange(event.target.value)} />
          </label>
          {isProfileMetricKind(mode) ? (
            <label className="checkbox-row">
              <input
                checked={updateProfileMetric}
                onChange={(event) => onUpdateProfileMetricChange(event.target.checked)}
                type="checkbox"
              />
              Update profile {mode === "weight" ? "weight" : "body fat"}
            </label>
          ) : null}
        </div>
        <button className="primary-button" disabled={busy || !canSubmitManual(mode, durationMinutes, value)} type="submit">
          <Plus size={18} />
          Save health entry
        </button>
      </form>
    </section>
  );
}
