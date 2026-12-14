import { useEffect, useState } from "react"
import { useQueryClient } from "@tanstack/react-query"

import {
  subscribe,
  type ChatId,
  type MessageId,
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

    let unsubscribe: (() => void) | undefined
    let retry: ReturnType<typeof setTimeout> | undefined

    let attempts = 0

    const refresh = () => {
      return Promise.all([
        queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
        queryClient.invalidateQueries({ queryKey: chatKeys.list }),
      ])
    }

    const connect = () => {
      let reply = emptyReply

      const append = (part: MessagePart) => {
        reply = appendPart(reply, part)

        setStreamed({ ...reply, replyId })
      }

      unsubscribe = subscribe(chatId, replyId, (message) => {
        switch (message.event) {
          case "started":
            return

          case "reasoning":
          case "delta":
            append({
              type: message.event === "delta" ? "text" : "reasoning",
              text: message.data.text,
            })
            return

          case "tool":
            append({ type: "tool", ...message.data })
            return

          default:
            unsubscribe?.()

            void refresh()

            if (message.event === "disconnected" && attempts < 4) {
              retry = setTimeout(connect, 250 * 2 ** attempts)
              attempts += 1
            }
        }
      })
    }

    connect()

    return () => {
      clearTimeout(retry)
      unsubscribe?.()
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
