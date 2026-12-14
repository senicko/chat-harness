import { queryOptions } from "@tanstack/react-query"

import { listChats, listMessages, type ChatId } from "./api"

const GENERATING_POLL_INTERVAL_MS = 2000

export const chatKeys = {
  list: ["chats", "list"] as const,
  messages: (chatId: ChatId) => ["chats", "messages", chatId] as const,
  /** Mutation key of every request that sends a prompt. */
  send: ["chats", "send"] as const,
  replyAction: ["chats", "reply-action"] as const,
}

export function chatsQueryOptions() {
  return queryOptions({
    queryKey: chatKeys.list,
    queryFn: listChats,
    refetchInterval: (query) =>
      query.state.data?.some((chat) => chat.generating)
        ? GENERATING_POLL_INTERVAL_MS
        : false,
  })
}

export function messagesQueryOptions(chatId: ChatId) {
  return queryOptions({
    queryKey: chatKeys.messages(chatId),
    queryFn: () => listMessages(chatId),
    refetchInterval: (query) =>
      query.state.data?.some((message) => message.status === "generating")
        ? GENERATING_POLL_INTERVAL_MS
        : false,
  })
}
