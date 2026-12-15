import { useSyncExternalStore } from "react"

import { saveTheme, storedTheme, type Theme } from "@/features/appearance/theme"
import { createStore } from "@/lib/store"

const theme = createStore(storedTheme())

window.addEventListener("storage", () => theme.set(storedTheme()))

/** The saved theme, updated when any window changes it. */
export function useTheme() {
  const value = useSyncExternalStore(theme.subscribe, theme.get)

  const setTheme = (next: Theme) => {
    theme.set(next)

    saveTheme(next).catch((error: unknown) => console.error(error))
  }

  return [value, setTheme] as const
}
