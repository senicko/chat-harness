import { useEffect, useEffectEvent, useRef, useState } from "react"

import {
  searchPattern,
  textLayerRanges,
  type PdfMatch,
} from "../utils/pdf-search"
import { scrollToPage } from "../utils/pdf-view"

/** Room the floating controls take at the top and bottom of the pages. */
const TOP_CONTROLS = 56
const BOTTOM_CONTROLS = 72

const MATCH_HIGHLIGHT = "pdf-match"
const ACTIVE_MATCH_HIGHLIGHT = "pdf-match-active"

const canHighlight = () =>
  typeof Highlight !== "undefined" && "highlights" in CSS

interface SearchHighlightsOptions {
  /** Whether the viewer is the one on screen. Only that one highlights search matches. */
  active: boolean
  scroller: HTMLElement | null
  /** The element whose children are the rows of pages. */
  column: HTMLElement | null
  spread: boolean
  /** Whether the search is open. Matches are highlighted only while it is. */
  open: boolean
  /** The query the matches belong to. */
  query: string
  matches: PdfMatch[]
  activeMatch?: PdfMatch
  /** Changes whenever the active match should be brought into view. */
  activeKey?: string
}

/**
 * Highlights the matches of a search on the drawn pages of a PDF and scrolls the active match into
 * view, clear of the floating controls. Returns the callback that takes the selectable text of a
 * page once it is laid out, and null once it is gone.
 */
export function useSearchHighlights({
  active,
  scroller,
  column,
  spread,
  open,
  query,
  matches,
  activeMatch,
  activeKey,
}: SearchHighlightsOptions) {
  const textLayers = useRef(new Map<number, HTMLElement>())
  const [layersVersion, setLayersVersion] = useState(0)
  const revealed = useRef<string>(undefined)
  const jumped = useRef<string>(undefined)

  const onTextLayer = (pageNumber: number, layer: HTMLElement | null) => {
    if (layer) {
      textLayers.current.set(pageNumber, layer)
    } else {
      textLayers.current.delete(pageNumber)
    }

    setLayersVersion((version) => version + 1)
  }

  /** Scrolls the least needed to show a match clear of the floating controls. */
  const revealRange = (range: Range) => {
    if (!scroller) {
      return
    }

    const rect = range.getBoundingClientRect()
    const box = scroller.getBoundingClientRect()
    const top = rect.top - box.top

    if (
      top < TOP_CONTROLS ||
      rect.bottom - box.top > box.height - BOTTOM_CONTROLS
    ) {
      scroller.scrollBy({ top: top - box.height / 3 })
    }

    if (rect.left < box.left || rect.right > box.right) {
      scroller.scrollBy({
        left: rect.left - box.left - (box.width - rect.width) / 2,
      })
    }
  }

  /** Highlights the matches on the drawn pages and brings the active one into view. */
  const paintSearch = useEffectEvent(() => {
    if (!active) {
      return
    }

    const pattern = open ? searchPattern(query) : undefined
    let activeRange: Range | undefined

    if (canHighlight()) {
      const matchHighlight = new Highlight()
      const activeMatchHighlight = new Highlight()

      activeMatchHighlight.priority = 1

      if (pattern) {
        for (const [pageNumber, layer] of textLayers.current) {
          textLayerRanges(layer, pattern).forEach((range, index) => {
            matchHighlight.add(range)

            if (
              activeMatch?.pageNumber === pageNumber &&
              activeMatch.index === index
            ) {
              activeMatchHighlight.add(range)
              activeRange = range
            }
          })
        }
      }

      CSS.highlights.set(MATCH_HIGHLIGHT, matchHighlight)
      CSS.highlights.set(ACTIVE_MATCH_HIGHLIGHT, activeMatchHighlight)
    }

    if (!activeMatch || !activeKey || revealed.current === activeKey) {
      return
    }

    if (activeRange) {
      revealed.current = activeKey

      revealRange(activeRange)
    } else if (jumped.current !== activeKey) {
      // Its page is not drawn yet. It is revealed once its text is laid out.
      jumped.current = activeKey

      scrollToPage(scroller, column, activeMatch.pageNumber, spread)
    }
  })

  useEffect(() => {
    paintSearch()
  }, [active, open, query, matches, activeKey, layersVersion])

  const clearSearch = useEffectEvent(() => {
    if (active && canHighlight()) {
      CSS.highlights.delete(MATCH_HIGHLIGHT)
      CSS.highlights.delete(ACTIVE_MATCH_HIGHLIGHT)
    }
  })

  useEffect(() => () => clearSearch(), [])

  return onTextLayer
}
