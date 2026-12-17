import { useEffect, useEffectEvent, useRef } from "react"

import type { PdfPage } from "@/integrations/pdf"

function release(canvas: Element | null | undefined) {
  if (canvas instanceof HTMLCanvasElement) {
    canvas.width = 0
    canvas.height = 0
  }
}

/**
 * Draws a page and its selectable text at a scale into the elements that take the returned refs,
 * keeping the previous drawing until the new one is ready. Calls onTextLayer with the text once it
 * is laid out and with null once the caller unmounts.
 */
export function usePdfPageLayers(
  page: PdfPage,
  scale: number,
  onTextLayer: (layer: HTMLElement | null) => void
) {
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

  return { canvasHostRef, textHostRef }
}
