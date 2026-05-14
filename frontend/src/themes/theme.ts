export type ThemePreference = "system" | "light" | "dark" | "oled";
export type AppliedTheme = "light" | "dark" | "oled";

export const themeOptions: Array<{ value: ThemePreference; label: string }> = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "oled", label: "OLED" }
];
