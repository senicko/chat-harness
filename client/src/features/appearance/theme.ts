import { desktop } from "@/integrations/desktop"

export type Theme = "system" | "light" | "dark"

export const themes: { value: Theme; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
]

const STORAGE_KEY = "theme"

/** The theme chosen in settings, or system when none was saved. */
export function storedTheme(): Theme {
  const value = localStorage.getItem(STORAGE_KEY)

  return value === "light" || value === "dark" ? value : "system"
}

/** Saves the theme and applies it to every window. */
export function saveTheme(theme: Theme) {
  if (theme === "system") {
    localStorage.removeItem(STORAGE_KEY)
  } else {
    localStorage.setItem(STORAGE_KEY, theme)
  }

  return applyTheme(theme)
}

/** Applies a theme to every window without saving it. */
export function applyTheme(theme: Theme) {
  return desktop.setTheme(theme === "system" ? null : theme)
}
