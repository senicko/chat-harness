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
  const [state, setState] = useState<{
    file: Blob
    state: PdfDocumentState
  }>()

  useEffect(() => {
    let active = true
    let opened: PdfDocument | undefined

    const open = async () => {
      opened = await pdfEngine.open(file)

      if (!active) {
        await opened.destroy()

        return
      }

      const { width, height } = await opened.page(1)

      if (active) {
        setState({
          file,
          state: {
            status: "ready",
            document: opened,
            pageSize: { width, height },
          },
        })
      }
    }

    open().catch((error: unknown) => {
      if (active) {
        setState({ file, state: { status: "error", error } })
      }
    })

    return () => {
      active = false

      opened?.destroy().catch((error: unknown) => console.error(error))
    }
  }, [file])

  return state?.file === file ? state.state : { status: "loading" }
}
