import { useEffect, useState } from "react";
import type { AppliedTheme } from "../themes/theme";

function readSystemTheme(): AppliedTheme {
  if (window.matchMedia?.("(prefers-color-scheme: dark)").matches) {
    return "dark";
  }
  return "light";
}

export function useSystemTheme() {
  const [systemTheme, setSystemTheme] = useState<AppliedTheme>(() => readSystemTheme());

  useEffect(() => {
    const query = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!query) {
      return;
    }

    const update = () => setSystemTheme(readSystemTheme());
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);

  return systemTheme;
}
