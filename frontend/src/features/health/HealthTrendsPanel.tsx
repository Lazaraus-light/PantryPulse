import { useEffect, useMemo, useState } from "react";
import { api } from "../../services/api";
import type { Goal, HealthTrendMetricSummary, HealthTrendPoint, HealthTrendsResponse, User } from "../../types";

type HealthTrendsPanelProps = {
  compact?: boolean;
  goal: Goal;
  refreshKey?: string | number;
  token: string;
  user: User;
  onError: (error: unknown) => void;
};

export function HealthTrendsPanel({
  compact = false,
  goal,
  refreshKey,
  token,
  user,
  onError
}: HealthTrendsPanelProps) {
  const [days, setDays] = useState(30);
  const [trend, setTrend] = useState<HealthTrendsResponse | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    void loadTrend();
  }, [token, days, refreshKey]);

  async function loadTrend() {
    setLoading(true);
    try {
      setTrend(await api.healthTrends(token, days));
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  const recentPoints = useMemo(
    () => trend?.points.filter(hasAnyTrendValue).slice(-6).reverse() ?? [],
    [trend]
  );
  const weightPoints = useMemo(
    () => (trend ? weightPointsWithProfileFallback(trend, user.weight_kg) : []),
    [trend, user.weight_kg]
  );
  const goalWeightChange = goal.goal_pace_kg_per_week ? goal.goal_pace_kg_per_week * (days / 7) : 0;

  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Body trends</h2>
        <select value={days} onChange={(event) => setDays(Number(event.target.value))} aria-label="Trend range">
          <option value={7}>7 days</option>
          <option value={30}>30 days</option>
          <option value={90}>90 days</option>
        </select>
      </div>
      {loading && !trend ? (
        <p className="empty-state">Loading trends.</p>
      ) : trend ? (
        <>
          <div className="trend-grid">
            <TrendMetric
              label="Weight"
              unit="kg"
              summary={trend.weight}
              fallbackLabel="Profile"
              fallbackValue={user.weight_kg}
              goalChange={goalWeightChange}
            />
            <TrendMetric
              label="Body fat"
              unit="%"
              summary={trend.body_fat}
              fallbackLabel="Profile"
              fallbackValue={user.body_fat_percent}
            />
          </div>
          <WeightGoalChart goal={goal} points={weightPoints} />
          {!compact ? (
            <div className="trend-list">
              {recentPoints.length === 0 ? (
                <p className="empty-state">No weight or body fat samples in this range.</p>
              ) : (
                recentPoints.map((point) => <TrendPointRow key={point.date} point={point} />)
              )}
            </div>
          ) : null}
        </>
      ) : (
        <p className="empty-state">No trend data loaded.</p>
      )}
    </section>
  );
}

type WeightTrendPoint = HealthTrendPoint & {
  latest_weight_kg: number;
  source?: "health" | "profile";
};

type WeightChartPoint = {
  date: string;
  x: number;
  y: number;
  targetY: number;
  weight: number;
  target: number;
  source?: "health" | "profile";
};

