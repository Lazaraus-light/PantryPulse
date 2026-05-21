import { ApiError } from "../services/api";

export const todayIso = () => localDateIso();

export function localDateIso(date = new Date()) {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function dateFromIsoDateTime(value: string) {
  return localDateIso(new Date(value));
}

export function loggedAtForDate(date: string) {
  return date === todayIso() ? new Date().toISOString() : `${date}T12:00:00Z`;
}

export function percent(value: number, target: number) {
  if (!target) {
    return 0;
  }
  return (value / target) * 100;
}

export function round(value: number) {
  return Math.round(value);
}

export function formatTime(value: string) {
  return new Intl.DateTimeFormat(undefined, {
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(value));
}

export function defaultUnitForKind(kind: string) {
  switch (kind) {
    case "steps":
      return "count";
    case "calories_burned":
      return "kcal";
    case "workout_minutes":
    case "sleep_minutes":
      return "min";
    case "weight":
      return "kg";
    case "body_fat_percent":
      return "%";
    default:
      return "";
  }
}

export function splitLines(value: string) {
  return value
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
}

export function messageFor(error: unknown) {
  if (error instanceof ApiError) {
    return error.message;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Something went wrong.";
}
