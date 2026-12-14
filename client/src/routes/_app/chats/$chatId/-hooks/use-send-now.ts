import { useMutation, useQueryClient } from "@tanstack/react-query"

import { sendNow, type ChatId, type MessageId } from "@/features/chats/api"
import { chatKeys } from "@/features/chats/queries"

interface SendNowRequest {
  queuedId: MessageId
  expectedReplyId: MessageId | null
}

export function useSendNow(chatId: ChatId) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.sendNow,
    mutationFn: ({ queuedId, expectedReplyId }: SendNowRequest) =>
      sendNow(chatId, queuedId, expectedReplyId),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ]),
  })
}
