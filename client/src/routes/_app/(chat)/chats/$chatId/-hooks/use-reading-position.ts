import { useEffect, useRef } from "react"
import { useQueryClient } from "@tanstack/react-query"

import {
  saveReadingPosition,
  type Attachment,
  type ReadingPosition,
} from "@/features/attachments/api"
import { attachmentKeys } from "@/features/attachments/queries"
import type { ChatId } from "@/features/chats/api"

const SAVE_DELAY_MS = 500

/**
 * Returns a function that remembers where a document is being read. The position is saved once
 * reading pauses or the document closes, and the cached attachments show it before the engine
 * confirms it.
 */
export function useRememberReadingPosition(
  chatId: ChatId,
  attachment: Attachment
) {
  const queryClient = useQueryClient()
  const pendingSave = useRef<{
    timer: ReturnType<typeof setTimeout>
    save: () => void
  }>(undefined)

  const save = (position: ReadingPosition) => {
    const { documentId } = attachment

    void queryClient.cancelQueries({ queryKey: attachmentKeys.all })

    queryClient.setQueriesData<Attachment[]>(
      { queryKey: attachmentKeys.all },
      (attachments) =>
        attachments?.map((cached) =>
          cached.documentId === documentId
            ? { ...cached, readingPosition: position }
            : cached
        )
    )

    saveReadingPosition(chatId, attachment.id, position)
      .catch((error: unknown) => console.error(error))
      .finally(() => {
        void queryClient.invalidateQueries({ queryKey: attachmentKeys.all })
      })
  }

  useEffect(() => {
    const saves = pendingSave

    return () => {
      const pending = saves.current

      if (pending) {
        clearTimeout(pending.timer)
        pending.save()
      }
    }
  }, [])

  return (position: ReadingPosition) => {
    clearTimeout(pendingSave.current?.timer)

    pendingSave.current = {
      timer: setTimeout(() => {
        pendingSave.current = undefined

        save(position)
      }, SAVE_DELAY_MS),
      save: () => save(position),
    }
  }
}
