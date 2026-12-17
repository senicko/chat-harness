import { useEffect, useState } from "react"

import { pdfEngine, type PdfDocument } from "@/integrations/pdf"

type PdfDocumentState =
  | { status: "loading" }
  | {
      status: "ready"
      document: PdfDocument
      /** Size of the first page in PDF points, used for pages that have not loaded yet. */
      pageSize: { width: number; height: number }
    }
  | { status: "error"; error: unknown }

/** Opens a PDF file and destroys it when the file changes or the caller unmounts. */
export function usePdfDocument(file: Blob): PdfDocumentState {
  const [opened, setOpened] = useState<{
    file: Blob
    result: PdfDocumentState
  }>()

  useEffect(() => {
    let active = true
    let pdf: PdfDocument | undefined

    const open = async () => {
      pdf = await pdfEngine.open(file)

      if (!active) {
        await pdf.destroy()

        return
      }

      const { width, height } = await pdf.page(1)

      if (active) {
        setOpened({
          file,
          result: {
            status: "ready",
            document: pdf,
            pageSize: { width, height },
          },
        })
      }
    }

    open().catch((error: unknown) => {
      if (active) {
        setOpened({ file, result: { status: "error", error } })
      }
    })

    return () => {
      active = false

      pdf?.destroy().catch((error: unknown) => console.error(error))
    }
  }, [file])

  return opened?.file === file ? opened.result : { status: "loading" }
}
