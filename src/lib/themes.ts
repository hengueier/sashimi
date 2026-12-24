export interface ThemeInfo {
  id: string;
  label: string;
  mode: "light" | "dark";
}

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
  }
  return "sashimi";
}

export function applyTheme(id: ThemeId): void {
  document.documentElement.dataset.theme = id;
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {
  }
}
