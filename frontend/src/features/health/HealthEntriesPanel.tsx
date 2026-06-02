import type { HealthSample } from "../../types";
import { formatTime, round } from "../../utils/format";
import { groupHealthEntries, type HealthActivityEntry, type HealthEntry, type StandaloneHealthEntry } from "../../utils/healthEntries";
import { isProfileMetricKind } from "./healthManual";

type HealthEntriesPanelProps = {
  busy: boolean;
  date: string;
  profileSampleBusyId: string;
  samples: HealthSample[];
  onUseProfileMetric: (sample: HealthSample) => Promise<void>;
};

export function HealthEntriesPanel({
  busy,
  date,
  profileSampleBusyId,
  samples,
  onUseProfileMetric
}: HealthEntriesPanelProps) {
  const healthEntries = groupHealthEntries(samples);

  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Health entries</h2>
        <span>{date}</span>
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
              onUseProfileMetric={onUseProfileMetric}
              profileSampleBusyId={profileSampleBusyId}
            />
          ))
        )}
      </div>
    </section>
  );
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
        <span>{entry.provider_id}{" \u00b7 "}{formatTime(entry.recorded_at)}{entry.notes ? ` \u00b7 ${entry.notes}` : ""}</span>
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
        <span>{sample.provider_id}{" \u00b7 "}{formatTime(sample.recorded_at)}{sample.metadata?.notes ? ` \u00b7 ${sample.metadata.notes}` : ""}</span>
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

function sampleLabel(kind: string, metadata: Record<string, string>) {
  if (kind === "workout_minutes" && metadata?.activity_label) {
    return metadata.activity_label;
  }
  return kind.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}
