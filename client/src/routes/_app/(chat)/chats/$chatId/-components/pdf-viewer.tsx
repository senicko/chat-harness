import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react"

import { Spinner } from "@/components/ui/spinner"
import type { ReadingPosition } from "@/features/attachments/api"
import { cn } from "@/lib/utils"

import { PdfChapterPill } from "./pdf-chapter-pill"
import { PdfOutlineCard } from "./pdf-outline-card"
import { PdfPageView } from "./pdf-page"
import { PdfSearchBar } from "./pdf-search-bar"
import { PdfToolbar } from "./pdf-toolbar"
import { useGestureZoom } from "../-hooks/use-gesture-zoom"
import { usePdfDocument } from "../-hooks/use-pdf-document"
import { usePdfOutline } from "../-hooks/use-pdf-outline"
import { usePdfSearch } from "../-hooks/use-pdf-search"
import { useSettledWidth } from "../-hooks/use-settled-width"
import { useVisiblePage } from "../-hooks/use-visible-page"
import { searchPattern, stepMatch, textLayerRanges } from "../-utils/pdf-search"
import {
  activeOutlineItem,
  clampZoom,
  DEFAULT_PDF_VIEW,
  pageRows,
  positionAt,
  zoomIn,
  zoomOut,
  type PdfView,
} from "../-utils/pdf-view"

const MAX_PAGE_WIDTH = 960
const MAX_SPREAD_WIDTH = 1600
const COLUMN_PADDING = 16
const PAGE_GAP = 16
/** Room the floating controls take at the top and bottom of the pages. */
const TOP_CONTROLS = 56
const BOTTOM_CONTROLS = 72

const MATCH_HIGHLIGHT = "pdf-match"
const ACTIVE_MATCH_HIGHLIGHT = "pdf-match-active"

const canHighlight = () =>
  typeof Highlight !== "undefined" && "highlights" in CSS

/** The newest page request a viewer has scrolled to. Requests are numbered in the order they are made. */
let shownRequest = 0

interface PdfViewerProps {
  file: Blob
  /** Scrolls to the page once it can be shown. A new request number scrolls again. */
  goTo?: { page: number; request: number }
  /** Whether the viewer is the one on screen. Only that one highlights search matches. */
  active?: boolean
  /** Where to open the document, unless a page request is waiting to be shown. */
  initialPosition?: ReadingPosition
  /** Receives where the view starts each time it scrolls. */
  onPositionChange?: (position: ReadingPosition) => void
  className?: string
}

