import { queryOptions } from "@tanstack/react-query"

import {
  getContextSize,
  getExtractionModel,
  getInference,
  getThinking,
  listConnections,
  listModels,
} from "./api"

export const inferenceKeys = {
  all: ["inference"] as const,
  selections: ["inference", "selection"] as const,
  selection: (chatId?: string) =>
    ["inference", "selection", chatId ?? "default"] as const,
  models: ["inference", "models"] as const,
  connections: ["inference", "connections"] as const,
  extraction: ["inference", "extraction"] as const,
  thinking: ["inference", "thinking"] as const,
  contextSize: ["inference", "context-size"] as const,
  /** Mutation key of adding or editing a connection. */
  saveConnection: ["inference", "save-connection"] as const,
}

/** The model of a chat, or the default model for new chats without a chat ID. */
export function inferenceQueryOptions(chatId?: string) {
  return queryOptions({
    queryKey: inferenceKeys.selection(chatId),
    queryFn: () => getInference(chatId),
  })
}

/** How much models think in chat replies. */
export function thinkingQueryOptions() {
  return queryOptions({
    queryKey: inferenceKeys.thinking,
    queryFn: getThinking,
  })
}

/** How many tokens each local model holds at once. */
export function contextSizeQueryOptions() {
  return queryOptions({
    queryKey: inferenceKeys.contextSize,
    queryFn: getContextSize,
  })
}

/** The model that reads facts from documents. */
export function extractionModelQueryOptions() {
  return queryOptions({
    queryKey: inferenceKeys.extraction,
    queryFn: getExtractionModel,
  })
}

/** Local models and added endpoints, polled while a model downloads. */
export function modelsQueryOptions() {
  return queryOptions({
    queryKey: inferenceKeys.models,
    queryFn: listModels,
    refetchInterval: (query) =>
      query.state.data?.some((item) => item.status.state === "downloading")
        ? 500
        : false,
  })
}

/** Connected providers in the order they were added. */
export function connectionsQueryOptions() {
  return queryOptions({
    queryKey: inferenceKeys.connections,
    queryFn: listConnections,
  })
}
