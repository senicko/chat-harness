import { useRef, useState } from "react"

import type { PdfDocument } from "@/integrations/pdf"

import { stepMatch } from "../utils/pdf-search"
import { usePdfSearch } from "./use-pdf-search"

/**
 * Text search in a PDF: the typed query, its matches once typing pauses and the match that is
 * shown. The shown match starts as the first one on or after the page that was visible when the
 * query was typed, and stepping moves it, wrapping around at either end. The active key changes
 * whenever a match should be brought into view. Opening a search that is already open focuses and
 * selects the field that holds the input ref.
 */
export function usePdfFind(pdf: PdfDocument | undefined, page: number) {
  const [search, setSearch] = useState({ open: false, query: "", anchor: 1 })
  const inputRef = useRef<HTMLInputElement>(null)
  const found = usePdfSearch(pdf, search.open ? search.query : "")

  const [lastStep, setLastStep] = useState<{
    query: string
    position: number
    count: number
  }>()

  const stepped = lastStep?.query === found.query ? lastStep : undefined
  const position =
    found.matches.length === 0
      ? undefined
      : (stepped?.position ??
        Math.max(
          0,
          found.matches.findIndex((match) => match.pageNumber >= search.anchor)
        ))
  const activeMatch =
    position === undefined ? undefined : found.matches[position]
  const activeKey =
    activeMatch && `${found.query}:${position}:${stepped?.count ?? 0}`

  const open = () => {
    if (search.open) {
      inputRef.current?.focus()
      inputRef.current?.select()
    } else {
      setSearch({ open: true, query: "", anchor: page })
    }
  }

  const close = () => {
    setSearch({ open: false, query: "", anchor: page })
    setLastStep(undefined)
  }

  const step = (delta: 1 | -1) => {
    if (position === undefined) {
      return
    }

    setLastStep({
      query: found.query,
      position: stepMatch(position, found.matches.length, delta),
      count: (stepped?.count ?? 0) + 1,
    })
  }

  const setQuery = (query: string) =>
    setSearch({ ...search, query, anchor: page })

  return {
    isOpen: search.open,
    /** The query as typed. */
    query: search.query,
    inputRef,
    /** The query the matches belong to. */
    matchedQuery: found.query,
    matches: found.matches,
    /** True while the matches of the typed query are not known yet. */
    pending: found.pending,
    /** Index of the shown match, undefined when there is none. */
    position,
    activeMatch,
    activeKey,
    open,
    close,
    /** Shows the next match, or the previous one for -1. */
    step,
    setQuery,
  }
}
