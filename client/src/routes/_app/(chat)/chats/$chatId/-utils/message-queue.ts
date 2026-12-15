import type { Message, Prompt } from "@/features/chats/api"

/**
 * Splits a chat into its generating reply, the queued prompts behind it and a prompt still being sent.
 * Returns the reply, the last queued message as the anchor for queue actions, the number of queued
 * messages, and the pending prompt text until its message appears.
 */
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
