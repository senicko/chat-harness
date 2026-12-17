import type { ChatId } from "@/features/chats/api"
import {
  attachDocument,
  canEmbed,
  type Attachment,
} from "@/features/attachments/api"
import { useReadingStore } from "@/store/use-reading-store"

function errorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error)
}

/**
 * Attaches PDFs to a chat one by one, opens the last attached one and offers to embed the new ones.
 * Rejects with the first error when none could be attached. When only some fail, the chat reports
 * how many in its reading state.
 */
export async function attachPdfs(chatId: ChatId, paths: string[]) {
  const attached: Attachment[] = []
  const failures: unknown[] = []

  useReadingStore.getState().attachStarted(chatId)

  for (const path of paths) {
    try {
      attached.push(await attachDocument(chatId, path))
    } catch (error) {
      failures.push(error)
    }
  }

  const last = attached.at(-1)

  if (!last && failures.length > 0) {
    throw failures[0]
  }

  if (!last) {
    return attached
  }

  const failure =
    failures.length > 0
      ? `${failures.length} of ${paths.length} documents could not be attached. ${errorMessage(failures[0])}`
      : undefined

  useReadingStore.getState().attachFinished(chatId, {
    opened: last.id,
    embedOffer: attached.filter(canEmbed).map((attachment) => attachment.id),
    failure,
  })

  return attached
}
