/** A match of a search in the text of a page. */
export interface PdfMatch {
  pageNumber: number
  /** Position among the matches on its page, in reading order. */
  index: number
}

const escapePattern = (text: string) =>
  text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

/**
 * A case insensitive pattern for the query, where a run of spaces also matches a line end.
 * Undefined for a blank query.
 */
export function searchPattern(query: string) {
  const words = query.trim().split(/\s+/).filter(Boolean)

  if (words.length === 0) {
    return undefined
  }

  return new RegExp(words.map(escapePattern).join("\\s+"), "giu")
}

/** Start and end offsets of the matches of a pattern made by searchPattern. */
export function matchOffsets(text: string, pattern: RegExp) {
  return Array.from(text.matchAll(pattern), (match) => ({
    start: match.index,
    end: match.index + match[0].length,
  }))
}

/** The matches of each page, in reading order. Pages are numbered from 1. */
export function pageMatches(texts: string[], pattern: RegExp): PdfMatch[] {
  return texts.flatMap((text, page) =>
    matchOffsets(text, pattern).map((_, index) => ({
      pageNumber: page + 1,
      index,
    }))
  )
}

/** The position of the next match, wrapping around at either end. */
export function stepMatch(position: number, count: number, delta: number) {
  return (((position + delta) % count) + count) % count
}

/**
 * The label beside the search field: a pending notice, the shown match out of the count,
 * no results, or empty for a blank query.
 */
export function searchStatus({
  pending,
  query,
  position,
  count,
}: {
  pending: boolean
  query: string
  position?: number
  count: number
}) {
  if (pending) {
    return "Searching"
  }

  if (!query.trim()) {
    return ""
  }

  if (position === undefined) {
    return "No results"
  }

  return `${position + 1} / ${count}`
}

/** The parts of a keyboard event that shortcuts read. */
export interface ShortcutKeys {
  key: string
  metaKey: boolean
  ctrlKey: boolean
  shiftKey: boolean
}

/**
 * What a key press in the search field asks for. Enter and Command or Control with G show the next
 * match, or the previous one with Shift. Escape closes the search and Command or Control with F
 * focuses the field.
 */
export function searchShortcut(
  event: ShortcutKeys
): "next" | "previous" | "close" | "focus" | undefined {
  const command = event.metaKey || event.ctrlKey
  const key = event.key.toLowerCase()

  if (event.key === "Enter" || (command && key === "g")) {
    return event.shiftKey ? "previous" : "next"
  }

  if (event.key === "Escape") {
    return "close"
  }

  if (command && key === "f") {
    return "focus"
  }

  return undefined
}

/**
 * Ranges of the matches in a rendered text layer, read the way the page text is:
 * its text in order, with a newline for each line break.
 */
export function textLayerRanges(container: HTMLElement, pattern: RegExp) {
  const pieces: { node: Text; start: number }[] = []
  let text = ""

  const walker = document.createTreeWalker(
    container,
    NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT
  )

  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node instanceof Text) {
      pieces.push({ node, start: text.length })
      text += node.data
    } else if (node instanceof HTMLBRElement) {
      text += "\n"
    }
  }

  // The piece holding an offset, the last one starting at or before it.
  const pieceAt = (offset: number, inclusive: boolean) => {
    let found = pieces[0]

    for (const piece of pieces) {
      if (inclusive ? piece.start <= offset : piece.start < offset) {
        found = piece
      }
    }

    return found
  }

  return matchOffsets(text, pattern).flatMap(({ start, end }) => {
    const first = pieceAt(start, true)
    const last = pieceAt(end, false)

    if (!first || !last) {
      return []
    }

    const range = document.createRange()

    range.setStart(first.node, Math.min(start - first.start, first.node.length))
    range.setEnd(last.node, Math.min(end - last.start, last.node.length))

    return [range]
  })
}
