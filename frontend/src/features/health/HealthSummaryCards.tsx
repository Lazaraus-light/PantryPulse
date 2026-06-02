import { MetricCard } from "../../components/ui";
import type { DailyHealthResponse } from "../../types";

type HealthSummaryTotals = DailyHealthResponse["totals"];

export function HealthSummaryCards({ totals }: { totals: HealthSummaryTotals }) {
  return (
    <div className="macro-grid">
      <MetricCard label="Steps" value={totals.steps} unit="steps" />
      <MetricCard label="Burned" value={totals.calories_burned} unit="kcal" />
      <MetricCard label="Workout" value={totals.workout_minutes} unit="min" />
      <MetricCard label="Sleep" value={totals.sleep_minutes} unit="min" />
    </div>
  );
}
