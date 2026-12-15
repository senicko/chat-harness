import type { ChatId } from "@/features/chats/api"
import {
  attachDocument,
  canEmbed,
  type Attachment,
} from "@/features/attachments/api"

import {
  offerEmbedding,
  openDocument,
  reportAttachFailure,
} from "../-hooks/use-reading-state"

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

  reportAttachFailure(chatId, undefined)

  for (const path of paths) {
    try {
      attached.push(await attachDocument(chatId, path))
    } catch (error) {
      failures.push(error)
    }
  }

  const last = attached.at(-1)

  if (!last) {
    if (failures.length > 0) {
      throw failures[0]
    }

    return attached
  }

  openDocument(chatId, last.id)
  offerEmbedding(
    chatId,
    attached.filter(canEmbed).map((attachment) => attachment.id)
  )

  if (failures.length > 0) {
    reportAttachFailure(
      chatId,
      `${failures.length} of ${paths.length} documents could not be attached. ${errorMessage(failures[0])}`
    )
  }

  return attached
}
