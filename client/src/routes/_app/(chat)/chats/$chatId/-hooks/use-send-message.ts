import { useMutation, useQueryClient } from "@tanstack/react-query"

import { sendMessage, type ChatId, type Prompt } from "@/features/chats/api"
import { invalidateChanged } from "@/features/chats/changes"
import { chatKeys } from "@/features/chats/queries"

import { restoreUnsentPrompt } from "../../../-hooks/use-draft"

export function useSendMessage(chatId: ChatId) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationKey: chatKeys.send,
    mutationFn: (prompt: Prompt) => sendMessage(chatId, prompt),
    onError: (_error, prompt) =>
      restoreUnsentPrompt(queryClient, chatId, prompt),
    onSettled: () => invalidateChanged(queryClient, "sendMessage"),
  })
}
