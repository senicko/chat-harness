import { queryOptions } from "@tanstack/react-query"
import { sidecar } from "@/integrations/sidecar"

export type Provider = "dmr" | "local" | "custom"

export interface Selection {
  revision: string
  provider: Provider
  endpoint: string
  model: string
  hasKey: boolean
}

export interface LibraryItem extends Selection {
  size: number | null
  status:
    | { state: "ready" | "failed" | "missing" }
    | { state: "downloading"; received: number; total: number }
}

export const inferenceOptions = (chatId?: string) =>
  queryOptions({
    queryKey: ["chats", "inference", chatId ?? "default"] as const,
    queryFn: () => sidecar.request<Selection>("getInference", { chatId }),
  })

export const libraryOptions = queryOptions({
  queryKey: ["chats", "models"] as const,
  queryFn: () => sidecar.request<LibraryItem[]>("listModels"),
  refetchInterval: (query) =>
    query.state.data?.some((item) => item.status.state === "downloading")
      ? 500
      : false,
})

export function newChatModel(ready: Selection[], saved?: Selection) {
  return (
    ready.find((item) => item.revision === saved?.revision) ??
    ready.find((item) => item.provider === "local")
  )
}

export function modelLabel(item: Selection) {
  return item.provider === "local"
    ? item.model.replace(" Instruct", "")
    : item.model
}

export function sourceLabel(item: Selection) {
  if (item.provider === "local") {
    return "llama.cpp"
  }

  if (item.provider === "dmr") {
    return "DMR"
  }

  return new URL(item.endpoint).host
}

export const installModel = (model: string) =>
  sidecar.request("installModel", { model })

export const cancelInstall = (model: string) =>
  sidecar.request("cancelInstall", { model })

export const uninstallModel = (model: string) =>
  sidecar.request("uninstallModel", { model })

export const hideModel = (revision: string) =>
  sidecar.request("hideModel", { revision })

export const chooseModel = (
  revision: string,
  expected: string,
  chatId?: string
) => sidecar.request<Selection>("chooseModel", { revision, expected, chatId })

export function addEndpoint(settings: {
  provider: Provider
  model: string
  endpoint: string
  key?: string
  makeDefault: boolean
}) {
  return sidecar.request<Selection>("addEndpoint", settings)
}

export function updateEndpoint(settings: {
  revision: string
  provider: Provider
  model: string
  endpoint: string
  key?: string
}) {
  return sidecar.request<Selection>("updateEndpoint", settings)
}
