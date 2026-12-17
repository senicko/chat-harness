import { sidecar } from "@/integrations/sidecar"

export type Provider = "local" | "custom" | "openai" | "anthropic"

/** Where a connection runs. Custom is any server with a Chat Completions API. */
export type ConnectionProvider = Exclude<Provider, "local">

export interface Selection {
  revision: string
  provider: Provider
  endpoint: string
  model: string
  hasKey: boolean
}

/** How much a model thinks before it answers. Auto leaves it to the model. */
export type Thinking = "auto" | "off" | "low" | "medium" | "high"

/** An account with a hosted provider or a custom server, holding the key its models share. */
export interface Connection {
  id: string
  provider: ConnectionProvider
  endpoint: string
  hasKey: boolean
}

export interface LibraryItem extends Selection {
  size: number | null
  /** Whether the model picker shows this model before its full list. */
  pinned: boolean
  /** The connection a model of a provider belongs to. */
  connectionId: string | null
  status:
    | { state: "ready" | "missing" }
    | { state: "downloading"; received: number; total: number }
    | { state: "paused"; received: number; total: number }
}

/** The fixed context sizes local models can run with, in tokens. */
export const CONTEXT_SIZES = [8192, 16384, 32768, 65536, 131072] as const

/** The model of a chat, or the default model for new chats without a chat ID. */
export const getInference = (chatId?: string) =>
  sidecar.request<Selection>("getInference", { chatId })

export const getThinking = () => sidecar.request<Thinking>("getThinking")

/** Null means Auto. */
export const getContextSize = () =>
  sidecar.request<number | null>("getContextSize")

export const getExtractionModel = () =>
  sidecar.request<Selection>("getExtractionModel")

/** Local models and the models of connected providers. */
export const listModels = () => sidecar.request<LibraryItem[]>("listModels")

export const installModel = (model: string) =>
  sidecar.request("installModel", { model })

export const pauseModel = (model: string) =>
  sidecar.request("pauseModel", { model })

export const pinModel = (revision: string, pinned: boolean) =>
  sidecar.request("pinModel", { revision, pinned })

export const uninstallModel = (model: string) =>
  sidecar.request("uninstallModel", { model })

/** Removes a model of a provider. Chats that use it keep it. */
export const hideModel = (revision: string) =>
  sidecar.request("hideModel", { revision })

export const chooseModel = (
  revision: string,
  expected: string,
  chatId?: string
) => sidecar.request<Selection>("chooseModel", { revision, expected, chatId })

export const setThinking = (level: Thinking) =>
  sidecar.request<Thinking>("setThinking", { level })

/** Null means Auto. */
export const setContextSize = (tokens: number | null) =>
  sidecar.request<number | null>("setContextSize", { tokens })

export const chooseExtractionModel = (revision: string) =>
  sidecar.request<Selection>("chooseExtractionModel", { revision })

export const listConnections = () =>
  sidecar.request<Connection[]>("listConnections")

/** Connects a provider. OpenAI and Claude use their own API URL, need a key and start with
 * their default models. */
export function addConnection(settings: {
  provider: ConnectionProvider
  endpoint?: string
  key?: string
}) {
  return sidecar.request<Connection>("addConnection", settings)
}

/** Saves a new key or server URL. Without a key the saved key is kept while the URL stays the
 * same. */
export function updateConnection(settings: {
  id: string
  provider: ConnectionProvider
  endpoint?: string
  key?: string
}) {
  return sidecar.request<Connection>("updateConnection", settings)
}

/** Disconnects a provider. Chats that use its models keep them. */
export const removeConnection = (id: string) =>
  sidecar.request("removeConnection", { id })

/** Adds a model ID to a connection, pinned in the model picker. */
export const addModel = (connectionId: string, model: string) =>
  sidecar.request<Selection>("addModel", { connectionId, model })
