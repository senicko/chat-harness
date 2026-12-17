import { useState, type KeyboardEvent } from "react"
import {
  Columns2Icon,
  ContrastIcon,
  MapPinIcon,
  RectangleVerticalIcon,
  SearchIcon,
  TableOfContentsIcon,
} from "lucide-react"

import {
  ToolbarGroup,
  ToolbarToggle,
  ZoomControls,
} from "@/components/floating-toolbar"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import type { ReadingPosition } from "@/features/attachments/api"
import { cn } from "@/lib/utils"

import { PdfChapterPill } from "./components/pdf-chapter-pill"
import { PdfOutlineCard } from "./components/pdf-outline-card"
import { PdfPageView } from "./components/pdf-page"
import { PdfSearchBar } from "./components/pdf-search-bar"
import { PageField, PdfToolbar } from "./components/pdf-toolbar"
import { useGestureZoom } from "./hooks/use-gesture-zoom"
import { usePdfDocument } from "./hooks/use-pdf-document"
import { usePdfFind } from "./hooks/use-pdf-find"
import { usePdfOutline } from "./hooks/use-pdf-outline"
import { usePdfScroll } from "./hooks/use-pdf-scroll"
import { useSearchHighlights } from "./hooks/use-search-highlights"
import { useSettledWidth } from "./hooks/use-settled-width"
import { useVisiblePage } from "./hooks/use-visible-page"
import { viewerShortcut } from "./utils/pdf-shortcuts"
import {
  activeOutlineItem,
  clampZoom,
  COLUMN_PADDING,
  DEFAULT_PDF_VIEW,
  MAX_ZOOM,
  MIN_ZOOM,
  pageRows,
  pageWidth,
  zoomIn,
  zoomOut,
  type PdfView,
} from "./utils/pdf-view"

interface PdfViewerProps {
  file: Blob
  /** Scrolls to the page once it can be shown. A new request number scrolls again. */
  goTo?: { page: number; request: number }
  /** Called once the requested page has been scrolled to. */
  onGoToShown?: () => void
  /** Whether the viewer is the one on screen. Only that one highlights search matches. */
  active?: boolean
  /** Where to open the document, unless a page is requested. */
  initialPosition?: ReadingPosition
  /** Receives where the view starts each time it scrolls. */
  onPositionChange?: (position: ReadingPosition) => void
  className?: string
}

