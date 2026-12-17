import { useEffect, useEffectEvent, useLayoutEffect, useRef } from "react"

import type { ReadingPosition } from "@/features/attachments/api"
import type { PdfDocument } from "@/integrations/pdf"

import {
  COLUMN_PADDING,
  positionAt,
  rowOf,
  scrollToPage,
} from "../utils/pdf-view"

interface PdfScrollOptions {
  scroller: HTMLElement | null
  /** The element whose children are the rows of pages. */
  column: HTMLElement | null
  /** The open document, undefined until it can be shown. */
  pdf: PdfDocument | undefined
  /** Width of a drawn page, undefined until the room for the pages is known. */
  pageWidth: number | undefined
  spread: boolean
  /** Scrolls to the page once it can be shown. A new request number scrolls again. */
  goTo?: { page: number; request: number }
  /** Called once the requested page has been scrolled to. */
  onGoToShown?: () => void
  /** Where to open the document, unless a page is requested. */
  initialPosition?: ReadingPosition
  /** Receives where the view starts each time it scrolls. */
  onPositionChange?: (position: ReadingPosition) => void
}

/**
 * Scrolling of the pages of a PDF. Keeps the same spot in view when the pages change size or
 * layout, opens the document at its initial position and shows each requested page once. Returns
 * the scroll handler of the scroller and a function that scrolls to a page.
 */
export function usePdfScroll({
  scroller,
  column,
  pdf,
  pageWidth,
  spread,
  goTo,
  onGoToShown,
  initialPosition,
  onPositionChange,
}: PdfScrollOptions) {
  const anchor = useRef({ x: 0.5, y: 0 })
  const restored = useRef(false)

  const goToPage = (pageNumber: number) =>
    scrollToPage(scroller, column, pageNumber, spread)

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

    if (pdf && column.children.length > 0) {
      onPositionChange?.(
        positionAt(
          column.children.length,
          (index) => {
            const row = column.children[index] as HTMLElement

            return { top: row.offsetTop, height: row.offsetHeight }
          },
          scrollTop + COLUMN_PADDING,
          spread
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
  }, [scroller, pageWidth, spread])

  const restorePosition = useEffectEvent((pageCount: number) => {
    if (!initialPosition || goTo !== undefined) {
      return
    }

    const row =
      column?.children[rowOf(Math.min(initialPosition.page, pageCount), spread)]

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
    if (!pdf || pageWidth === undefined || restored.current) {
      return
    }

    restored.current = true

    restorePosition(pdf.pageCount)
  }, [pdf, pageWidth])

  const showRequestedPage = useEffectEvent(
    (page: number, pageCount: number) => {
      goToPage(Math.min(page, pageCount))

      onGoToShown?.()
    }
  )

  useEffect(() => {
    if (!goTo || !pdf || pageWidth === undefined) {
      return
    }

    showRequestedPage(goTo.page, pdf.pageCount)
  }, [goTo, pdf, pageWidth])

  return { onScroll, goToPage }
}
