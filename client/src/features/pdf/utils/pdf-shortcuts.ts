import { searchShortcut, type ShortcutKeys } from "./pdf-search"
import { zoomIn, zoomOut } from "./pdf-view"

/** What a key press over the pages of a PDF asks for. */
type ViewerShortcut =
  | { action: "openSearch" }
  | { action: "closeSearch" }
  | { action: "stepSearch"; delta: 1 | -1 }
  | { action: "zoom"; zoom: number }

interface ViewerState {
  searchOpen: boolean
  zoom: number
}

/**
 * The shortcut of a key press over the pages of a PDF, or undefined when the key has none.
 * Command or Control with F opens the search. While it is open, Escape closes it and Command or
 * Control with G steps through the matches, backwards with Shift. Command or Control with plus,
 * minus and zero zoom in, zoom out and fit the pages to the width.
 */
export function viewerShortcut(
  event: ShortcutKeys,
  { searchOpen, zoom }: ViewerState
): ViewerShortcut | undefined {
  const find = event.key === "Enter" ? undefined : searchShortcut(event)

  if (find === "focus") {
    return { action: "openSearch" }
  }

  if (find === "close") {
    return searchOpen ? { action: "closeSearch" } : undefined
  }

  if (find !== undefined) {
    return searchOpen
      ? { action: "stepSearch", delta: find === "next" ? 1 : -1 }
      : undefined
  }

  if (!event.metaKey && !event.ctrlKey) {
    return undefined
  }

  switch (event.key) {
    case "=":
    case "+":
      return { action: "zoom", zoom: zoomIn(zoom) }
    case "-":
      return { action: "zoom", zoom: zoomOut(zoom) }
    case "0":
      return { action: "zoom", zoom: 1 }
    default:
      return undefined
  }
}
