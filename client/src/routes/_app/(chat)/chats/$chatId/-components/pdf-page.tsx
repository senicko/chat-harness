import { useEffect, useEffectEvent, useRef, useState } from "react"

import type { PdfDocument, PdfPage } from "@/integrations/pdf"
import { cn } from "@/lib/utils"

import { useNearViewport } from "../-hooks/use-near-viewport"
import { useSettledValue } from "../-hooks/use-settled-value"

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
  const [page, setPage] = useState<PdfPage>()
  const near = useNearViewport(element, scrollRoot)
  const settledWidth = useSettledValue(renderWidth, RENDER_SETTLE_MS)

  useEffect(() => {
    if (!near || page) {
      return
    }

    let active = true

    pdf.page(pageNumber).then(
      (loaded) => {
        if (active) {
          setPage(loaded)
        }
      },
      (error: unknown) => {
        if (active) {
          console.error(error)
        }
      }
    )

    return () => {
      active = false
    }
  }, [near, page, pdf, pageNumber])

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

function release(canvas: Element | null | undefined) {
  if (canvas instanceof HTMLCanvasElement) {
    canvas.width = 0
    canvas.height = 0
  }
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
  const canvasHostRef = useRef<HTMLDivElement>(null)
  const textHostRef = useRef<HTMLDivElement>(null)
  const textReady = useEffectEvent(onTextLayer)

  useEffect(() => {
    const canvasHost = canvasHostRef.current
    const textHost = textHostRef.current
    if (!canvasHost || !textHost) {
      return
    }

    const controller = new AbortController()
    const options = { scale, signal: controller.signal }

    const canvas = document.createElement("canvas")
    const text = document.createElement("div")

    canvas.className = "block size-full"

    const ignoreAbort = (error: unknown) => {
      if (!controller.signal.aborted) {
        console.error(error)
      }
    }

    page.render(canvas, options).then(() => {
      const previous = canvasHost.firstElementChild

      canvasHost.replaceChildren(canvas)
      release(previous)
    }, ignoreAbort)

    page.renderText(text, options).then(() => {
      textHost.replaceChildren(text)
      textReady(text)
    }, ignoreAbort)

    return () => {
      controller.abort()

      if (canvas.parentElement !== canvasHost) {
        release(canvas)
      }
    }
  }, [page, scale])

  useEffect(() => {
    const canvasHost = canvasHostRef.current

    return () => {
      release(canvasHost?.firstElementChild)
      textReady(null)
    }
  }, [])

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