/** Scrollable PDF pages with zoom, a two page layout, text search and the table of contents the PDF embeds. */
export function PdfViewer({
  file,
  goTo,
  onGoToShown,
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
  const find = usePdfFind(ready?.document, page)

  const renderWidth =
    scrollerWidth === undefined
      ? undefined
      : pageWidth(scrollerWidth - 2 * COLUMN_PADDING, view)
  const rows = ready ? pageRows(ready.document.pageCount, view.spread) : []

  const hasOutline = outline.length > 0
  const chapter = activeOutlineItem(outline, page)
  const rightPage =
    ready && view.spread && page < ready.document.pageCount
      ? page + 1
      : undefined
  const rightChapter =
    rightPage === undefined ? undefined : activeOutlineItem(outline, rightPage)

  const onTextLayer = useSearchHighlights({
    active,
    scroller,
    column,
    spread: view.spread,
    open: find.isOpen,
    query: find.matchedQuery,
    matches: find.matches,
    activeMatch: find.activeMatch,
    activeKey: find.activeKey,
  })

  const { onScroll, goToPage } = usePdfScroll({
    scroller,
    column,
    pdf: ready?.document,
    pageWidth: renderWidth,
    spread: view.spread,
    goTo,
    onGoToShown,
    initialPosition,
    onPositionChange,
  })

  const zoomTo = (zoom: number) => setView({ ...view, zoom: clampZoom(zoom) })

  useGestureZoom(scroller, view.zoom, zoomTo)

  const closeSearch = () => {
    find.close()

    scroller?.focus()
  }

  const onKeyDown = (event: KeyboardEvent) => {
    const shortcut = viewerShortcut(event, {
      searchOpen: find.isOpen,
      zoom: view.zoom,
    })

    if (!shortcut) {
      return
    }

    if (shortcut.action !== "closeSearch") {
      event.preventDefault()
    }

    switch (shortcut.action) {
      case "openSearch": {
        find.open()

        return
      }

      case "closeSearch": {
        closeSearch()

        return
      }

      case "stepSearch": {
        find.step(shortcut.delta)

        return
      }

      case "zoom": {
        zoomTo(shortcut.zoom)
      }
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
        className="list-scroller relative isolate min-h-0 flex-1 overflow-auto overscroll-contain outline-none"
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
            renderWidth !== undefined &&
            rows.map((row) => (
              <div key={row.join("-")} className="flex items-start gap-4">
                {row.map((pageNumber) => (
                  <PdfPageView
                    key={pageNumber}
                    pdf={ready.document}
                    pageNumber={pageNumber}
                    placeholderSize={ready.pageSize}
                    renderWidth={renderWidth}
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
        <PdfToolbar className="absolute bottom-2 left-1/2 z-20 w-max -translate-x-1/2">
          <ToolbarGroup label="Panels">
            {hasOutline && (
              <>
                <ToolbarToggle
                  pressed={outlineOpen}
                  onPressedChange={setOutlineOpen}
                  label="Show contents"
                  pressedLabel="Hide contents"
                >
                  <TableOfContentsIcon />
                </ToolbarToggle>
                <ToolbarToggle
                  pressed={chapterShown}
                  onPressedChange={setChapterShown}
                  label="Show current chapter"
                  pressedLabel="Hide current chapter"
                >
                  <MapPinIcon />
                </ToolbarToggle>
              </>
            )}
            <ToolbarToggle
              pressed={find.isOpen}
              onPressedChange={(open) => (open ? find.open() : closeSearch())}
              label="Find in document"
              pressedLabel="Close search"
              title="Find in document (⌘F)"
            >
              <SearchIcon />
            </ToolbarToggle>
          </ToolbarGroup>
          <ToolbarGroup label="Page">
            <PageField
              page={page}
              pageCount={ready.document.pageCount}
              onGoToPage={goToPage}
            />
          </ToolbarGroup>
          <ToolbarGroup label="Zoom">
            <ZoomControls
              zoom={view.zoom}
              min={MIN_ZOOM}
              max={MAX_ZOOM}
              onZoomIn={() => zoomTo(zoomIn(view.zoom))}
              onZoomOut={() => zoomTo(zoomOut(view.zoom))}
              onReset={() => zoomTo(1)}
              resetLabel="Fit to width"
            />
          </ToolbarGroup>
          <ToolbarGroup label="Page display">
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={view.spread ? "Show one page" : "Show two pages"}
              title={view.spread ? "Show one page" : "Show two pages"}
              onClick={() => setView({ ...view, spread: !view.spread })}
            >
              {view.spread ? <RectangleVerticalIcon /> : <Columns2Icon />}
            </Button>
            <ToolbarToggle
              pressed={view.invert}
              onPressedChange={(invert) => setView({ ...view, invert })}
              label="Invert colors"
              pressedLabel="Show original colors"
              className="hidden dark:inline-flex"
            >
              <ContrastIcon />
            </ToolbarToggle>
          </ToolbarGroup>
        </PdfToolbar>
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
      {find.isOpen && (
        <PdfSearchBar
          query={find.query}
          onQueryChange={find.setQuery}
          count={find.matches.length}
          position={find.pending ? undefined : find.position}
          pending={find.pending}
          onStep={find.step}
          onClose={closeSearch}
          inputRef={find.inputRef}
          className="absolute top-2 right-2 z-10 max-w-[calc(100%-1rem)]"
        />
      )}
      {outlineOpen && hasOutline && (
        <PdfOutlineCard
          items={outline}
          activePage={chapter?.pageNumber}
          onSelect={goToPage}
          onClose={() => setOutlineOpen(false)}
          className="absolute top-2 left-2 z-10 max-h-[calc(100%-1rem)] max-w-[calc(100%-1rem)]"
        />
      )}
    </div>
  )
}
