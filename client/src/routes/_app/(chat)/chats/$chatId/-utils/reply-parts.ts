import type { Message, MessagePart } from "@/features/chats/api"

export type StreamedReply = Pick<Message, "parts" | "content" | "reasoning">

export const emptyReply: StreamedReply = {
  parts: [],
  content: "",
  reasoning: "",
}

/** Merges adjacent text fragments and preserves each tool row's position by call ID. */
export function appendPart(
  reply: StreamedReply,
  part: MessagePart
): StreamedReply {
  const { parts } = reply

  if (part.type === "tool") {
    const index = parts.findIndex((previous) => {
      return previous.type === "tool" && previous.id === part.id
    })

    return {
      ...reply,
      parts: index < 0 ? [...parts, part] : parts.with(index, part),
    }
  }

  const last = parts.at(-1)

  const field = part.type === "text" ? "content" : "reasoning"

  return {
    ...reply,
    [field]: reply[field] + part.text,
    parts:
      last?.type === part.type
        ? parts.with(-1, { ...part, text: last.text + part.text })
        : [...parts, part],
  }
}

/** Reconstructs older replies from their reasoning and answer when an ordered timeline is absent. */
export function visibleParts(message: Message): MessagePart[] {
  if (message.parts?.length) {
    return message.parts
  }

  const parts: MessagePart[] = []

  if (message.reasoning) {
    parts.push({ type: "reasoning", text: message.reasoning })
  }

  if (message.content) {
    parts.push({ type: "text", text: message.content })
  }

  return parts
}
