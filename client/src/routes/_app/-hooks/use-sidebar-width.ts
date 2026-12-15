import { useState } from "react"

const STORAGE_KEY = "sidebar-width"

export const SIDEBAR_WIDTH = { min: 200, max: 420, initial: 256 }

function clampWidth(width: number) {
  return Math.round(
    Math.min(Math.max(width, SIDEBAR_WIDTH.min), SIDEBAR_WIDTH.max)
  )
}

function savedWidth() {
  const saved = Number(localStorage.getItem(STORAGE_KEY))

  return saved > 0 ? clampWidth(saved) : SIDEBAR_WIDTH.initial
}

/** Sidebar width in CSS pixels. Drags save when they end, other changes save at once. */
export function useSidebarWidth() {
  const [width, setWidth] = useState(savedWidth)
  const [resizing, setResizing] = useState(false)

  const update = (next: number, save: boolean) => {
    const clamped = clampWidth(next)

    setWidth(clamped)

    if (save) {
      localStorage.setItem(STORAGE_KEY, String(clamped))
    }
  }

  return {
    width,
    resizing,
    startResize: () => setResizing(true),
    resize: (next: number) => update(next, false),
    endResize: () => {
      setResizing(false)

      localStorage.setItem(STORAGE_KEY, String(width))
    },
    setWidth: (next: number) => update(next, true),
  }
}
