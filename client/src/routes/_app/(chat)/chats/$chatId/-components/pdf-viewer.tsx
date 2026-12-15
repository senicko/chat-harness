import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react"

import { Spinner } from "@/components/ui/spinner"
import { cn } from "@/lib/utils"

import { PdfChapterPill } from "./pdf-chapter-pill"
import { PdfOutlineCard } from "./pdf-outline-card"
import { PdfPageView } from "./pdf-page"
import { PdfToolbar } from "./pdf-toolbar"
import { useGestureZoom } from "../-hooks/use-gesture-zoom"
import { usePdfDocument } from "../-hooks/use-pdf-document"
import { usePdfOutline } from "../-hooks/use-pdf-outline"
import { useSettledWidth } from "../-hooks/use-settled-width"
import { useVisiblePage } from "../-hooks/use-visible-page"
import {
  activeOutlineItem,
  clampZoom,
  DEFAULT_PDF_VIEW,
  pageRows,
  zoomIn,
  zoomOut,
  type PdfView,
} from "../-utils/pdf-view"

const MAX_PAGE_WIDTH = 960
const MAX_SPREAD_WIDTH = 1600
const COLUMN_PADDING = 16
const PAGE_GAP = 16

interface PdfViewerProps {
  file: Blob
  /** Scrolls to the page once it can be shown. A new request number scrolls again. */
  goTo?: { page: number; request: number }
  className?: string
}

/** Scrollable PDF pages with zoom, a two page layout and the table of contents the PDF embeds. */
export function PdfViewer({ file, goTo, className }: PdfViewerProps) {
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
  const shownRequest = useRef<number>(undefined)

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

  const zoomTo = (zoom: number) => setView({ ...view, zoom: clampZoom(zoom) })

  const rowOf = (pageNumber: number) =>
    view.spread ? Math.floor((pageNumber - 1) / 2) : pageNumber - 1

  const goToPage = (pageNumber: number) => {
    const row = column?.children[rowOf(pageNumber)]

    if (scroller && row instanceof HTMLElement) {
      scroller.scrollTo({ top: row.offsetTop - COLUMN_PADDING })
    }
  }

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

  const showRequestedPage = useEffectEvent((page: number, pageCount: number) =>
    goToPage(Math.min(page, pageCount))
  )

  useEffect(() => {
    if (
      !goTo ||
      !ready ||
      pageWidth === undefined ||
      shownRequest.current === goTo.request
    ) {
      return
    }

    shownRequest.current = goTo.request

    showRequestedPage(goTo.page, ready.document.pageCount)
  }, [goTo, ready, pageWidth])

  useGestureZoom(scroller, view.zoom, zoomTo)

  const onKeyDown = (event: KeyboardEvent) => {
    if (!event.metaKey && !event.ctrlKey) {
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
        "relative flex min-h-0 min-w-0 flex-col contain-inline-size",
        className
      )}
    >
      <div
        ref={setScroller}
        tabIndex={0}
        aria-label="PDF pages"
        onScroll={onScroll}
        onKeyDown={onKeyDown}
        className="relative min-h-0 flex-1 overflow-auto overscroll-contain outline-none"
      >
        <div
          ref={setColumn}
          className="flex min-h-full w-max min-w-full flex-col items-center gap-4 p-4 pb-16"
        >
          {pdf.status === "loading" && (
            <div className="flex flex-1 items-center gap-2 text-sm text-muted-foreground">
              <Spinner aria-hidden />
              Opening PDF
            </div>
          )}
          {pdf.status === "error" && (
            <p
              role="alert"
              className="m-auto max-w-sm text-center text-sm text-muted-foreground"
            >
              This PDF could not be opened.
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
          outlineOpen={hasOutline ? outlineOpen : undefined}
          onOutlineOpenChange={setOutlineOpen}
          chapterShown={hasOutline ? chapterShown : undefined}
          onChapterShownChange={setChapterShown}
          className="absolute bottom-3 left-1/2 z-10 w-max -translate-x-1/2"
        />
      )}
      {chapterShown && chapter && (
        <PdfChapterPill
          title={chapter.title}
          className="absolute top-3 left-1/2 z-10 max-w-[calc(100%-1.5rem)] -translate-x-1/2"
        />
      )}
      {outlineOpen && hasOutline && (
        <PdfOutlineCard
          items={outline}
          activePage={chapter?.pageNumber}
          onSelect={goToPage}
          onClose={() => setOutlineOpen(false)}
          className="absolute top-3 right-3 z-10 max-h-[calc(100%-5rem)] max-w-[calc(100%-1.5rem)]"
        />
      )}
    </div>
  )
}
