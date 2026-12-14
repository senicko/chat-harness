import { useMutation, useQueryClient } from "@tanstack/react-query"

import { sendMessage, type ChatId, type Prompt } from "@/features/chats/api"
import { chatKeys, messagesQueryOptions } from "@/features/chats/queries"

import { restoreDraft } from "../../../-hooks/use-draft"

export function useSendMessage(chatId: ChatId) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.send,
    mutationFn: (prompt: Prompt) => sendMessage(chatId, prompt),
    onError: async (_error, prompt) => {
      const messages = await queryClient
        .fetchQuery({
          ...messagesQueryOptions(chatId),
          staleTime: 0,
        })
        .catch(() => undefined)
      if (
        !messages?.some(
          (message) => message.clientRequestId === prompt.clientRequestId
        )
      ) {
        restoreDraft(chatId, prompt.content)
      }
    },
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ]),
  })
}
