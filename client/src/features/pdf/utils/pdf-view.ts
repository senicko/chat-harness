import type { PdfOutlineItem } from "@/integrations/pdf"

/** How pages are laid out. A zoom of 1 fits the pages to the available width. */
export interface PdfView {
  zoom: number
  spread: boolean
  /** Shows pages as light content on dark paper while the system uses dark mode. */
  invert: boolean
}

export const DEFAULT_PDF_VIEW: PdfView = {
  zoom: 1,
  spread: false,
  invert: true,
}

export const MIN_ZOOM = 0.5
export const MAX_ZOOM = 4

/** Space between the column of pages and the edges of its scroll container, in CSS pixels. */
export const COLUMN_PADDING = 16

const MAX_PAGE_WIDTH = 960
const MAX_SPREAD_WIDTH = 1600
const PAGE_GAP = 16

const ZOOM_STEPS = [0.5, 0.67, 0.75, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4]

const EPSILON = 0.001

export function clampZoom(zoom: number) {
  return Math.min(Math.max(zoom, MIN_ZOOM), MAX_ZOOM)
}

/** The next preset zoom above the current one. */
export function zoomIn(zoom: number) {
  return ZOOM_STEPS.find((step) => step > zoom + EPSILON) ?? MAX_ZOOM
}

/** The next preset zoom below the current one. */
export function zoomOut(zoom: number) {
  return ZOOM_STEPS.findLast((step) => step < zoom - EPSILON) ?? MIN_ZOOM
}

/**
 * Width of a page in CSS pixels for the room the pages have. At a zoom of 1 a page, or the two
 * pages of a spread with the gap between them, fills the room up to a maximum.
 */
export function pageWidth(available: number, view: PdfView) {
  return view.spread
    ? ((Math.min(available, MAX_SPREAD_WIDTH) - PAGE_GAP) / 2) * view.zoom
    : Math.min(available, MAX_PAGE_WIDTH) * view.zoom
}

/** Index of the row that holds a page. Pages are numbered from 1. */
export function rowOf(pageNumber: number, spread: boolean) {
  return spread ? Math.floor((pageNumber - 1) / 2) : pageNumber - 1
}

/** Scrolls to the top of the row that holds a page. Does nothing while the scroller or the row is missing. */
export function scrollToPage(
  scroller: HTMLElement | null,
  column: HTMLElement | null,
  pageNumber: number,
  spread: boolean
) {
  const row = column?.children[rowOf(pageNumber, spread)]

  if (scroller && row instanceof HTMLElement) {
    scroller.scrollTo({ top: row.offsetTop - COLUMN_PADDING })
  }
}

/** Page numbers grouped into rows of one, or of two in a spread. */
export function pageRows(pageCount: number, spread: boolean) {
  const size = spread ? 2 : 1
  const rows: number[][] = []

  for (let first = 1; first <= pageCount; first += size) {
    rows.push(
      Array.from(
        { length: Math.min(size, pageCount - first + 1) },
        (_, index) => first + index
      )
    )
  }

  return rows
}

/**
 * The last entry, in reading order, that starts at or before the given page.
 * Before that, a leading entry without a page, such as a cover, when there is one.
 */
export function activeOutlineItem(items: PdfOutlineItem[], page: number) {
  let active: PdfOutlineItem | undefined

  const visit = (entries: PdfOutlineItem[]) => {
    for (const entry of entries) {
      if (entry.pageNumber !== undefined && entry.pageNumber <= page) {
        active = entry
      }

      visit(entry.items)
    }
  }

  visit(items)

  const [first] = items

  return active ?? (first?.pageNumber === undefined ? first : undefined)
}

/**
 * The reading position at a height in the column of page rows: the first page of the row there
 * and how far down that row it is. Rows are given by index, in order, by their top and height.
 */
export function positionAt(
  rowCount: number,
  row: (index: number) => { top: number; height: number },
  y: number,
  spread: boolean
) {
  let low = 0
  let high = rowCount - 1

  while (low < high) {
    const middle = Math.floor((low + high) / 2)
    const { top, height } = row(middle)

    if (top + height <= y) {
      low = middle + 1
    } else {
      high = middle
    }
  }

  const { top, height } = row(low)
  const offset = height > 0 ? (y - top) / height : 0

  return {
    page: spread ? low * 2 + 1 : low + 1,
    offset: Math.min(1, Math.max(0, offset)),
  }
}
