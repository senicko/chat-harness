import { useSyncExternalStore } from "react"

import { saveTheme, storedTheme, type Theme } from "@/features/appearance/theme"

const listeners = new Set<() => void>()

function subscribe(listener: () => void) {
  listeners.add(listener)
  window.addEventListener("storage", listener)

  return () => {
    listeners.delete(listener)
    window.removeEventListener("storage", listener)
  }
}

/** The saved theme, updated when any window changes it. */
export function useTheme() {
  const theme = useSyncExternalStore(subscribe, storedTheme)

  const setTheme = (value: Theme) => {
    void saveTheme(value)

    listeners.forEach((listener) => listener())
  }

  return [theme, setTheme] as const
}
