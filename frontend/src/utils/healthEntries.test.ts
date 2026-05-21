import { describe, expect, it } from "vitest";
import type { HealthSample } from "../types";
import { groupHealthEntries, standaloneEntries, workoutEntries } from "./healthEntries";

describe("groupHealthEntries", () => {
  it("groups activity minutes, steps, and calories into one entry", () => {
    const entries = groupHealthEntries([
      sample({ id: "steps-1", kind: "steps", value: 3000 }),
      sample({ id: "workout-1", kind: "workout_minutes", value: 35 }),
      sample({ id: "calories-1", kind: "calories_burned", value: 250 }),
      sample({ id: "weight-1", kind: "weight", value: 82, metadata: {} })
    ]);

    const activities = workoutEntries(entries);
    expect(activities).toHaveLength(1);
    expect(activities[0].label).toBe("Walk");
    expect(activities[0].minutes?.value).toBe(35);
    expect(activities[0].steps?.value).toBe(3000);
    expect(activities[0].calories?.value).toBe(250);
    expect(standaloneEntries(entries)).toHaveLength(1);
  });
});

function sample(overrides: Partial<HealthSample>): HealthSample {
  return {
    id: "sample-1",
    provider_id: "manual",
    kind: "workout_minutes",
    value: 1,
    unit: "min",
    recorded_at: "2026-05-21T10:00:00Z",
    metadata: {
      activity_group_id: "activity-1",
      activity_label: "Walk",
      activity_type: "walking"
    },
    created_at: "2026-05-21T10:00:00Z",
    ...overrides
  };
}

