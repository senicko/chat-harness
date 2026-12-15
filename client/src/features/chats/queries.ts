import { queryOptions, type QueryClient } from "@tanstack/react-query"

import { listArchivedChats, listChats, listMessages, type ChatId } from "./api"

const GENERATING_POLL_INTERVAL_MS = 2000

export const chatKeys = {
  all: ["chats"] as const,
  list: ["chats", "list"] as const,
  archived: ["chats", "archived"] as const,
  allMessages: ["chats", "messages"] as const,
  messages: (chatId: ChatId) => ["chats", "messages", chatId] as const,
  /** Mutation key of every request that sends a prompt. */
  send: ["chats", "send"] as const,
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

export function archivedChatsQueryOptions() {
  return queryOptions({
    queryKey: chatKeys.archived,
    queryFn: listArchivedChats,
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

/** Invalidates the messages of a chat and the chat list, resolving once active ones have refetched. */
export function invalidateChat(queryClient: QueryClient, chatId: ChatId) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
    queryClient.invalidateQueries({ queryKey: chatKeys.list }),
  ])
}
