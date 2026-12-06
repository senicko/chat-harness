import { useMutation, useQueryClient } from "@tanstack/react-query"

import { sendMessage, type ChatId } from "@/features/chats/api"
import { chatKeys } from "@/features/chats/queries"

export function useSendMessage(chatId: ChatId) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: (content: string) => sendMessage(chatId, content),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ]),
  })
}
