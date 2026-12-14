import { useEffect, useState } from "react"
import { useQueryClient } from "@tanstack/react-query"

import {
  replyEventsUrl,
  type ChatId,
  type MessageId,
  type ReplyDelta,
  type ToolActivity,
  type MessagePart,
} from "@/features/chats/api"
import { chatKeys } from "@/features/chats/queries"

import {
  appendPart,
  emptyReply,
  type StreamedReply,
} from "../-utils/reply-parts"

/**
 * Reconstructs the ordered timeline from live or replayed events.
 * Refreshes saved history on completion, failure or permanent disconnection.
 */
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

    let source: EventSource
    let retry: ReturnType<typeof setTimeout> | undefined
    let attempts = 0

    const refresh = () => {
      return Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ])
    }

    const connect = () => {
      source = new EventSource(replyEventsUrl(chatId, replyId))
      let reply = emptyReply

      const append = (part: MessagePart) => {
        reply = appendPart(reply, part)
        setStreamed({ ...reply, replyId })
      }

      const appendText = (type: "text" | "reasoning") => {
        return (event: MessageEvent) => {
          const { text } = JSON.parse(event.data as string) as ReplyDelta
          append({ type, text })
        }
      }

      source.addEventListener("reasoning", appendText("reasoning"))
      source.addEventListener("delta", appendText("text"))
      source.addEventListener("tool", (event) => {
        const { id, name, status, result } = JSON.parse(
          event.data as string
        ) as ToolActivity
        append({ type: "tool", id, name, status, result })
      })

      const close = () => {
        source.close()
        void refresh()
      }
      source.addEventListener("finished", close)
      source.addEventListener("failed", close)
      source.addEventListener("interrupted", close)

      source.addEventListener("error", () => {
        if (source.readyState === EventSource.CLOSED) {
          void refresh()
          if (attempts < 4) {
            retry = setTimeout(connect, 250 * 2 ** attempts)
            attempts += 1
          }
        }
      })
    }

    connect()
    return () => {
      clearTimeout(retry)
      source.close()
    }
  }, [chatId, replyId, queryClient])

  return streamed && streamed.replyId === replyId
    ? {
        parts: streamed.parts,
        content: streamed.content,
        reasoning: streamed.reasoning,
      }
    : emptyReply
}
