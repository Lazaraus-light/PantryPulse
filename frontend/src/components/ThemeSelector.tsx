import { useTheme } from "../contexts/ThemeContext";
import { themeOptions, type ThemePreference } from "../themes/theme";

export function ThemeSelector() {
  const { preference, setPreference } = useTheme();

  return (
    <label className="theme-select">
      Theme
      <select
        value={preference}
        onChange={(event) => setPreference(event.target.value as ThemePreference)}
      >
        {themeOptions.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}
