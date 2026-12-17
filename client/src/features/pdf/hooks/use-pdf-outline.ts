import { useEffect, useState } from "react"

import type { PdfDocument, PdfOutlineItem } from "@/integrations/pdf"

const NO_OUTLINE: PdfOutlineItem[] = []

/** Table of contents of an open document, empty while it loads or when the PDF has none. */
export function usePdfOutline(pdf: PdfDocument | undefined) {
  const [outline, setOutline] = useState<{
    pdf: PdfDocument
    items: PdfOutlineItem[]
  }>()

  useEffect(() => {
    if (!pdf) {
      return
    }

    let active = true

    pdf.outline().then(
      (items) => {
        if (active) {
          setOutline({ pdf, items })
        }
      },
      (error: unknown) => console.error(error)
    )

    return () => {
      active = false
    }
  }, [pdf])

  return outline && outline.pdf === pdf ? outline.items : NO_OUTLINE
}
