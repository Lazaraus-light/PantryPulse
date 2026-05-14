import { createContext, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { useSystemTheme } from "../hooks/useSystemTheme";
import type { AppliedTheme, ThemePreference } from "../themes/theme";

const themeStorageKey = "pantrypulse.theme";

type ThemeContextValue = {
  preference: ThemePreference;
  appliedTheme: AppliedTheme;
  setPreference: (preference: ThemePreference) => void;
};

const ThemeContext = createContext<ThemeContextValue | null>(null);

function initialPreference(): ThemePreference {
  const stored = localStorage.getItem(themeStorageKey);
  if (stored === "light" || stored === "dark" || stored === "oled" || stored === "system") {
    return stored;
  }
  return "system";
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const systemTheme = useSystemTheme();
  const [preference, setPreference] = useState<ThemePreference>(() => initialPreference());
  const appliedTheme = preference === "system" ? systemTheme : preference;

  useEffect(() => {
    localStorage.setItem(themeStorageKey, preference);
  }, [preference]);

  useEffect(() => {
    document.documentElement.dataset.theme = appliedTheme;
  }, [appliedTheme]);

  const value = useMemo(
    () => ({ preference, appliedTheme, setPreference }),
    [appliedTheme, preference]
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme() {
  const value = useContext(ThemeContext);
  if (!value) {
    throw new Error("useTheme must be used inside ThemeProvider");
  }
  return value;
}
