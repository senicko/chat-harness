import { useState } from "react"

import type { LibraryItem } from "@/features/inference/api"
import { paginate } from "@/lib/paginate"

export const MODELS_PER_PAGE = 5

export type ModelFilter = "all" | "downloaded" | "missing"

/**
 * Searches, filters and pages a list of models. Changing the search or the filter goes back to
 * the first page.
 */
export function useModelFilter(models: LibraryItem[]) {
  const [query, setSearch] = useState("")
  const [filter, setStatusFilter] = useState<ModelFilter>("all")
  const [page, setPage] = useState(1)

  function setQuery(value: string) {
    setSearch(value)
    setPage(1)
  }

  function setFilter(value: ModelFilter) {
    setStatusFilter(value)
    setPage(1)
  }

  const search = query.trim().toLowerCase()

  const matches = models.filter(
    (item) =>
      (filter === "all" ||
        (item.status.state === "ready") === (filter === "downloaded")) &&
      item.model.toLowerCase().includes(search)
  )

  const shown = paginate(matches, page, MODELS_PER_PAGE)

  return { query, setQuery, filter, setFilter, setPage, matches, shown }
}
