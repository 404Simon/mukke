import { create } from "zustand";

export type ThemeMode = "system" | "light" | "dark";

const STORAGE_KEY = "mukke-theme";
const DARK_QUERY = "(prefers-color-scheme: dark)";

function storedMode(): ThemeMode {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    if (value === "light" || value === "dark" || value === "system") return value;
  } catch {
    // Storage may be unavailable.
  }
  return "system";
}

export function resolveDark(mode: ThemeMode): boolean {
  if (mode === "dark") return true;
  if (mode === "light") return false;
  if (typeof matchMedia === "undefined") return false;
  return matchMedia(DARK_QUERY).matches;
}

export function applyTheme(mode: ThemeMode) {
  if (typeof document !== "undefined") {
    document.documentElement.classList.toggle("dark", resolveDark(mode));
  }
}

export const useTheme = create<{ mode: ThemeMode; setMode: (mode: ThemeMode) => void }>(
  (set) => ({
    mode: storedMode(),
    setMode: (mode) => {
      try {
        localStorage.setItem(STORAGE_KEY, mode);
      } catch {
        // Storage may be unavailable.
      }
      applyTheme(mode);
      set({ mode });
    },
  }),
);

let initialized = false;

export function initTheme() {
  if (initialized) return;
  initialized = true;
  applyTheme(useTheme.getState().mode);
  if (typeof matchMedia !== "undefined") {
    const media = matchMedia(DARK_QUERY);
    media.addEventListener("change", () => {
      if (useTheme.getState().mode === "system") applyTheme("system");
    });
  }
}
