import { useEffect, useState } from "react"

import type { PdfDocument } from "@/integrations/pdf"

import { pageMatches, searchPattern, type PdfMatch } from "../utils/pdf-search"
import { useSettledValue } from "./use-settled-value"

const SEARCH_SETTLE_MS = 150

const NO_MATCHES: PdfMatch[] = []

/** Page texts of each open document, read once and kept while the document lives. */
const pageTexts = new WeakMap<PdfDocument, Map<number, Promise<string>>>()

function pageText(pdf: PdfDocument, pageNumber: number) {
  let texts = pageTexts.get(pdf)

  if (!texts) {
    texts = new Map()
    pageTexts.set(pdf, texts)
  }

  let text = texts.get(pageNumber)

  if (!text) {
    const cache = texts

    text = pdf.pageText(pageNumber)
    text.catch(() => cache.delete(pageNumber))
    texts.set(pageNumber, text)
  }

  return text
}

/**
 * The matches of a query in every page of a document, once typing pauses.
 * The returned query is the one the matches belong to.
 */
export function usePdfSearch(pdf: PdfDocument | undefined, query: string) {
  const settled = useSettledValue(query, SEARCH_SETTLE_MS)
  const [result, setResult] = useState<{
    pdf: PdfDocument
    query: string
    matches: PdfMatch[]
  }>()

  useEffect(() => {
    const pattern = searchPattern(settled)

    if (!pdf || !pattern) {
      return
    }

    let active = true

    Promise.all(
      Array.from({ length: pdf.pageCount }, (_, index) =>
        pageText(pdf, index + 1)
      )
    ).then(
      (texts) => {
        if (active) {
          setResult({
            pdf,
            query: settled,
            matches: pageMatches(texts, pattern),
          })
        }
      },
      (error: unknown) => console.error(error)
    )

    return () => {
      active = false
    }
  }, [pdf, settled])

  const searching = searchPattern(query) !== undefined
  const done = result?.pdf === pdf && result?.query === settled

  return {
    query: settled,
    matches: searching && done ? result.matches : NO_MATCHES,
    pending: searching && (!done || settled !== query),
  }
}
