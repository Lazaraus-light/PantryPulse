import { defaultUnitForKind } from "../../utils/format";

export type ManualHealthMode = "walk" | "workout" | "steps" | "calories_burned" | "sleep_minutes" | "weight" | "body_fat_percent";
export type HealthPreset = "walk" | "strength" | "weight" | "sleep";

export const activityOptions = [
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

export function normalizedWeightKg(value: number, unit: string) {
  const normalizedUnit = unit.trim().toLowerCase();
  if (normalizedUnit === "lb" || normalizedUnit === "lbs") {
    return Math.round(value * 0.453592 * 10) / 10;
  }
  return value;
}

export function isProfileMetricKind(kind: string) {
  return kind === "weight" || kind === "body_fat_percent";
}

export function samplePayloads({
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
}): Array<Record<string, unknown>> {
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

export function defaultUnitForManualMode(mode: ManualHealthMode) {
  if (mode === "walk" || mode === "workout") {
    return "min";
  }
  return defaultUnitForKind(mode);
}

export function canSubmitManual(mode: ManualHealthMode, durationMinutes: string, value: string) {
  if (mode === "walk" || mode === "workout") {
    return Number(durationMinutes) > 0;
  }
  return Number(value) > 0;
}

export function localDateTimeInputValue(date = new Date()) {
  const offsetMs = date.getTimezoneOffset() * 60_000;
  return new Date(date.getTime() - offsetMs).toISOString().slice(0, 16);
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

function activityLabel(activityType: string) {
  return activityOptions.find((activity) => activity.value === activityType)?.label ?? "Workout";
}
