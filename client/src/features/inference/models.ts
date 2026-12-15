import type { LibraryItem, Selection } from "./api"

/** Returns the models the picker offers: downloaded and switched on in Settings. */
export function pickable(library: LibraryItem[] = []) {
  return library.filter(
    (item) => item.available && item.status.state === "ready"
  )
}

/** The saved model while it is ready, otherwise the first local model. */
export function newChatModel(ready: Selection[], saved?: Selection) {
  return (
    ready.find((item) => item.revision === saved?.revision) ??
    ready.find((item) => item.provider === "local")
  )
}

/** The model name, without the Instruct suffix of local models. */
export function modelLabel(item: Selection) {
  return item.provider === "local"
    ? item.model.replace(" Instruct", "")
    : item.model
}

/** Where a model runs, llama.cpp for local models or the host of its endpoint. */
export function sourceLabel(item: Selection) {
  if (item.provider === "local") {
    return "llama.cpp"
  }

  return new URL(item.endpoint).host
}
