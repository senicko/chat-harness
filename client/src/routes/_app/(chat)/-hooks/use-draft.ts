import { useSyncExternalStore } from "react"
import type { QueryClient } from "@tanstack/react-query"

import type { ChatId, Prompt } from "@/features/chats/api"
import { messagesQueryOptions } from "@/features/chats/queries"
import { createStore } from "@/lib/store"

/** Draft key of the new chat page. */
export const NEW_CHAT_DRAFT = "new"

const drafts = createStore<ReadonlyMap<string, string>>(new Map())

function setDraft(key: string, value: string) {
  const next = new Map(drafts.get())

  if (value === "") {
    next.delete(key)
  } else {
    next.set(key, value)
  }

  drafts.set(next)
}

/** The unsent prompt of a chat, kept in memory while the app runs. */
export function useDraft(key: string) {
  const draft = useSyncExternalStore(
    drafts.subscribe,
    () => drafts.get().get(key) ?? ""
  )

  return [draft, (value: string) => setDraft(key, value)] as const
}

/** Puts a prompt that failed to send back into its draft unless the user typed a new one. */
export function restoreDraft(key: string, prompt: string) {
  if (!drafts.get().has(key)) {
    setDraft(key, prompt)
  }
}

/** Puts a prompt that failed to send back into the chat draft unless the engine saved it anyway. */
export async function restoreUnsentPrompt(
  queryClient: QueryClient,
  chatId: ChatId,
  prompt: Pick<Prompt, "content" | "clientRequestId">
) {
  const messages = await queryClient
    .query({ ...messagesQueryOptions(chatId), staleTime: 0 })
    .catch(() => undefined)

  if (
    !messages?.some(
      (message) => message.clientRequestId === prompt.clientRequestId
    )
  ) {
    restoreDraft(chatId, prompt.content)
  }
}
