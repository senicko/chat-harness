import { useMutation, useQueryClient } from "@tanstack/react-query"

import { createChat, sendMessage } from "@/features/chats/api"
import { chatKeys } from "@/features/chats/queries"

import { chatTitle } from "../-utils/chat-title"
import { NEW_CHAT_DRAFT, restoreDraft } from "./use-draft"

/** Creates a chat titled after the prompt and sends the prompt to it. */
export function useStartChat() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.send,
    mutationFn: async (prompt: string) => {
      const chat = await createChat(chatTitle(prompt))
      await sendMessage(chat.id, {
        content: prompt,
        clientRequestId: crypto.randomUUID(),
      })

      return chat
    },
    onError: (_error, prompt) => restoreDraft(NEW_CHAT_DRAFT, prompt),
    onSettled: () => queryClient.invalidateQueries({ queryKey: chatKeys.list }),
  })
}
