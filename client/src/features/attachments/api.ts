import type { ChatId } from "@/features/chats/api"
import { sidecar } from "@/integrations/sidecar"

export type AttachmentId = string

/** Progress of turning a document into searchable passages and facts. */
export type IndexState =
  | { state: "none" }
  | { state: "queued" }
  | { state: "downloading"; received: number; total: number }
  | { state: "reading" }
  | { state: "embedding"; done: number; total: number }
  | { state: "extracting"; done: number; total: number }
  | { state: "ready" }
  | { state: "failed"; message: string }

export type DocumentIndex = IndexState & {
  /** Whether the chat model can already search the document's text. */
  searchable: boolean
}

/** Where a document was last read. */
export interface ReadingPosition {
  /** The page at the top of the view, numbered from 1. */
  page: number
  /** How far down that page the view starts, from 0 at its top edge to 1 at its bottom edge. */
  offset: number
}

export interface Attachment {
  id: AttachmentId
  /** Identifies the content, shared by every chat that attached the same file. */
  documentId: string
  /** The file name. */
  name: string
  /** The title from the PDF metadata, null when it has none. */
  title: string | null
  path: string
  size: number
  /** Whether the file still exists at its path. */
  available: boolean
  index: DocumentIndex
  /** Where the document was last read in any chat, null when it was never opened. */
  readingPosition: ReadingPosition | null
}

const ACTIVE_STATES = new Set<IndexState["state"]>([
  "queued",
  "downloading",
  "reading",
  "embedding",
  "extracting",
])

/** The title of an attachment, or its file name when the PDF has no title. */
export const attachmentLabel = ({ title, name }: Attachment) => title ?? name

/** Whether the engine is waiting to index the document or indexing it now. */
export const isIndexing = (index: DocumentIndex) =>
  ACTIVE_STATES.has(index.state)

/** Whether the document can be offered for embedding. */
export const canEmbed = ({ available, index }: Attachment) =>
  available && (index.state === "none" || index.state === "failed")

export const listAttachments = (chatId: ChatId) =>
  sidecar.request<Attachment[]>("listAttachments", { chatId })

export const attachDocument = (chatId: ChatId, path: string) =>
  sidecar.request<Attachment>("attachDocument", { chatId, path })

/** Rejects with the mismatch code when the file has different content, unless replace is set. */
export const relinkAttachment = (
  chatId: ChatId,
  attachmentId: AttachmentId,
  path: string,
  replace = false
) =>
  sidecar.request<Attachment>("relinkAttachment", {
    chatId,
    attachmentId,
    path,
    replace,
  })

export const detachAttachment = (chatId: ChatId, attachmentId: AttachmentId) =>
  sidecar.request<object>("detachAttachment", { chatId, attachmentId })

/** Records where the document of an attachment was last read, for every chat that attached it. */
export const saveReadingPosition = (
  chatId: ChatId,
  attachmentId: AttachmentId,
  { page, offset }: ReadingPosition
) =>
  sidecar.request<object>("saveReadingPosition", {
    chatId,
    attachmentId,
    page,
    offset,
  })

/** Queues the document for embedding. An index that is running or ready is returned unchanged. */
export const indexDocument = (chatId: ChatId, attachmentId: AttachmentId) =>
  sidecar.request<DocumentIndex>("indexDocument", { chatId, attachmentId })
