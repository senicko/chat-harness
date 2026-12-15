import { useMutation, useQueryClient } from "@tanstack/react-query"
import { useNavigate, useParams } from "@tanstack/react-router"

import { archiveChat, type ChatId } from "@/features/chats/api"
import { invalidateChanged } from "@/features/chats/changes"

/** Archives a chat and leaves it first when it is the one open. */
export function useArchiveChat() {
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const { chatId: openChatId } = useParams({ strict: false })

  return useMutation({
    mutationFn: (chatId: ChatId) => archiveChat(chatId),
    onSuccess: (_result, chatId) => {
      if (chatId === openChatId) {
        return navigate({ to: "/" })
      }
    },
    onSettled: () => invalidateChanged(queryClient, "archiveChat"),
  })
}