/** Scrollable PDF pages with zoom, a two page layout, text search and the table of contents the PDF embeds. */
export function PdfViewer({
  file,
  goTo,
  active = true,
  initialPosition,
  onPositionChange,
  className,
}: PdfViewerProps) {
  const pdf = usePdfDocument(file)
  const ready = pdf.status === "ready" ? pdf : undefined
  const outline = usePdfOutline(ready?.document)
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null)
  const [column, setColumn] = useState<HTMLDivElement | null>(null)
  const scrollerWidth = useSettledWidth(scroller)
  const [view, setView] = useState<PdfView>(DEFAULT_PDF_VIEW)
  const page = useVisiblePage(scroller, column, view.spread)
  const [outlineOpen, setOutlineOpen] = useState(false)
  const [chapterShown, setChapterShown] = useState(false)
  const anchor = useRef({ x: 0.5, y: 0 })
  const restored = useRef(false)
  const [search, setSearch] = useState({ open: false, query: "", anchor: 1 })
  const [step, setStep] = useState<{
    query: string
    position: number
    count: number
  }>()
  const searchInput = useRef<HTMLInputElement>(null)
  const textLayers = useRef(new Map<number, HTMLElement>())
  const [layersVersion, setLayersVersion] = useState(0)
  const revealed = useRef<string>(undefined)
  const jumped = useRef<string>(undefined)
  const found = usePdfSearch(ready?.document, search.open ? search.query : "")

  const available =
    scrollerWidth === undefined ? undefined : scrollerWidth - 2 * COLUMN_PADDING
  const pageWidth =
    available === undefined
      ? undefined
      : view.spread
        ? ((Math.min(available, MAX_SPREAD_WIDTH) - PAGE_GAP) / 2) * view.zoom
        : Math.min(available, MAX_PAGE_WIDTH) * view.zoom
  const rows = ready ? pageRows(ready.document.pageCount, view.spread) : []
  const hasOutline = outline.length > 0
  const chapter = activeOutlineItem(outline, page)
  const rightPage =
    ready && view.spread && page < ready.document.pageCount
      ? page + 1
      : undefined
  const rightChapter =
    rightPage === undefined ? undefined : activeOutlineItem(outline, rightPage)

  const stepped = step?.query === found.query ? step : undefined
  const position =
    found.matches.length === 0
      ? undefined
      : (stepped?.position ??
        Math.max(
          0,
          found.matches.findIndex((match) => match.pageNumber >= search.anchor)
        ))
  const activeMatch =
    position === undefined ? undefined : found.matches[position]
  const activeKey =
    activeMatch && `${found.query}:${position}:${stepped?.count ?? 0}`

  const zoomTo = (zoom: number) => setView({ ...view, zoom: clampZoom(zoom) })

  const rowOf = (pageNumber: number) =>
    view.spread ? Math.floor((pageNumber - 1) / 2) : pageNumber - 1

  const goToPage = (pageNumber: number) => {
    const row = column?.children[rowOf(pageNumber)]

    if (scroller && row instanceof HTMLElement) {
      scroller.scrollTo({ top: row.offsetTop - COLUMN_PADDING })
    }
  }

  const openSearch = () => {
    if (search.open) {
      searchInput.current?.focus()
      searchInput.current?.select()
    } else {
      setSearch({ open: true, query: "", anchor: page })
    }
  }

  const closeSearch = () => {
    setSearch({ open: false, query: "", anchor: page })
    setStep(undefined)
    scroller?.focus()
  }

  const stepSearch = (delta: 1 | -1) => {
    if (position === undefined) {
      return
    }

    setStep({
      query: found.query,
      position: stepMatch(position, found.matches.length, delta),
      count: (stepped?.count ?? 0) + 1,
    })
  }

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

    const pattern = search.open ? searchPattern(found.query) : undefined
    let activeRange: Range | undefined

    if (canHighlight()) {
      const all = new Highlight()
      const active = new Highlight()

      active.priority = 1

      if (pattern) {
        for (const [pageNumber, layer] of textLayers.current) {
          textLayerRanges(layer, pattern).forEach((range, index) => {
            all.add(range)

            if (
              activeMatch?.pageNumber === pageNumber &&
              activeMatch.index === index
            ) {
              active.add(range)
              activeRange = range
            }
          })
        }
      }

      CSS.highlights.set(MATCH_HIGHLIGHT, all)
      CSS.highlights.set(ACTIVE_MATCH_HIGHLIGHT, active)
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
      goToPage(activeMatch.pageNumber)
    }
  })

  useEffect(() => {
    paintSearch()
  }, [
    active,
    search.open,
    found.query,
    found.matches,
    activeKey,
    layersVersion,
  ])

  const clearSearch = useEffectEvent(() => {
    if (active && canHighlight()) {
      CSS.highlights.delete(MATCH_HIGHLIGHT)
      CSS.highlights.delete(ACTIVE_MATCH_HIGHLIGHT)
    }
  })

  useEffect(() => () => clearSearch(), [])

  const onScroll = () => {
    if (!scroller || !column) {
      return
    }

    const { scrollLeft, scrollTop, scrollWidth, scrollHeight, clientWidth } =
      scroller

    anchor.current = {
      x: (scrollLeft + clientWidth / 2) / scrollWidth,
      y: scrollTop / scrollHeight,
    }

    if (ready && column.children.length > 0) {
      onPositionChange?.(
        positionAt(
          column.children.length,
          (index) => {
            const row = column.children[index] as HTMLElement

            return { top: row.offsetTop, height: row.offsetHeight }
          },
          scrollTop + COLUMN_PADDING,
          view.spread
        )
      )
    }
  }

  useLayoutEffect(() => {
    if (!scroller) {
      return
    }

    const { x, y } = anchor.current

    scroller.scrollTo({
      left: x * scroller.scrollWidth - scroller.clientWidth / 2,
      top: y * scroller.scrollHeight,
    })
  }, [scroller, pageWidth, view.spread])

  const restorePosition = useEffectEvent((pageCount: number) => {
    if (!initialPosition || (goTo && goTo.request > shownRequest)) {
      return
    }

    const row =
      column?.children[rowOf(Math.min(initialPosition.page, pageCount))]

    if (scroller && row instanceof HTMLElement) {
      scroller.scrollTo({
        top:
          row.offsetTop -
          COLUMN_PADDING +
          initialPosition.offset * row.offsetHeight,
      })
    }
  })

  useEffect(() => {
    if (!ready || pageWidth === undefined || restored.current) {
      return
    }

    restored.current = true

    restorePosition(ready.document.pageCount)
  }, [ready, pageWidth])

  const showRequestedPage = useEffectEvent((page: number, pageCount: number) =>
    goToPage(Math.min(page, pageCount))
  )

  useEffect(() => {
    if (
      !goTo ||
      !ready ||
      pageWidth === undefined ||
      goTo.request <= shownRequest
    ) {
      return
    }

    shownRequest = goTo.request

    showRequestedPage(goTo.page, ready.document.pageCount)
  }, [goTo, ready, pageWidth])

  useGestureZoom(scroller, view.zoom, zoomTo)

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && search.open) {
      closeSearch()

      return
    }

    if (!event.metaKey && !event.ctrlKey) {
      return
    }

    if (event.key.toLowerCase() === "f") {
      event.preventDefault()
      openSearch()

      return
    }

    if (event.key.toLowerCase() === "g" && search.open) {
      event.preventDefault()
      stepSearch(event.shiftKey ? -1 : 1)

      return
    }

    const next = {
      "=": zoomIn(view.zoom),
      "+": zoomIn(view.zoom),
      "-": zoomOut(view.zoom),
      "0": 1,
    }[event.key]

    if (next !== undefined) {
      event.preventDefault()

      zoomTo(next)
    }
  }

  return (
    <div
      data-slot="pdf-viewer"
      className={cn(
        "relative flex min-h-0 min-w-0 flex-col bg-material contain-inline-size",
        className
      )}
    >
      <div
        ref={setScroller}
        tabIndex={0}
        aria-label="Document pages"
        onScroll={onScroll}
        onKeyDown={onKeyDown}
        className="relative isolate min-h-0 flex-1 overflow-auto overscroll-contain outline-none"
      >
        <div
          ref={setColumn}
          className="flex min-h-full w-max min-w-full flex-col items-center gap-4 p-4 pb-16"
        >
          {pdf.status === "loading" && (
            <div className="flex flex-1 items-center gap-2 text-sm text-muted-foreground">
              <Spinner aria-hidden />
              Opening document
            </div>
          )}
          {pdf.status === "error" && (
            <p
              role="alert"
              className="m-auto max-w-sm text-center text-sm text-muted-foreground"
            >
              This document could not be opened.
            </p>
          )}
          {ready &&
            pageWidth !== undefined &&
            rows.map((row) => (
              <div key={row.join("-")} className="flex items-start gap-4">
                {row.map((pageNumber) => (
                  <PdfPageView
                    key={pageNumber}
                    pdf={ready.document}
                    pageNumber={pageNumber}
                    placeholderSize={ready.pageSize}
                    renderWidth={pageWidth}
                    scrollRoot={scroller}
                    inverted={view.invert}
                    onTextLayer={onTextLayer}
                  />
                ))}
              </div>
            ))}
        </div>
      </div>
      {ready && (
        <PdfToolbar
          view={view}
          onViewChange={(next) =>
            setView({ ...next, zoom: clampZoom(next.zoom) })
          }
          page={page}
          pageCount={ready.document.pageCount}
          onGoToPage={goToPage}
          searchOpen={search.open}
          onSearchOpenChange={(open) => (open ? openSearch() : closeSearch())}
          outlineOpen={hasOutline ? outlineOpen : undefined}
          onOutlineOpenChange={setOutlineOpen}
          chapterShown={hasOutline ? chapterShown : undefined}
          onChapterShownChange={setChapterShown}
          className="absolute bottom-2 left-1/2 z-10 w-max -translate-x-1/2"
        />
      )}
      {chapterShown && (chapter || rightChapter) && (
        <div className="absolute top-2 left-1/2 z-10 flex w-max max-w-[calc(100%-1rem)] -translate-x-1/2 gap-2">
          {chapter && (
            <PdfChapterPill title={chapter.title} className="min-w-0" />
          )}
          {rightChapter && (
            <PdfChapterPill title={rightChapter.title} className="min-w-0" />
          )}
        </div>
      )}
      {search.open && (
        <PdfSearchBar
          query={search.query}
          onQueryChange={(query) =>
            setSearch({ ...search, query, anchor: page })
          }
          count={found.matches.length}
          position={found.pending ? undefined : position}
          pending={found.pending}
          onStep={stepSearch}
          onClose={closeSearch}
          inputRef={searchInput}
          className="absolute top-2 right-2 z-10 max-w-[calc(100%-1rem)]"
        />
      )}
      {outlineOpen && hasOutline && (
        <PdfOutlineCard
          items={outline}
          activePage={chapter?.pageNumber}
          onSelect={goToPage}
          onClose={() => setOutlineOpen(false)}
          className="absolute top-2 left-2 z-10 max-h-[calc(100%-4rem)] max-w-[calc(100%-1rem)]"
        />
      )}
    </div>
  )
}
