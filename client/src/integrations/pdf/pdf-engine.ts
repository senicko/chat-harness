export interface PdfEngine {
  /** Parses a PDF. The document holds parser resources until destroyed. */
  open(file: Blob): Promise<PdfDocument>
}

export interface PdfDocument {
  readonly pageCount: number
  /** Loads a page by its 1 based number. */
  page(pageNumber: number): Promise<PdfPage>
  /**
   * The text of a page as its text layer lays it out: each run in order,
   * with a newline where a line ends.
   */
  pageText(pageNumber: number): Promise<string>
  /** The table of contents the PDF embeds, empty when it has none. */
  outline(): Promise<PdfOutlineItem[]>
  /** Releases the document. Pages and pending renders stop working. */
  destroy(): Promise<void>
}

export interface PdfOutlineItem {
  title: string
  /** Missing when the entry points outside the document, for example to a web link. */
  pageNumber?: number
  items: PdfOutlineItem[]
}

export interface PdfRenderOptions {
  /** CSS pixels per PDF point. */
  scale: number
  signal: AbortSignal
}

export interface PdfPage {
  /** Size in PDF points, rotation applied. */
  readonly width: number
  readonly height: number
  /**
   * Draws the page into a canvas sized to the scale times the device pixel ratio,
   * at a lower resolution when that canvas would exceed 2^25 pixels.
   * Rejects when the signal aborts.
   */
  render(canvas: HTMLCanvasElement, options: PdfRenderOptions): Promise<void>
  /**
   * Fills an empty element with transparent, selectable text laid over the drawn page.
   * Rejects when the signal aborts, which also detaches its selection listeners.
   */
  renderText(container: HTMLElement, options: PdfRenderOptions): Promise<void>
}
