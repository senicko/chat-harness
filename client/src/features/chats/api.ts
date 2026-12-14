import { desktopApi } from "./desktop-api"

export type ChatId = string
export type MessageId = string

export interface Chat {
  id: ChatId
  title: string
  generating: boolean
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
}

export type MessagePart =
  | { type: "reasoning"; text: string }
  | { type: "text"; text: string }
  | ({ type: "tool" } & ToolActivity)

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

export interface ChatApi {
  listChats(): Promise<Chat[]>
  createChat(title: string, revision: string): Promise<Chat>
  listMessages(chatId: ChatId): Promise<Message[]>
  sendMessage(chatId: ChatId, prompt: Prompt): Promise<Message>
  stopReply(
    chatId: ChatId,
    replyId: MessageId
  ): Promise<{ action: "interruptRequested" | "stale" }>
  sendNow(
    chatId: ChatId,
    queuedId: MessageId,
    expectedReplyId: MessageId | null,
    revision: string
  ): Promise<{ action: "interruptRequested" | "stale" | "started" }>
  subscribe(
    chatId: ChatId,
    replyId: MessageId,
    receive: (event: ReplyEvent) => void
  ): () => void
}

export const {
  listChats,
  createChat,
  listMessages,
  sendMessage,
  stopReply,
  sendNow,
  subscribe,
}: ChatApi = desktopApi
