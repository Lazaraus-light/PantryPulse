import { Activity, Plus } from "lucide-react";
import { useState } from "react";
import type { FormEvent } from "react";
import { MetricCard } from "../../components/ui";
import { api } from "../../services/api";
import type { DailyHealthResponse, Goal, HealthProvider, HealthSample, User } from "../../types";
import { defaultUnitForKind, formatTime, round } from "../../utils/format";
import { groupHealthEntries, type HealthActivityEntry, type HealthEntry, type StandaloneHealthEntry } from "../../utils/healthEntries";
import { HealthTrendsPanel } from "./HealthTrendsPanel";

type ManualHealthMode = "walk" | "workout" | "steps" | "calories_burned" | "sleep_minutes" | "weight" | "body_fat_percent";

const activityOptions = [
  { value: "walking", label: "Walk" },
  { value: "running", label: "Run" },
  { value: "cycling", label: "Cycling" },
  { value: "traditional_strength_training", label: "Strength" },
  { value: "functional_strength_training", label: "Functional strength" },
  { value: "high_intensity_interval_training", label: "HIIT" },
  { value: "swimming", label: "Swimming" },
  { value: "yoga", label: "Yoga" },
  { value: "other", label: "Other workout" }
];

export function HealthView({
  token,
  goal,
  healthDaily,
  isAdmin,
  providers,
  onChanged,
  onUserSaved,
  onError,
  user
}: {
  token: string;
  goal: Goal;
  healthDaily: DailyHealthResponse;
  isAdmin: boolean;
  providers: HealthProvider[];
  onChanged: (message: string) => Promise<void>;
  onUserSaved: (user: User) => void;
  onError: (error: unknown) => void;
  user: User;
}) {
  const [mode, setMode] = useState<ManualHealthMode>("walk");
  const [activityType, setActivityType] = useState("walking");
  const [recordedAt, setRecordedAt] = useState(() => localDateTimeInputValue());
  const [durationMinutes, setDurationMinutes] = useState("");
  const [steps, setSteps] = useState("");
  const [calories, setCalories] = useState("");
  const [distance, setDistance] = useState("");
  const [distanceUnit, setDistanceUnit] = useState("km");
  const [notes, setNotes] = useState("");
  const [value, setValue] = useState("");
  const [unit, setUnit] = useState("min");
  const [providerId, setProviderId] = useState("manual");
  const [updateProfileMetric, setUpdateProfileMetric] = useState(false);
  const [profileSampleBusyId, setProfileSampleBusyId] = useState("");
  const [busy, setBusy] = useState(false);
  const sampleProviderOptions = isAdmin ? providers : providers.filter((provider) => provider.id !== "mock");
  const connectionProviders = providers.filter((provider) => provider.id !== "mock");
  const canSyncMock = isAdmin && providers.some((provider) => provider.id === "mock" && provider.supports_sync);
  const healthEntries = groupHealthEntries(healthDaily.samples);

  async function syncMock() {
    setBusy(true);
    try {
      const result = await api.syncHealthProvider(token, "mock");
      await onChanged(`Mock sync added ${result.inserted} samples.`);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const samples = samplePayloads({
        activityType,
        calories,
        distance,
        distanceUnit,
        durationMinutes,
        mode,
        notes,
        providerId,
        recordedAt,
        steps,
        unit,
        value
      });
      for (const sample of samples) {
        await api.createHealthSample(token, sample);
      }
      if (updateProfileMetric && isProfileMetricKind(mode)) {
        const updated = await updateUserProfileMetric(mode, Number(value), unit);
        onUserSaved(updated);
      }
      clearManualValues();
      const profileText = updateProfileMetric && isProfileMetricKind(mode) ? " Profile updated." : "";
      await onChanged(`${samples.length > 1 ? "Health samples saved." : "Health sample saved."}${profileText}`);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="view-stack">
      <div className="macro-grid">
        <MetricCard label="Steps" value={healthDaily.totals.steps} unit="steps" />
        <MetricCard label="Burned" value={healthDaily.totals.calories_burned} unit="kcal" />
        <MetricCard label="Workout" value={healthDaily.totals.workout_minutes} unit="min" />
        <MetricCard label="Sleep" value={healthDaily.totals.sleep_minutes} unit="min" />
      </div>

      <HealthTrendsPanel
        goal={goal}
        refreshKey={`${healthDaily.date}-${healthDaily.samples.length}`}
        token={token}
        user={user}
        onError={onError}
      />

      <section className="panel">
        <div className="section-heading">
          <h2>Connections</h2>
          <span>{connectionProviders.length} providers</span>
        </div>
        <div className="provider-grid">
          {connectionProviders.map((provider) => {
            const connected = provider.status === "connected" || Boolean(provider.last_synced_at);
            return (
              <article className="provider-row" key={provider.id}>
                <div>
                  <strong>{provider.display_name}</strong>
                  <span>{provider.display_name} is {connected ? "connected" : "not connected"}.</span>
                </div>
              </article>
            );
          })}
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Log health data</h2>
          {canSyncMock ? (
            <button className="text-button inline" disabled={busy} onClick={syncMock} type="button">
              Sync demo data
            </button>
          ) : (
            <Activity size={20} />
          )}
        </div>
        <div className="amount-shortcuts health-presets" aria-label="Health logging presets">
          <button type="button" onClick={() => applyHealthPreset("walk")}>
            30 min walk
          </button>
          <button type="button" onClick={() => applyHealthPreset("strength")}>
            Strength
          </button>
          <button type="button" onClick={() => applyHealthPreset("weight")}>
            Weigh-in
          </button>
          <button type="button" onClick={() => applyHealthPreset("sleep")}>
            Sleep
          </button>
        </div>
        <form className="form-grid" onSubmit={submit}>
          <div className="number-grid">
            <label>
              Entry
              <select value={mode} onChange={(event) => {
                const nextMode = event.target.value as ManualHealthMode;
                setMode(nextMode);
                setUnit(defaultUnitForManualMode(nextMode));
                if (nextMode === "walk") {
                  setActivityType("walking");
                }
                if (!isProfileMetricKind(nextMode)) {
                  setUpdateProfileMetric(false);
                }
              }}>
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
              <select value={providerId} onChange={(event) => setProviderId(event.target.value)}>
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
              <input type="datetime-local" value={recordedAt} onChange={(event) => setRecordedAt(event.target.value)} />
            </label>
            {mode === "walk" || mode === "workout" ? (
              <>
                <label>
                  Activity
                  <select value={activityType} onChange={(event) => setActivityType(event.target.value)}>
                    {activityOptions.map((activity) => (
                      <option key={activity.value} value={activity.value}>
                        {activity.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Minutes
                  <input value={durationMinutes} onChange={(event) => setDurationMinutes(event.target.value)} type="number" min="0" step="1" required />
                </label>
                <label>
                  Steps
                  <input value={steps} onChange={(event) => setSteps(event.target.value)} type="number" min="0" step="1" />
                </label>
                <label>
                  Calories
                  <input value={calories} onChange={(event) => setCalories(event.target.value)} type="number" min="0" step="1" />
                </label>
                <label>
                  Distance
                  <input value={distance} onChange={(event) => setDistance(event.target.value)} type="number" min="0" step="0.01" />
                </label>
                <label>
                  Distance unit
                  <select value={distanceUnit} onChange={(event) => setDistanceUnit(event.target.value)}>
                    <option value="km">km</option>
                    <option value="mi">mi</option>
                    <option value="m">m</option>
                  </select>
                </label>
              </>
            ) : (
              <label>
                Value
                <input value={value} onChange={(event) => setValue(event.target.value)} type="number" min="0" step="0.1" required />
              </label>
            )}
            <label>
              Unit
              <input value={unit} onChange={(event) => setUnit(event.target.value)} disabled={mode === "walk" || mode === "workout"} />
            </label>
            <label>
              Notes
              <input value={notes} onChange={(event) => setNotes(event.target.value)} />
            </label>
            {isProfileMetricKind(mode) ? (
              <label className="checkbox-row">
                <input
                  checked={updateProfileMetric}
                  onChange={(event) => setUpdateProfileMetric(event.target.checked)}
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

      <section className="panel">
        <div className="section-heading">
          <h2>Health entries</h2>
          <span>{healthDaily.date}</span>
        </div>
        <div className="meal-list">
          {healthEntries.length === 0 ? (
            <p className="empty-state">No health entries for today.</p>
          ) : (
            healthEntries.map((entry) => (
              <HealthEntryRow
                busy={busy}
                entry={entry}
                key={entry.id}
                onUseProfileMetric={useSampleAsProfileMetric}
                profileSampleBusyId={profileSampleBusyId}
              />
            ))
          )}
        </div>
      </section>
    </section>
  );

  function clearManualValues() {
    setRecordedAt(localDateTimeInputValue());
    setDurationMinutes("");
    setSteps("");
    setCalories("");
    setDistance("");
    setNotes("");
    setValue("");
    setUpdateProfileMetric(false);
  }

  function applyHealthPreset(preset: "walk" | "strength" | "weight" | "sleep") {
    setRecordedAt(localDateTimeInputValue());
    setSteps("");
    setCalories("");
    setDistance("");
    setNotes("");
    setUpdateProfileMetric(false);
    if (preset === "walk") {
      setMode("walk");
      setActivityType("walking");
      setDurationMinutes("30");
      setUnit("min");
      setValue("");
      return;
    }
    if (preset === "strength") {
      setMode("workout");
      setActivityType("traditional_strength_training");
      setDurationMinutes("45");
      setUnit("min");
      setValue("");
      return;
    }
    if (preset === "weight") {
      setMode("weight");
      setDurationMinutes("");
      setUnit("kg");
      setValue(user.weight_kg ? String(user.weight_kg) : "");
      setUpdateProfileMetric(true);
      return;
    }
    setMode("sleep_minutes");
    setDurationMinutes("");
    setUnit("min");
    setValue("480");
  }

  async function useSampleAsProfileMetric(sample: HealthSample) {
    setProfileSampleBusyId(sample.id);
    try {
      const updated = await updateUserProfileMetric(sample.kind, sample.value, sample.unit);
      onUserSaved(updated);
      await onChanged(`${sample.kind === "weight" ? "Weight" : "Body fat"} profile metric updated.`);
    } catch (error) {
      onError(error);
    } finally {
      setProfileSampleBusyId("");
    }
  }

  function updateUserProfileMetric(kind: string, sampleValue: number, sampleUnit: string) {
    return api.updateProfile(token, {
      display_name: user.display_name,
      weight_kg: kind === "weight" ? normalizedWeightKg(sampleValue, sampleUnit) : user.weight_kg ?? null,
      height_cm: user.height_cm ?? null,
      body_fat_percent: kind === "body_fat_percent" ? sampleValue : user.body_fat_percent ?? null,
      birth_year: user.birth_year ?? null,
      sex_for_bmr: user.sex_for_bmr ?? null
    });
  }
}

function normalizedWeightKg(value: number, unit: string) {
  const normalizedUnit = unit.trim().toLowerCase();
  if (normalizedUnit === "lb" || normalizedUnit === "lbs") {
    return Math.round(value * 0.453592 * 10) / 10;
  }
  return value;
}

function isProfileMetricKind(kind: string) {
  return kind === "weight" || kind === "body_fat_percent";
}

function samplePayloads({
  activityType,
  calories,
  distance,
  distanceUnit,
  durationMinutes,
  mode,
  notes,
  providerId,
  recordedAt,
  steps,
  unit,
  value
}: {
  activityType: string;
  calories: string;
  distance: string;
  distanceUnit: string;
  durationMinutes: string;
  mode: ManualHealthMode;
  notes: string;
  providerId: string;
  recordedAt: string;
  steps: string;
  unit: string;
  value: string;
}) {
  const recorded_at = recordedAt ? new Date(recordedAt).toISOString() : undefined;
  if (mode === "walk" || mode === "workout") {
    const activityGroupId = createActivityGroupId();
    const metadata = healthMetadata(activityType, distance, distanceUnit, notes, activityGroupId);
    const samples: Array<Record<string, unknown>> = [
      {
        provider_id: providerId,
        kind: "workout_minutes",
        value: Number(durationMinutes),
        unit: "min",
        recorded_at,
        metadata
      }
    ];
    if (Number(steps) > 0) {
      samples.push({
        provider_id: providerId,
        kind: "steps",
        value: Number(steps),
        unit: "count",
        recorded_at,
        metadata
      });
    }
    if (Number(calories) > 0) {
      samples.push({
        provider_id: providerId,
        kind: "calories_burned",
        value: Number(calories),
        unit: "kcal",
        recorded_at,
        metadata
      });
    }
    return samples;
  }

  return [{
    provider_id: providerId,
    kind: mode,
    value: Number(value),
    unit,
    recorded_at,
    metadata: notes.trim() ? { notes: notes.trim() } : {}
  }];
}

function healthMetadata(activityType: string, distance: string, distanceUnit: string, notes: string, activityGroupId: string) {
  return {
    activity_group_id: activityGroupId,
    activity_type: activityType,
    activity_label: activityLabel(activityType),
    ...(Number(distance) > 0 ? { distance, distance_unit: distanceUnit } : {}),
    ...(notes.trim() ? { notes: notes.trim() } : {})
  };
}

function createActivityGroupId() {
  return typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

function defaultUnitForManualMode(mode: ManualHealthMode) {
  if (mode === "walk" || mode === "workout") {
    return "min";
  }
  return defaultUnitForKind(mode);
}

function canSubmitManual(mode: ManualHealthMode, durationMinutes: string, value: string) {
  if (mode === "walk" || mode === "workout") {
    return Number(durationMinutes) > 0;
  }
  return Number(value) > 0;
}

function localDateTimeInputValue(date = new Date()) {
  const offsetMs = date.getTimezoneOffset() * 60_000;
  return new Date(date.getTime() - offsetMs).toISOString().slice(0, 16);
}

function activityLabel(activityType: string) {
  return activityOptions.find((activity) => activity.value === activityType)?.label ?? "Workout";
}

function sampleLabel(kind: string, metadata: Record<string, string>) {
  if (kind === "workout_minutes" && metadata?.activity_label) {
    return metadata.activity_label;
  }
  return kind.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function HealthEntryRow({
  busy,
  entry,
  onUseProfileMetric,
  profileSampleBusyId
}: {
  busy: boolean;
  entry: HealthEntry;
  onUseProfileMetric: (sample: HealthSample) => Promise<void>;
  profileSampleBusyId: string;
}) {
  if (entry.type === "activity") {
    return <ActivityEntryRow entry={entry} />;
  }
  return (
    <SampleEntryRow
      busy={busy}
      entry={entry}
      onUseProfileMetric={onUseProfileMetric}
      profileSampleBusyId={profileSampleBusyId}
    />
  );
}

function ActivityEntryRow({ entry }: { entry: HealthActivityEntry }) {
  return (
    <article className="meal-row health-entry-row">
      <div>
        <strong>{entry.label}</strong>
        <span>{entry.provider_id} · {formatTime(entry.recorded_at)}{entry.notes ? ` · ${entry.notes}` : ""}</span>
      </div>
      <div className="meal-macros health-entry-metrics">
        {entry.minutes ? <strong>{round(entry.minutes.value)} min</strong> : null}
        {entry.steps ? <span>{round(entry.steps.value)} steps</span> : null}
        {entry.calories ? <span>{round(entry.calories.value)} kcal</span> : null}
        {entry.distance ? <span>{entry.distance} {entry.distance_unit}</span> : null}
      </div>
    </article>
  );
}

function SampleEntryRow({
  busy,
  entry,
  onUseProfileMetric,
  profileSampleBusyId
}: {
  busy: boolean;
  entry: StandaloneHealthEntry;
  onUseProfileMetric: (sample: HealthSample) => Promise<void>;
  profileSampleBusyId: string;
}) {
  const sample = entry.sample;
  return (
    <article className="meal-row health-entry-row">
      <div>
        <strong>{sampleLabel(sample.kind, sample.metadata)}</strong>
        <span>{sample.provider_id} · {formatTime(sample.recorded_at)}{sample.metadata?.notes ? ` · ${sample.metadata.notes}` : ""}</span>
      </div>
      <div className="meal-macros">
        <strong>{round(sample.value)} {sample.unit}</strong>
        {sample.metadata?.distance ? <span>{sample.metadata.distance} {sample.metadata.distance_unit}</span> : null}
      </div>
      {isProfileMetricKind(sample.kind) ? (
        <button
          className="secondary-button compact-button"
          disabled={busy || profileSampleBusyId === sample.id}
          onClick={() => void onUseProfileMetric(sample)}
          type="button"
        >
          Use in profile
        </button>
      ) : null}
    </article>
  );
}
