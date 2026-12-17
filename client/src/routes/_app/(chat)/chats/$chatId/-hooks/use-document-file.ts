import { useQuery, useQueryClient } from "@tanstack/react-query"

import type { Attachment } from "@/features/attachments/api"
import {
  attachmentKeys,
  documentFileQueryOptions,
} from "@/features/attachments/queries"
import type { ChatId } from "@/features/chats/api"
import { DesktopFileError } from "@/integrations/desktop"

/**
 * Bytes of an attached PDF, read while the attachment is available. When the file is no longer
 * at its path the attachments of the chat are fetched again, which marks it as unavailable.
 */
export function useDocumentFile(chatId: ChatId, attachment: Attachment) {
  const queryClient = useQueryClient()
  const { queryFn: readFile, ...options } = documentFileQueryOptions(attachment)

  const queryFn: typeof readFile =
    readFile &&
    (async (context) => {
      try {
        return await readFile(context)
      } catch (error) {
        if (error instanceof DesktopFileError && error.code === "notFound") {
          queryClient.invalidateQueries({
            queryKey: attachmentKeys.list(chatId),
          })
        }

        throw error
      }
    })

  return useQuery({ ...options, queryFn, enabled: attachment.available })
}
