export interface ThemeInfo {
  id: string;
  label: string;
  mode: "light" | "dark";
}

/** Registered themes; keep in sync with src/styles/themes.scss. */
export const themes: ThemeInfo[] = [
  { id: "sashimi", label: "Sashimi", mode: "dark" },
  { id: "uramaki", label: "Uramaki", mode: "light" },
  { id: "nori", label: "Nori", mode: "dark" },
  { id: "gari", label: "Gari", mode: "light" },
];

export type ThemeId = "sashimi" | "uramaki" | "nori" | "gari";

const STORAGE_KEY = "sashimi:theme";

export function getStoredTheme(): ThemeId {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (themes.some((theme) => theme.id === stored)) {
      return stored as ThemeId;
    }
  } catch {
    // localStorage may be unavailable; fall back to the default theme.
  }
  return "sashimi";
}

export function applyTheme(id: ThemeId): void {
  document.documentElement.dataset.theme = id;
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {
    // Persisting is best-effort.
  }
}