function WeightGoalChart({ goal, points }: { goal: Goal; points: WeightTrendPoint[] }) {
  const pace = goal.goal_pace_kg_per_week ?? 0;
  const chart = buildWeightChart(points, pace);
  const status = weightGoalStatus(chart.points, pace);
  const weightPath = chart.points.map((point) => `${point.x},${point.y}`).join(" ");
  const targetPath = chart.points.map((point) => `${point.x},${point.targetY}`).join(" ");

  return (
    <article className="weight-goal-chart" aria-label="Weight goal progress">
      <div className="weight-goal-chart-heading">
        <div>
          <span>Weight path</span>
          <strong>{status}</strong>
        </div>
        <small>{goalPaceLabel(pace)}</small>
      </div>
      {chart.points.length === 0 ? (
        <p className="empty-state">Log weight entries to show goal progress.</p>
      ) : (
        <>
          <svg viewBox="0 0 340 170" role="img" aria-label="Weight trend compared with goal pace">
            <line className="chart-grid-line" x1="34" x2="328" y1={chart.zeroY} y2={chart.zeroY} />
            {chart.points.length > 1 ? (
              <>
                <polyline className="chart-goal-line" points={targetPath} />
                <polyline className="chart-actual-line" points={weightPath} />
              </>
            ) : null}
            {chart.points.map((point) => (
              <circle className="chart-point" cx={point.x} cy={point.y} key={point.date} r="4" />
            ))}
            <text x="34" y="162">{formatTrendDate(chart.firstDate)}</text>
            <text x="328" y="162" textAnchor="end">{formatTrendDate(chart.lastDate)}</text>
            <text x="8" y={chart.minLabelY}>{formatOptional(chart.maxWeight, "kg")}</text>
            <text x="8" y={chart.maxLabelY}>{formatOptional(chart.minWeight, "kg")}</text>
          </svg>
          <div className="chart-legend">
            <span><i className="legend-actual" />Actual</span>
            <span><i className="legend-goal" />Goal pace</span>
          </div>
        </>
      )}
    </article>
  );
}

function TrendMetric({
  fallbackLabel,
  fallbackValue,
  goalChange,
  label,
  summary,
  unit
}: {
  fallbackLabel?: string;
  fallbackValue?: number | null;
  goalChange?: number;
  label: string;
  summary: HealthTrendMetricSummary;
  unit: string;
}) {
  const change = summary.change;
  const hasChange = typeof change === "number" && Number.isFinite(change);
  const hasHealthValue = typeof summary.latest === "number" && Number.isFinite(summary.latest);
  const currentValue = hasHealthValue ? summary.latest : fallbackValue;
  return (
    <article className="trend-card">
      <span>{label}</span>
      <strong>{formatOptional(currentValue, unit)}</strong>
      <small>{hasHealthValue ? "Current from health data" : `${fallbackLabel ?? "Fallback"} ${formatOptional(fallbackValue, unit)}`}</small>
      <small>{hasChange ? `${formatSigned(change, unit)} in range` : "No range change"}</small>
      {typeof goalChange === "number" && goalChange !== 0 ? (
        <small>Goal pace {formatSigned(goalChange, unit)}</small>
      ) : null}
    </article>
  );
}

function TrendPointRow({ point }: { point: HealthTrendPoint }) {
  return (
    <article className="trend-row">
      <strong>{formatTrendDate(point.date)}</strong>
      <span>{formatOptional(point.latest_weight_kg, "kg")}</span>
      <span>{formatOptional(point.latest_body_fat_percent, "%")}</span>
    </article>
  );
}

function hasAnyTrendValue(point: HealthTrendPoint) {
  return point.latest_weight_kg != null || point.latest_body_fat_percent != null;
}

function hasWeightValue(point: HealthTrendPoint): point is WeightTrendPoint {
  return typeof point.latest_weight_kg === "number" && Number.isFinite(point.latest_weight_kg);
}

function weightPointsWithProfileFallback(trend: HealthTrendsResponse, profileWeight?: number | null): WeightTrendPoint[] {
  const points = trend.points
    .filter(hasWeightValue)
    .map((point) => ({ ...point, source: "health" as const }))
    .sort((left, right) => left.date.localeCompare(right.date));
  if (typeof profileWeight !== "number" || !Number.isFinite(profileWeight) || profileWeight <= 0) {
    return points;
  }

  const hasCurrentHealthWeight = points.some((point) => point.date === trend.end_date);
  if (hasCurrentHealthWeight) {
    return points;
  }

  return [
    ...points,
    {
      date: trend.end_date,
      latest_weight_kg: profileWeight,
      latest_weight_recorded_at: null,
      latest_body_fat_percent: null,
      latest_body_fat_recorded_at: null,
      source: "profile" as const
    }
  ].sort((left, right) => left.date.localeCompare(right.date));
}

