import { useMutation, useQueryClient } from "@tanstack/react-query"

import {
  sendNow,
  stopReply,
  type ChatId,
  type MessageId,
} from "@/features/chats/api"
import { invalidateChanged } from "@/features/chats/changes"
import { invalidateChat } from "@/features/chats/queries"

type ReplyAction =
  | { type: "stop"; replyId: MessageId }
  | {
      type: "sendNow"
      revision: string
      queuedId: MessageId
      expectedReplyId: MessageId | null
    }

/**
 * Stops the running reply or answers a queued prompt next.
 * Both need the running reply ID, and sending now also needs the revision of the chat model.
 */
export function useReplyAction(
  chatId: ChatId,
  replyId: MessageId | undefined,
  revision: string | undefined
) {
  const queryClient = useQueryClient()

  const action = useMutation({
    mutationFn: (action: ReplyAction) =>
      action.type === "stop"
        ? stopReply(chatId, action.replyId)
        : sendNow(
            chatId,
            action.queuedId,
            action.expectedReplyId,
            action.revision
          ),
    onSettled: (_data, _error, action) =>
      action.type === "sendNow"
        ? invalidateChanged(queryClient, "sendNow")
        : invalidateChat(queryClient, chatId),
  })

  return {
    isPending: action.isPending,
    error: action.error,
    reset: action.reset,
    stop:
      replyId === undefined
        ? undefined
        : () => action.mutate({ type: "stop", replyId }),
    sendNow: (queuedId: MessageId) => {
      if (revision === undefined) {
        return
      }

      action.mutate({
        type: "sendNow",
        revision,
        queuedId,
        expectedReplyId: replyId ?? null,
      })
    },
  }
}
