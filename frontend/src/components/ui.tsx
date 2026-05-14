import { Activity } from "lucide-react";
import type { CSSProperties, ReactNode } from "react";

export function MetricCard({
  label,
  value,
  unit
}: {
  label: string;
  value: number;
  unit: string;
}) {
  return (
    <article className="macro-card metric-card">
      <Activity size={22} />
      <h2>{label}</h2>
      <p>{round(value)} {unit}</p>
    </article>
  );
}

export function MacroRing({
  detail,
  label,
  percent,
  target,
  unit,
  value
}: {
  detail?: string;
  label: string;
  percent: number;
  target?: number;
  unit?: string;
  value?: number;
}) {
  return (
    <article className="macro-card">
      <div className="ring" style={{ "--progress": `${Math.min(percent, 100)}%` } as CSSProperties}>
        <span>{Math.round(percent)}%</span>
      </div>
      <h2>{label}</h2>
      <p>{detail ?? `${round(value ?? 0)} / ${round(target ?? 0)} ${unit ?? ""}`}</p>
    </article>
  );
}

export function NavButton({
  active,
  emphasized = false,
  icon,
  label,
  onClick
}: {
  active: boolean;
  emphasized?: boolean;
  icon: ReactNode;
  label: string;
  onClick: () => void;
}) {
  return (
    <button className={`${active ? "active" : ""} ${emphasized ? "nav-add" : ""}`.trim()} onClick={onClick} type="button">
      {icon}
      <span>{label}</span>
    </button>
  );
}

export function StatusPill({
  label,
  tone,
  icon
}: {
  label: string;
  tone: "good" | "warn" | "neutral" | "accent";
  icon?: ReactNode;
}) {
  return (
    <span className={`status-pill ${tone}`}>
      {icon}
      {label}
    </span>
  );
}

export function NumberField({
  label,
  max,
  min = 0,
  step,
  value,
  onChange
}: {
  label: string;
  max?: number;
  min?: number;
  step?: number;
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <label>
      {label}
      <input
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        type="number"
        min={min}
        max={max}
        step={step}
      />
    </label>
  );
}

function round(value: number) {
  return Math.round(value);
}