function buildWeightChart(points: WeightTrendPoint[], pace: number) {
  const width = 340;
  const height = 170;
  const left = 34;
  const right = 12;
  const top = 14;
  const bottom = 28;
  if (points.length === 0) {
    return {
      firstDate: "",
      lastDate: "",
      maxLabelY: height - bottom,
      minLabelY: top + 10,
      maxWeight: null,
      minWeight: null,
      points: [] as WeightChartPoint[],
      zeroY: height - bottom
    };
  }

  const first = points[0];
  const last = points[points.length - 1];
  const daySpan = Math.max(1, daysBetween(first.date, last.date));
  const weightedPoints = points.map((point) => {
    const elapsedDays = daysBetween(first.date, point.date);
    return {
      date: point.date,
      weight: point.latest_weight_kg,
      target: first.latest_weight_kg + pace * (elapsedDays / 7),
      source: point.source
    };
  });
  const values = weightedPoints.flatMap((point) => [point.weight, point.target]);
  const minRaw = Math.min(...values);
  const maxRaw = Math.max(...values);
  const spread = Math.max(0.8, maxRaw - minRaw);
  const minWeight = roundOne(minRaw - spread * 0.2);
  const maxWeight = roundOne(maxRaw + spread * 0.2);
  const weightSpan = Math.max(1, maxWeight - minWeight);
  const plotWidth = width - left - right;
  const plotHeight = height - top - bottom;
  const yFor = (value: number) => top + ((maxWeight - value) / weightSpan) * plotHeight;

  return {
    firstDate: first.date,
    lastDate: last.date,
    maxLabelY: height - bottom,
    minLabelY: top + 10,
    maxWeight,
    minWeight,
    points: weightedPoints.map((point) => {
      const elapsedDays = daysBetween(first.date, point.date);
      const x = points.length === 1 ? left + plotWidth / 2 : left + (elapsedDays / daySpan) * plotWidth;
      return {
        ...point,
        x: roundOne(x),
        y: roundOne(yFor(point.weight)),
        targetY: roundOne(yFor(point.target))
      };
    }),
    zeroY: roundOne(yFor(first.latest_weight_kg))
  };
}

function weightGoalStatus(points: WeightChartPoint[], pace: number) {
  if (points.length < 2) {
    if (points.length === 0) {
      return "No weight trend yet";
    }
    return points[0].source === "profile" ? "Profile weight only" : "Log another weight entry";
  }

  const first = points[0];
  const last = points[points.length - 1];
  const actualChange = last.weight - first.weight;
  const expectedChange = last.target - first.target;

  if (Math.abs(pace) < 0.01) {
    return Math.abs(actualChange) <= 0.5 ? "Stable near maintenance" : `Changed ${formatSigned(actualChange, "kg")}`;
  }

  const movingTowardGoal = pace < 0 ? actualChange < 0 : actualChange > 0;
  const tolerance = Math.max(0.2, Math.abs(expectedChange) * 0.4);
  if (movingTowardGoal && Math.abs(actualChange - expectedChange) <= tolerance) {
    return "On goal pace";
  }
  if (movingTowardGoal) {
    return "Moving toward goal";
  }
  return "Not moving toward goal";
}

function goalPaceLabel(pace: number) {
  if (Math.abs(pace) < 0.01) {
    return "Maintenance";
  }
  return `${pace > 0 ? "Gain" : "Loss"} ${Math.abs(pace)} kg/week`;
}

function daysBetween(start: string, end: string) {
  const startDate = new Date(`${start}T12:00:00`);
  const endDate = new Date(`${end}T12:00:00`);
  return Math.max(0, Math.round((endDate.getTime() - startDate.getTime()) / 86_400_000));
}

function formatOptional(value: number | null | undefined, unit: string) {
  return value == null ? "Not set" : `${roundOne(value)} ${unit}`;
}

function formatSigned(value: number, unit: string) {
  const rounded = roundOne(value);
  return `${rounded > 0 ? "+" : ""}${rounded} ${unit}`;
}

function roundOne(value: number) {
  return Math.round(value * 10) / 10;
}

function formatTrendDate(date: string) {
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric"
  }).format(new Date(`${date}T12:00:00`));
}
