import { sidecar } from "@/integrations/sidecar"
import type { ChatApi } from "./api"

export const desktopApi: ChatApi = {
  listChats: () => sidecar.request("listChats"),
  createChat: (title, revision) =>
    sidecar.request("createChat", { title, revision }),
  listMessages: (chatId) => sidecar.request("listMessages", { chatId }),
  sendMessage: (chatId, prompt) =>
    sidecar.request("sendMessage", { chatId, ...prompt }),
  stopReply: (chatId, replyId) =>
    sidecar.request("stopReply", { chatId, replyId }),
  sendNow: (chatId, queuedId, expectedReplyId, revision) =>
    sidecar.request("sendNow", { chatId, queuedId, expectedReplyId, revision }),
  subscribe: (chatId, replyId, receive) =>
    sidecar.subscribe({ chatId, replyId }, receive, () =>
      receive({ event: "disconnected" })
    ),
}
