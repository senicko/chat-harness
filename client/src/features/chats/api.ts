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

export interface Message {
  id: MessageId
  role: MessageRole
  content: string
  /** What the model thought before writing the content of a reply. */
  reasoning: string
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

/**
 * URL of the server sent event stream of a reply. Its events are started, reasoning and delta,
 * which append to the reasoning and content, and finished or failed.
 */
export function replyEventsUrl(chatId: ChatId, replyId: MessageId) {
  return `${chatUrl(chatId)}/messages/${encodeURIComponent(replyId)}/events`
}
