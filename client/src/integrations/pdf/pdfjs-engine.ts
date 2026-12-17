import type { PDFDocumentProxy, PDFPageProxy } from "pdfjs-dist"
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url"

import type { PdfEngine, PdfOutlineItem, PdfPage } from "./pdf-engine"
import "./pdfjs-text-layer.css"

const MAX_CANVAS_PIXELS = 2 ** 25

async function loadPdfjs() {
  const pdfjs = await import("pdfjs-dist")

  pdfjs.GlobalWorkerOptions.workerSrc = workerUrl

  return pdfjs
}

/** Waits for a PDF.js task and rejects with the abort reason once the signal aborts. */
async function untilAborted<T>(
  task: Promise<T>,
  signal: AbortSignal,
  cancel: () => void
) {
  signal.throwIfAborted()

  signal.addEventListener("abort", cancel, { once: true })

  try {
    return await task
  } catch (error) {
    signal.throwIfAborted()

    throw error
  } finally {
    signal.removeEventListener("abort", cancel)
  }
}

type PdfjsOutline = Awaited<ReturnType<PDFDocumentProxy["getOutline"]>>

async function destinationPage(
  pdf: PDFDocumentProxy,
  dest: PdfjsOutline[number]["dest"]
) {
  const explicit =
    typeof dest === "string" ? await pdf.getDestination(dest) : dest
  const target: unknown = explicit?.[0]

  if (typeof target === "number") {
    return target + 1
  }

  if (target && typeof target === "object" && "num" in target) {
    return (
      (await pdf.getPageIndex(
        target as Parameters<PDFDocumentProxy["getPageIndex"]>[0]
      )) + 1
    )
  }

  return undefined
}

async function pdfjsOutline(
  pdf: PDFDocumentProxy,
  items: PdfjsOutline
): Promise<PdfOutlineItem[]> {
  return Promise.all(
    items.map(async (item) => ({
      title: item.title,
      pageNumber: await destinationPage(pdf, item.dest).catch(() => undefined),
      items: await pdfjsOutline(pdf, item.items as PdfjsOutline),
    }))
  )
}

function pdfjsPage(page: PDFPageProxy): PdfPage {
  const { width, height } = page.getViewport({ scale: 1 })

  return {
    width,
    height,

    render(canvas, { scale, signal }) {
      const full = page.getViewport({ scale: scale * devicePixelRatio })
      const fit = Math.min(
        1,
        Math.sqrt(MAX_CANVAS_PIXELS / (full.width * full.height))
      )
      const viewport = page.getViewport({
        scale: scale * devicePixelRatio * fit,
      })

      canvas.width = Math.floor(viewport.width)
      canvas.height = Math.floor(viewport.height)

      const task = page.render({ canvas, viewport })

      return untilAborted(task.promise, signal, () => task.cancel())
    },

    async renderText(container, { scale, signal }) {
      const { TextLayer } = await loadPdfjs()
      const viewport = page.getViewport({ scale })

      container.classList.add("textLayer")
      container.style.setProperty(
        "--total-scale-factor",
        String(scale * viewport.userUnit)
      )

      const layer = new TextLayer({
        textContentSource: page.streamTextContent({
          includeMarkedContent: true,
          disableNormalization: true,
        }),
        container,
        viewport,
      })

      await untilAborted(layer.render(), signal, () => layer.cancel())

      // Keeps a drag that leaves the text runs selecting within this page.
      const end = document.createElement("div")

      end.className = "endOfContent"
      container.append(end)

      container.addEventListener(
        "mousedown",
        () => container.classList.add("selecting"),
        { signal }
      )
      document.addEventListener(
        "mouseup",
        () => container.classList.remove("selecting"),
        { signal }
      )
    },
  }
}

export const pdfjsEngine: PdfEngine = {
  async open(file) {
    const pdfjs = await loadPdfjs()

    const task = pdfjs.getDocument({
      data: new Uint8Array(await file.arrayBuffer()),
    })

    let pdf: PDFDocumentProxy

    try {
      pdf = await task.promise
    } catch (error) {
      await task.destroy()

      throw error
    }

    return {
      pageCount: pdf.numPages,
      page: async (pageNumber) => pdfjsPage(await pdf.getPage(pageNumber)),
      pageText: async (pageNumber) => {
        const page = await pdf.getPage(pageNumber)
        const content = await page.getTextContent({
          includeMarkedContent: true,
          disableNormalization: true,
        })

        return content.items
          .map((item) =>
            "str" in item ? item.str + (item.hasEOL ? "\n" : "") : ""
          )
          .join("")
      },
      outline: async () => pdfjsOutline(pdf, (await pdf.getOutline()) ?? []),
      destroy: () => task.destroy(),
    }
  },
}
