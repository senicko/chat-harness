import { useMutation, useQueryClient } from "@tanstack/react-query"

import { createChat, sendMessage } from "@/features/chats/api"
import { chatKeys, messagesQueryOptions } from "@/features/chats/queries"

import { chatTitle } from "../-utils/chat-title"
import { NEW_CHAT_DRAFT, restoreDraft } from "./use-draft"

/** Creates a chat titled after the prompt and sends the prompt to it. */
export function useStartChat() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.send,
    mutationFn: async ({
      prompt,
      revision,
    }: {
      prompt: string
      revision: string
    }) => {
      const chat = await createChat(chatTitle(prompt), revision)

      const clientRequestId = crypto.randomUUID()

      try {
        await sendMessage(chat.id, {
          content: prompt,
          clientRequestId,
          revision,
        })
      } catch {
        const messages = await queryClient
          .query(messagesQueryOptions(chat.id))
          .catch(() => undefined)
        if (!messages?.some((m) => m.clientRequestId === clientRequestId)) {
          restoreDraft(chat.id, prompt)
        }
      }

      return chat
    },
    onError: (_error, { prompt }) => restoreDraft(NEW_CHAT_DRAFT, prompt),
    onSettled: () => queryClient.invalidateQueries({ queryKey: chatKeys.list }),
  })
}
