import { useState } from "react"

import type { PdfDocument, PdfPage } from "@/integrations/pdf"
import { cn } from "@/lib/utils"

import { useNearViewport } from "../hooks/use-near-viewport"
import { usePdfPage } from "../hooks/use-pdf-page"
import { usePdfPageLayers } from "../hooks/use-pdf-page-layers"
import { useSettledValue } from "../hooks/use-settled-value"

const RENDER_SETTLE_MS = 120

interface PdfPageViewProps {
  pdf: PdfDocument
  pageNumber: number
  /** Size in PDF points until the page loads. */
  placeholderSize: { width: number; height: number }
  /** Width in CSS pixels. While it changes quickly the last drawing is stretched to fit. */
  renderWidth: number
  scrollRoot: Element | null
  /** Inverts the page colors in dark mode. */
  inverted: boolean
  /** Receives the selectable text once it is laid out, and null once it is gone. */
  onTextLayer?: (pageNumber: number, layer: HTMLElement | null) => void
}

/** A page that keeps its size at all times and draws its content only near the visible area. */
export function PdfPageView({
  pdf,
  pageNumber,
  placeholderSize,
  renderWidth,
  scrollRoot,
  inverted,
  onTextLayer,
}: PdfPageViewProps) {
  const [element, setElement] = useState<HTMLDivElement | null>(null)
  const near = useNearViewport(element, scrollRoot)
  const page = usePdfPage(pdf, pageNumber, near)
  const settledWidth = useSettledValue(renderWidth, RENDER_SETTLE_MS)

  const { width, height } = page ?? placeholderSize

  return (
    <div
      ref={setElement}
      data-page-number={pageNumber}
      className="relative isolate flex-none overflow-hidden rounded-xs shadow-sm ring-1 ring-paper-edge"
      style={{ width: renderWidth, aspectRatio: `${width} / ${height}` }}
    >
      <div
        aria-hidden
        className={cn(
          "absolute inset-0 bg-paper",
          inverted && "dark:bg-background"
        )}
      />
      {near && page && (
        <PdfPageLayers
          page={page}
          scale={settledWidth / page.width}
          inverted={inverted}
          onTextLayer={(layer) => onTextLayer?.(pageNumber, layer)}
        />
      )}
    </div>
  )
}

interface PdfPageLayersProps {
  page: PdfPage
  scale: number
  inverted: boolean
  onTextLayer: (layer: HTMLElement | null) => void
}

/** Draws a page and its selectable text, keeping the previous drawing until the new one is ready. */
function PdfPageLayers({
  page,
  scale,
  inverted,
  onTextLayer,
}: PdfPageLayersProps) {
  const { canvasHostRef, textHostRef } = usePdfPageLayers(
    page,
    scale,
    onTextLayer
  )

  return (
    <>
      <div
        ref={canvasHostRef}
        className={cn(
          "absolute inset-0",
          inverted && "dark:hue-rotate-180 dark:invert"
        )}
      />
      {inverted && (
        <div
          aria-hidden
          className="absolute inset-0 hidden bg-background mix-blend-lighten dark:block"
        />
      )}
      <div ref={textHostRef} className="absolute inset-0" />
    </>
  )
}
