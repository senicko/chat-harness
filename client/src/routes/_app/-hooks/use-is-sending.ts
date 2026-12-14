import { useIsMutating } from "@tanstack/react-query"

import { chatKeys } from "@/features/chats/queries"

/** Whether a prompt is being sent to any chat. */
export function useIsSending() {
  return useIsMutating({ mutationKey: chatKeys.send }) > 0
}
