import { sidecar } from "@/integrations/sidecar"

export type Provider = "local" | "custom"

export interface Selection {
  revision: string
  provider: Provider
  endpoint: string
  model: string
  hasKey: boolean
}

/** How much a model thinks before it answers. Auto leaves it to the model. */
export type Thinking = "auto" | "off" | "low" | "medium" | "high"

export interface LibraryItem extends Selection {
  size: number | null
  /** Whether the model picker offers this model once it is downloaded. */
  available: boolean
  status:
    | { state: "ready" | "missing" }
    | { state: "downloading"; received: number; total: number }
    | { state: "paused"; received: number; total: number }
}

/** The context sizes local models can run with, in tokens. */
export const CONTEXT_SIZES = [8192, 16384, 32768, 65536, 131072] as const

/** The model of a chat, or the default model for new chats without a chat ID. */
export const getInference = (chatId?: string) =>
  sidecar.request<Selection>("getInference", { chatId })

export const getThinking = () => sidecar.request<Thinking>("getThinking")

export const getContextSize = () => sidecar.request<number>("getContextSize")

export const getExtractionModel = () =>
  sidecar.request<Selection>("getExtractionModel")

/** Local models and added endpoints. */
export const listModels = () => sidecar.request<LibraryItem[]>("listModels")

export const installModel = (model: string) =>
  sidecar.request("installModel", { model })

export const pauseModel = (model: string) =>
  sidecar.request("pauseModel", { model })

export const setModelAvailable = (revision: string, available: boolean) =>
  sidecar.request("setModelAvailable", { revision, available })

export const uninstallModel = (model: string) =>
  sidecar.request("uninstallModel", { model })

export const hideModel = (revision: string) =>
  sidecar.request("hideModel", { revision })

export const chooseModel = (
  revision: string,
  expected: string,
  chatId?: string
) => sidecar.request<Selection>("chooseModel", { revision, expected, chatId })

export const setThinking = (level: Thinking) =>
  sidecar.request<Thinking>("setThinking", { level })

export const setContextSize = (tokens: number) =>
  sidecar.request<number>("setContextSize", { tokens })

export const chooseExtractionModel = (revision: string) =>
  sidecar.request<Selection>("chooseExtractionModel", { revision })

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
