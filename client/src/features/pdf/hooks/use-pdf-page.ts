import { useEffect, useState } from "react"

import type { PdfDocument, PdfPage } from "@/integrations/pdf"

/** A page of an open document, loaded once enabled and undefined until then. */
export function usePdfPage(
  pdf: PdfDocument,
  pageNumber: number,
  enabled: boolean
) {
  const [page, setPage] = useState<PdfPage>()

  useEffect(() => {
    if (!enabled || page) {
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
  }, [enabled, page, pdf, pageNumber])

  return page
}
