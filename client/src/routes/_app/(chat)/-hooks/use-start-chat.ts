import { useMutation, useQueryClient } from "@tanstack/react-query"

import { createChat, deleteChat, sendMessage } from "@/features/chats/api"
import { invalidateChanged } from "@/features/chats/changes"
import { chatKeys } from "@/features/chats/queries"
import { desktop } from "@/integrations/desktop"
import { fileName } from "@/lib/file-name"

import { attachPdfs } from "../-utils/attach-pdfs"
import { chatTitle } from "../-utils/chat-title"
import { NEW_CHAT_DRAFT, restoreDraft, restoreUnsentPrompt } from "./use-draft"

/** Creates a chat titled after the prompt and sends the prompt to it. */
export function useStartChat() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.send,
    mutationFn: async ({
      prompt,
      revision,
    }: {
      prompt: string
      revision: string
    }) => {
      const chat = await createChat(chatTitle(prompt), revision)

      const clientRequestId = crypto.randomUUID()

      try {
        await sendMessage(chat.id, {
          content: prompt,
          clientRequestId,
          revision,
        })
      } catch {
        await restoreUnsentPrompt(queryClient, chat.id, {
          content: prompt,
          clientRequestId,
        })
      }

      return chat
    },
    onError: (_error, { prompt }) => restoreDraft(NEW_CHAT_DRAFT, prompt),
    onSettled: () =>
      invalidateChanged(queryClient, "createChat", "sendMessage"),
  })
}

/**
 * Asks for PDFs, then creates a chat titled after the first one, attaches them and offers to embed them.
 * Resolves to undefined when no file was picked. Fails and deletes the new chat when no PDF could be attached.
 */
export function useStartChatWithPdfs() {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async ({ revision }: { revision: string }) => {
      const paths = await desktop.pickPdfs({ multiple: true })

      if (paths.length === 0) {
        return undefined
      }

      const chat = await createChat(
        chatTitle(fileName(paths[0]).replace(/\.pdf$/i, "")),
        revision
      )

      try {
        await attachPdfs(chat.id, paths)
      } catch (error) {
        await deleteChat(chat.id).catch(() => {})

        throw error
      }

      return chat
    },
    onSettled: () =>
      invalidateChanged(queryClient, "createChat", "attachDocument"),
  })
}
