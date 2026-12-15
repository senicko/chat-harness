import type { ChatId } from "@/features/chats/api"

import {
  saveReadingPosition,
  type Attachment,
  type ReadingPosition,
} from "./api"

const SAVE_DELAY_MS = 500

/** The newest position of each document read in this session, saved or not. */
const latest = new Map<string, ReadingPosition>()
const pendingSaves = new Map<string, ReturnType<typeof setTimeout>>()

/** Where a document was last read, including positions the engine has not saved yet. */
export function lastReadingPosition(attachment: Attachment) {
  return latest.get(attachment.documentId) ?? attachment.readingPosition
}

/** Remembers where a document is being read and saves it once reading pauses. */
export function rememberReadingPosition(
  chatId: ChatId,
  attachment: Attachment,
  position: ReadingPosition
) {
  const { documentId } = attachment

  latest.set(documentId, position)

  clearTimeout(pendingSaves.get(documentId))

  pendingSaves.set(
    documentId,
    setTimeout(() => {
      pendingSaves.delete(documentId)

      saveReadingPosition(chatId, attachment.id, position).catch(
        (error: unknown) => console.error(error)
      )
    }, SAVE_DELAY_MS)
  )
}
