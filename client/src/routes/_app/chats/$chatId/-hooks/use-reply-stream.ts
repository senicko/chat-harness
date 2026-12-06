import { useEffect, useState } from "react"
import { useQueryClient } from "@tanstack/react-query"

import {
  replyEventsUrl,
  type ChatId,
  type MessageId,
  type ReplyDelta,
} from "@/features/chats/api"
import { chatKeys, messagesQueryOptions } from "@/features/chats/queries"

export interface StreamedReply {
  content: string
  reasoning: string
}

const EMPTY_REPLY: StreamedReply = { content: "", reasoning: "" }

/** Follows the event stream of a generating reply and returns what it streamed so far. */
export function useReplyStream(
  chatId: ChatId,
  replyId: MessageId | undefined
): StreamedReply {
  const queryClient = useQueryClient()
  const [streamed, setStreamed] = useState<
    StreamedReply & { replyId: MessageId }
  >()

  useEffect(() => {
    if (!replyId) {
      return
    }

    const source = new EventSource(replyEventsUrl(chatId, replyId))
    let reply = EMPTY_REPLY

    const refresh = () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ])

    const append = (field: keyof StreamedReply) => (event: MessageEvent) => {
      const { text } = JSON.parse(event.data as string) as ReplyDelta
      reply = { ...reply, [field]: reply[field] + text }
      setStreamed({ ...reply, replyId })
    }

    source.addEventListener("reasoning", append("reasoning"))
    source.addEventListener("delta", append("content"))

    source.addEventListener("finished", () => {
      source.close()
      queryClient.setQueryData(
        messagesQueryOptions(chatId).queryKey,
        (messages) =>
          messages?.map((message) =>
            message.id === replyId
              ? { ...message, ...reply, status: "completed" as const }
              : message
          )
      )
      void refresh()
    })

    source.addEventListener("failed", () => {
      source.close()
      void refresh()
    })

    // EventSource reconnects by itself unless the server rejected the stream.
    source.addEventListener("error", () => {
      if (source.readyState === EventSource.CLOSED) {
        void refresh()
      }
    })

    return () => source.close()
  }, [chatId, replyId, queryClient])

  return streamed && streamed.replyId === replyId
    ? { content: streamed.content, reasoning: streamed.reasoning }
    : EMPTY_REPLY
}
