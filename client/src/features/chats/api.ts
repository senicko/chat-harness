import { apiUrl } from "@/lib/api-url"
import { requestJson } from "@/lib/http"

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

const CHATS_URL = apiUrl("/api/v1/chats")

function chatUrl(chatId: ChatId) {
  return `${CHATS_URL}/${encodeURIComponent(chatId)}`
}

export function listChats() {
  return requestJson<Chat[]>("GET", CHATS_URL)
}

export function createChat(title: string) {
  return requestJson<Chat>("POST", CHATS_URL, { title })
}

export function listMessages(chatId: ChatId) {
  return requestJson<Message[]>("GET", `${chatUrl(chatId)}/messages`)
}

export interface Prompt {
  content: string
  clientRequestId: string
}

/** Retries a lost response once using the same prompt identity. */
export async function sendMessage(chatId: ChatId, prompt: Prompt) {
  const submit = () =>
    requestJson<Message>("POST", `${chatUrl(chatId)}/messages`, prompt)
  try {
    return await submit()
  } catch (error) {
    if (!(error instanceof TypeError)) {
      throw error
    }
    return submit()
  }
}

export function stopReply(chatId: ChatId, replyId: MessageId) {
  return requestJson<{ action: "interruptRequested" | "stale" }>(
    "POST",
    `${chatUrl(chatId)}/messages/${encodeURIComponent(replyId)}/stop`
  )
}

export function sendNow(
  chatId: ChatId,
  queuedId: MessageId,
  expectedReplyId: MessageId | null
) {
  return requestJson<{ action: "interruptRequested" | "stale" | "started" }>(
    "POST",
    `${chatUrl(chatId)}/messages/${encodeURIComponent(queuedId)}/send-now`,
    { expectedReplyId }
  )
}

/** Returns the URL of the ordered reply event stream. */
export function replyEventsUrl(chatId: ChatId, replyId: MessageId) {
  return `${chatUrl(chatId)}/messages/${encodeURIComponent(replyId)}/events`
}
