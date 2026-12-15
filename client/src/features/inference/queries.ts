import { queryOptions } from "@tanstack/react-query"

import {
  getContextSize,
  getExtractionModel,
  getInference,
  getThinking,
  listModels,
} from "./api"

export const inferenceKeys = {
  all: ["inference"] as const,
  selections: ["inference", "selection"] as const,
  selection: (chatId?: string) =>
    ["inference", "selection", chatId ?? "default"] as const,
  models: ["inference", "models"] as const,
  extraction: ["inference", "extraction"] as const,
  thinking: ["inference", "thinking"] as const,
  contextSize: ["inference", "context-size"] as const,
  /** Mutation key of adding or editing an endpoint. */
  saveEndpoint: ["inference", "save-endpoint"] as const,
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
