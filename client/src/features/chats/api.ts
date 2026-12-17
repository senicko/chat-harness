import { sidecar } from "@/integrations/sidecar"

import { readToolActivity, type EntityFacts } from "./tool-details"

export type ChatId = string
export type MessageId = string

export interface Chat {
  id: ChatId
  title: string
  generating: boolean
}

export interface ArchivedChat {
  id: ChatId
  title: string
  /** Seconds since the Unix epoch. */
  archivedAt: number
}

export type MessageRole = "user" | "assistant"
export type MessageStatus =
  "queued" | "generating" | "completed" | "interrupted" | "failed"

export interface ToolActivity {
  id: string
  name: string
  status: "running" | "completed" | "interrupted" | "failed"
  /** Optional plain text supplied for the activity timeline. */
  result?: string
  /** Facts a completed entity lookup found. */
  entityFacts?: EntityFacts
}

/** A tool activity as the engine sends it. */
export type EngineToolActivity = Omit<ToolActivity, "entityFacts"> & {
  /** Optional structured result in a shape that depends on the tool. */
  details?: unknown
}

export type MessagePart =
  | { type: "reasoning"; text: string }
  | { type: "text"; text: string }
  | ({ type: "tool" } & ToolActivity)

type EngineMessagePart =
  | Exclude<MessagePart, { type: "tool" }>
  | ({ type: "tool" } & EngineToolActivity)

export interface Message {
  clientRequestId?: string
  id: MessageId
  role: MessageRole
  content: string
  /** Combined reasoning across all rounds of a reply. */
  reasoning: string
  parts: MessagePart[]
  status: MessageStatus
}

/** Payload of the reasoning and delta events in a reply event stream. */
export interface ReplyDelta {
  text: string
}

export interface Prompt {
  content: string
  clientRequestId: string
  revision: string
}

export type ReplyEvent =
  | {
      event: "started" | "finished" | "failed" | "interrupted" | "disconnected"
    }
  | { event: "reasoning" | "delta"; data: ReplyDelta }
  | { event: "tool"; data: ToolActivity }

type EngineMessage = Omit<Message, "parts"> & { parts: EngineMessagePart[] }

type EngineReplyEvent =
  | Exclude<ReplyEvent, { event: "tool" }>
  | { event: "tool"; data: EngineToolActivity }

function readMessage(message: EngineMessage): Message {
  return {
    ...message,
    parts: message.parts.map((part) =>
      part.type === "tool" ? { type: "tool", ...readToolActivity(part) } : part
    ),
  }
}

/** Chats shown in the sidebar. */
export const listChats = () => sidecar.request<Chat[]>("listChats")

/** Creates an empty chat that uses the model with the given revision. */
export const createChat = (title: string, revision: string) =>
  sidecar.request<Chat>("createChat", { title, revision })

/** Chats hidden from the sidebar. */
export const listArchivedChats = () =>
  sidecar.request<ArchivedChat[]>("listArchivedChats")

/** Hides a chat from the sidebar until it is restored. */
export const archiveChat = (chatId: ChatId) =>
  sidecar.request<void>("archiveChat", { chatId })

/** Brings an archived chat back to the sidebar. */
export const restoreChat = (chatId: ChatId) =>
  sidecar.request<void>("restoreChat", { chatId })

/** Deletes a chat with its messages for good. Fails while a reply is generating. */
export const deleteChat = (chatId: ChatId) =>
  sidecar.request<void>("deleteChat", { chatId })

/** Messages of a chat, oldest first. */
export const listMessages = (chatId: ChatId) =>
  sidecar
    .request<EngineMessage[]>("listMessages", { chatId })
    .then((messages) => messages.map(readMessage))

/** Sends a prompt and resolves the saved user message. */
export const sendMessage = (chatId: ChatId, prompt: Prompt) =>
  sidecar
    .request<EngineMessage>("sendMessage", { chatId, ...prompt })
    .then(readMessage)

/** Asks the engine to stop a reply. Stale means the reply had already ended. */
export const stopReply = (chatId: ChatId, replyId: MessageId) =>
  sidecar.request<{ action: "interruptRequested" | "stale" }>("stopReply", {
    chatId,
    replyId,
  })

/**
 * Answers a queued prompt next, interrupting the expected running reply.
 * Stale means the running reply was not the expected one.
 */
export const sendNow = (
  chatId: ChatId,
  queuedId: MessageId,
  expectedReplyId: MessageId | null,
  revision: string
) =>
  sidecar.request<{ action: "interruptRequested" | "stale" | "started" }>(
    "sendNow",
    { chatId, queuedId, expectedReplyId, revision }
  )

/**
 * Streams the events of a reply, replaying the ones already sent, and returns the unsubscribe function.
 * Receives disconnected when the stream could not start.
 */
export const subscribe = (
  chatId: ChatId,
  replyId: MessageId,
  receive: (event: ReplyEvent) => void
) =>
  sidecar.subscribe<EngineReplyEvent>(
    { chatId, replyId },
    (event) =>
      receive(
        event.event === "tool"
          ? { event: "tool", data: readToolActivity(event.data) }
          : event
      ),
    () => receive({ event: "disconnected" })
  )
