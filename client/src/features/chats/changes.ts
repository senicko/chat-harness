import type { QueryClient, QueryKey } from "@tanstack/react-query"

import { attachmentKeys } from "@/features/attachments/queries"
import { inferenceKeys } from "@/features/inference/queries"

import { chatKeys } from "./queries"

const chatLists = [chatKeys.list, chatKeys.archived]
const sendKeys = [chatKeys.list, chatKeys.allMessages, inferenceKeys.selections]

const changedKeysByMethod = new Map<string, QueryKey[]>([
  ["createChat", chatLists],
  ["archiveChat", chatLists],
  ["restoreChat", chatLists],
  ["deleteChat", [...chatLists, attachmentKeys.all]],
  ["sendMessage", sendKeys],
  ["sendNow", sendKeys],
  ["addConnection", [inferenceKeys.all]],
  ["updateConnection", [inferenceKeys.all]],
  ["removeConnection", [inferenceKeys.all]],
  ["addModel", [inferenceKeys.all]],
  ["chooseModel", [inferenceKeys.all]],
  ["chooseExtractionModel", [inferenceKeys.all]],
  ["setThinking", [inferenceKeys.thinking]],
  ["setContextSize", [inferenceKeys.contextSize]],
  ["hideModel", [inferenceKeys.all]],
  ["installModel", [inferenceKeys.all]],
  ["pauseModel", [inferenceKeys.all]],
  ["uninstallModel", [inferenceKeys.all]],
  ["pinModel", [inferenceKeys.all]],
  ["attachDocument", [attachmentKeys.all]],
  ["relinkAttachment", [attachmentKeys.all]],
  ["detachAttachment", [attachmentKeys.all]],
  ["indexDocument", [attachmentKeys.all]],
  ["saveReadingPosition", [attachmentKeys.all]],
])

/**
 * Query keys whose data an engine method changed.
 * Every engine query when the method is null or unknown.
 */
export function changedQueryKeys(method: string | null): QueryKey[] {
  return (
    (method !== null && changedKeysByMethod.get(method)) || [
      chatKeys.all,
      attachmentKeys.all,
      inferenceKeys.all,
    ]
  )
}

/** Invalidates the queries the engine methods changed and resolves once active ones have refetched. */
export function invalidateChanged(
  queryClient: QueryClient,
  ...methods: string[]
) {
  const queryKeys = new Map(
    methods
      .flatMap((method) => changedQueryKeys(method))
      .map((queryKey) => [JSON.stringify(queryKey), queryKey])
  )

  return Promise.all(
    [...queryKeys.values()].map((queryKey) =>
      queryClient.invalidateQueries({ queryKey })
    )
  )
}
