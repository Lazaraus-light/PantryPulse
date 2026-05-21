import type { HealthSample } from "../types";

const activityKinds = new Set(["workout_minutes", "steps", "calories_burned"]);

export type HealthActivityEntry = {
  type: "activity";
  id: string;
  provider_id: string;
  recorded_at: string;
  label: string;
  notes?: string;
  minutes?: HealthSample;
  steps?: HealthSample;
  calories?: HealthSample;
  distance?: string;
  distance_unit?: string;
  samples: HealthSample[];
};

export type StandaloneHealthEntry = {
  type: "sample";
  id: string;
  sample: HealthSample;
};

export type HealthEntry = HealthActivityEntry | StandaloneHealthEntry;

export function groupHealthEntries(samples: HealthSample[]): HealthEntry[] {
  const activityGroups = new Map<string, HealthSample[]>();
  const standalone: HealthSample[] = [];

  samples.forEach((sample) => {
    const groupKey = activityGroupKey(sample);
    if (groupKey) {
      activityGroups.set(groupKey, [...(activityGroups.get(groupKey) ?? []), sample]);
    } else {
      standalone.push(sample);
    }
  });

  const activityEntries = [...activityGroups.entries()].map(([groupKey, groupSamples]) =>
    activityEntryFromSamples(groupKey, groupSamples)
  );

  return [
    ...activityEntries,
    ...standalone.map((sample) => ({ type: "sample" as const, id: sample.id, sample }))
  ].sort((left, right) => entryRecordedAt(right).localeCompare(entryRecordedAt(left)));
}

export function workoutEntries(entries: HealthEntry[]) {
  return entries.filter((entry): entry is HealthActivityEntry => entry.type === "activity");
}

export function standaloneEntries(entries: HealthEntry[]) {
  return entries.filter((entry): entry is StandaloneHealthEntry => entry.type === "sample");
}

function activityGroupKey(sample: HealthSample) {
  if (!activityKinds.has(sample.kind) || !sample.metadata?.activity_type) {
    return "";
  }

  const explicitGroup = sample.metadata.activity_group_id?.trim();
  if (explicitGroup) {
    return `activity:${explicitGroup}`;
  }

  return [
    "activity",
    sample.provider_id,
    sample.recorded_at,
    sample.metadata.activity_type,
    sample.metadata.distance ?? "",
    sample.metadata.distance_unit ?? "",
    sample.metadata.notes ?? ""
  ].join(":");
}

function activityEntryFromSamples(groupKey: string, samples: HealthSample[]): HealthActivityEntry {
  const sorted = [...samples].sort((left, right) => left.recorded_at.localeCompare(right.recorded_at));
  const primary = sorted.find((sample) => sample.kind === "workout_minutes") ?? sorted[0];
  const minutes = sorted.find((sample) => sample.kind === "workout_minutes");
  const steps = sorted.find((sample) => sample.kind === "steps");
  const calories = sorted.find((sample) => sample.kind === "calories_burned");

  return {
    type: "activity",
    id: groupKey,
    provider_id: primary.provider_id,
    recorded_at: primary.recorded_at,
    label: primary.metadata.activity_label || labelActivity(primary.metadata.activity_type),
    notes: primary.metadata.notes,
    minutes,
    steps,
    calories,
    distance: primary.metadata.distance,
    distance_unit: primary.metadata.distance_unit,
    samples: sorted
  };
}

function entryRecordedAt(entry: HealthEntry) {
  return entry.type === "activity" ? entry.recorded_at : entry.sample.recorded_at;
}

function labelActivity(value?: string) {
  return value?.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase()) || "Workout";
}

