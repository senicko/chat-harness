import {
  Columns2Icon,
  ContrastIcon,
  MapPinIcon,
  RectangleVerticalIcon,
  TableOfContentsIcon,
  ZoomInIcon,
  ZoomOutIcon,
} from "lucide-react"

import { Button } from "@/components/ui/button"
import { formatPercent } from "@/lib/format-percent"
import { cn } from "@/lib/utils"

import {
  MAX_ZOOM,
  MIN_ZOOM,
  zoomIn,
  zoomOut,
  type PdfView,
} from "../-utils/pdf-view"

interface PdfToolbarProps {
  view: PdfView
  onViewChange: (view: PdfView) => void
  page: number
  pageCount: number
  /** Hidden when undefined, for PDFs without a table of contents. */
  outlineOpen?: boolean
  onOutlineOpenChange: (open: boolean) => void
  /** Hidden when undefined, for PDFs without a table of contents. */
  chapterShown?: boolean
  onChapterShownChange: (shown: boolean) => void
  className?: string
}

/** Floating page, contents, zoom, layout and dark mode color controls. */
export function PdfToolbar({
  view,
  onViewChange,
  page,
  pageCount,
  outlineOpen,
  onOutlineOpenChange,
  chapterShown,
  onChapterShownChange,
  className,
}: PdfToolbarProps) {
  const zoomTo = (zoom: number) => onViewChange({ ...view, zoom })

  const zoom = formatPercent(view.zoom)

  return (
    <div
      role="toolbar"
      aria-label="PDF view"
      className={cn(
        "flex items-center gap-0.5 rounded-xl border bg-glass p-1 text-popover-foreground shadow-lg",
        className
      )}
    >
      {outlineOpen !== undefined && (
        <Button
          variant="ghost"
          size="icon-sm"
          aria-pressed={outlineOpen}
          aria-label={outlineOpen ? "Hide contents" : "Show contents"}
          title={outlineOpen ? "Hide contents" : "Show contents"}
          onClick={() => onOutlineOpenChange(!outlineOpen)}
          className="aria-pressed:bg-secondary"
        >
          <TableOfContentsIcon />
        </Button>
      )}
      {chapterShown !== undefined && (
        <Button
          variant="ghost"
          size="icon-sm"
          aria-pressed={chapterShown}
          aria-label={
            chapterShown ? "Hide current chapter" : "Show current chapter"
          }
          title={chapterShown ? "Hide current chapter" : "Show current chapter"}
          onClick={() => onChapterShownChange(!chapterShown)}
          className="aria-pressed:bg-secondary"
        >
          <MapPinIcon />
        </Button>
      )}
      <span
        aria-live="polite"
        className="shrink-0 px-2 text-xs whitespace-nowrap text-muted-foreground tabular-nums"
      >
        {page} / {pageCount}
      </span>
      <Divider />
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Zoom out"
        title="Zoom out"
        disabled={view.zoom <= MIN_ZOOM}
        onClick={() => zoomTo(zoomOut(view.zoom))}
      >
        <ZoomOutIcon />
      </Button>
      <Button
        variant="ghost"
        size="sm"
        aria-label={`Zoom ${zoom}, fit to width`}
        title="Fit to width"
        onClick={() => zoomTo(1)}
        className="w-12 px-0 text-xs font-normal tabular-nums"
      >
        {zoom}
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Zoom in"
        title="Zoom in"
        disabled={view.zoom >= MAX_ZOOM}
        onClick={() => zoomTo(zoomIn(view.zoom))}
      >
        <ZoomInIcon />
      </Button>
      <Divider />
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={view.spread ? "Show one page" : "Show two pages"}
        title={view.spread ? "Show one page" : "Show two pages"}
        onClick={() => onViewChange({ ...view, spread: !view.spread })}
      >
        {view.spread ? <RectangleVerticalIcon /> : <Columns2Icon />}
      </Button>
      <Divider className="hidden dark:block" />
      <Button
        variant="ghost"
        size="icon-sm"
        aria-pressed={view.invert}
        aria-label={view.invert ? "Show original colors" : "Invert colors"}
        title={view.invert ? "Show original colors" : "Invert colors"}
        onClick={() => onViewChange({ ...view, invert: !view.invert })}
        className="hidden aria-pressed:bg-secondary dark:inline-flex"
      >
        <ContrastIcon />
      </Button>
    </div>
  )
}

function Divider({ className }: { className?: string }) {
  return (
    <div aria-hidden className={cn("mx-0.5 h-4 w-px bg-border", className)} />
  )
}
