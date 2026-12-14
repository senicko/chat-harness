import { useMutation, useQueryClient } from "@tanstack/react-query"

import {
  sendNow,
  stopReply,
  type ChatId,
  type MessageId,
} from "@/features/chats/api"
import { chatKeys } from "@/features/chats/queries"

type ReplyAction =
  | { type: "stop"; replyId: MessageId }
  | {
      type: "sendNow"
      revision: string
      queuedId: MessageId
      expectedReplyId: MessageId | null
    }

export function useReplyAction(chatId: ChatId) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.replyAction,
    mutationFn: (action: ReplyAction) =>
      action.type === "stop"
        ? stopReply(chatId, action.replyId)
        : sendNow(
            chatId,
            action.queuedId,
            action.expectedReplyId,
            action.revision
          ),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ]),
  })
}
