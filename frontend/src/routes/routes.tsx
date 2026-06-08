import { Activity, BookOpenText, Gauge, Plus, Settings } from "lucide-react";
import type { ReactNode } from "react";

export type Screen = "today" | "health" | "add" | "diary" | "settings";
export type AuthMode = "register" | "login" | "reset-request" | "reset-confirm";
export type SettingsTab = "profile" | "goals" | "household" | "pantry" | "shopping" | "recipes" | "theme" | "devices" | "admin" | "data";

export type AppRoute = {
  id: Screen;
  label: string;
  title: string;
  icon: ReactNode;
};

export const appRoutes: AppRoute[] = [
  { id: "today", label: "Today", title: "Today", icon: <Gauge size={20} /> },
  { id: "health", label: "Health", title: "Health", icon: <Activity size={20} /> },
  { id: "add", label: "Add", title: "Quick Add", icon: <Plus size={24} /> },
  { id: "diary", label: "Diary", title: "Diary", icon: <BookOpenText size={20} /> },
  { id: "settings", label: "Settings", title: "Settings", icon: <Settings size={20} /> }
];

export function titleForScreen(screen: Screen) {
  return appRoutes.find((route) => route.id === screen)?.title ?? "PantryPulse";
}

export function isScreen(value: string): value is Screen {
  return appRoutes.some((route) => route.id === value);
}

export function screenFromHash(hash = window.location.hash): Screen {
  const value = hash.replace(/^#\/?/, "");
  if (value === "log" || value === "scan") {
    return "add";
  }
  if (value === "goals" || value === "household" || value === "admin") {
    return "settings";
  }
  return isScreen(value) ? value : "today";
}
