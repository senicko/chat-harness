import type { ConnectionProvider, LibraryItem, Selection } from "./api"

/** Names of the providers a connection can use. */
export const PROVIDER_NAMES: Record<ConnectionProvider, string> = {
  custom: "Local server",
  openai: "OpenAI",
  anthropic: "Claude",
}

/** Returns the models that can be picked: local models once downloaded and every model of a
 * connected provider. */
export function pickable(library: LibraryItem[] = []) {
  return library.filter((item) => item.status.state === "ready")
}

/** The pickable models the picker shows before its full list. */
export function pinned(library: LibraryItem[] = []) {
  return pickable(library).filter((item) => item.pinned)
}

/** The saved model while it is ready, otherwise the first local model. */
export function newChatModel(ready: Selection[], saved?: Selection) {
  return (
    ready.find((item) => item.revision === saved?.revision) ??
    ready.find((item) => item.provider === "local")
  )
}

/** Where a model runs, llama.cpp for local models, the hosted provider, or the host of a
 * custom endpoint. */
export function sourceLabel(item: Pick<Selection, "provider" | "endpoint">) {
  switch (item.provider) {
    case "local":
      return "llama.cpp"
    case "openai":
      return "OpenAI"
    case "anthropic":
      return "Anthropic"
    case "custom":
      return new URL(item.endpoint).host
  }
}

/** Groups models by where they run, keeping the order of their first appearance. */
export function groupBySource<T extends Selection>(models: T[]) {
  const groups = new Map<string, T[]>()

  for (const item of models) {
    const label = sourceLabel(item)

    groups.set(label, [...(groups.get(label) ?? []), item])
  }

  return [...groups].map(([label, items]) => ({ label, items }))
}

/** The text a model search matches: its model ID and source. */
export function searchText(item: Selection) {
  return [item.model, sourceLabel(item)].join(" ")
}

/** Models whose model ID or source contains the query, ignoring case. */
export function searchModels<T extends Selection>(models: T[], query: string) {
  const needle = query.trim().toLowerCase()

  return models.filter((item) =>
    searchText(item).toLowerCase().includes(needle)
  )
}

/** The models the picker lists before its full list: the pinned models, led by the selected
 * model when it is not pinned. */
export function pickerShortList<T extends Selection>(
  pinnedModels: T[],
  selection?: T
): T[] {
  if (
    !selection ||
    pinnedModels.some((item) => item.revision === selection.revision)
  ) {
    return pinnedModels
  }

  return [selection, ...pinnedModels]
}
