import { useMutation, useQueryClient } from "@tanstack/react-query"

import { sendMessage, type ChatId } from "@/features/chats/api"
import { chatKeys } from "@/features/chats/queries"

import { restoreDraft } from "../../../-hooks/use-draft"

export function useSendMessage(chatId: ChatId) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.send,
    mutationFn: (content: string) => sendMessage(chatId, content),
    onError: (_error, content) => restoreDraft(chatId, content),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ]),
  })
}
