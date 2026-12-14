import type { Message, Prompt } from "@/features/chats/api"

/** A generating assistant can precede multiple waiting user messages. */
export function messageQueue(messages: Message[], pending?: Prompt) {
  const reply = messages.find((message) => message.status === "generating")

  const queued = messages.filter((message) => message.status === "queued")
  const anchor = queued.at(-1)

  const pendingPrompt =
    pending &&
    !messages.some(
      (message) => message.clientRequestId === pending.clientRequestId
    )
      ? pending.content
      : undefined

  return { reply, anchor, count: queued.length, pendingPrompt }
}
