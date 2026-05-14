import { Activity, Camera, Gauge, Plus, Settings, Target, Users } from "lucide-react";
import type { ReactNode } from "react";

export type Screen = "today" | "log" | "goals" | "health" | "scan" | "household" | "admin";
export type AuthMode = "register" | "login";

export type AppRoute = {
  id: Screen;
  label: string;
  title: string;
  icon: ReactNode;
};

export const appRoutes: AppRoute[] = [
  { id: "today", label: "Today", title: "Today", icon: <Gauge size={20} /> },
  { id: "log", label: "Log", title: "Log Meal", icon: <Plus size={20} /> },
  { id: "goals", label: "Goals", title: "Goals", icon: <Target size={20} /> },
  { id: "health", label: "Health", title: "Health", icon: <Activity size={20} /> },
  { id: "scan", label: "Scan", title: "Scan", icon: <Camera size={20} /> },
  { id: "household", label: "House", title: "Household", icon: <Users size={20} /> },
  { id: "admin", label: "Admin", title: "Admin", icon: <Settings size={20} /> }
];

export function titleForScreen(screen: Screen) {
  return appRoutes.find((route) => route.id === screen)?.title ?? "PantryPulse";
}

export function isScreen(value: string): value is Screen {
  return appRoutes.some((route) => route.id === value);
}

export function screenFromHash(hash = window.location.hash): Screen {
  const value = hash.replace(/^#\/?/, "");
  return isScreen(value) ? value : "today";
}
