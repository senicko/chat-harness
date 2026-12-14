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
export type MessageStatus = "generating" | "completed" | "failed"

export interface ToolActivity {
  id: string
  name: string
  status: "running" | "completed" | "failed"
  /** Optional plain text supplied for the activity timeline. */
  result?: string
}

export type MessagePart =
  | { type: "reasoning"; text: string }
  | { type: "text"; text: string }
  | ({ type: "tool" } & ToolActivity)

export interface Message {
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

/** Sends a prompt and returns the reply, which starts out generating. */
export function sendMessage(chatId: ChatId, content: string) {
  return requestJson<Message>("POST", `${chatUrl(chatId)}/messages`, {
    content,
  })
}

/** Returns the URL of the ordered reply event stream. */
export function replyEventsUrl(chatId: ChatId, replyId: MessageId) {
  return `${chatUrl(chatId)}/messages/${encodeURIComponent(replyId)}/events`
}
