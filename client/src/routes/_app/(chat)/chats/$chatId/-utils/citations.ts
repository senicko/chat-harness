import type { Attachment } from "@/features/attachments/api"

/** A page of an attached PDF that the assistant cited. */
export interface Citation {
  documentKey: string
  page: number
}

const CITATION_URL = /^pdf:([0-9a-f]{8})\/([1-9]\d{0,5})$/i

/** Reads a citation link such as pdf:1a2b3c4d/12, or returns undefined for any other link. */
export function parseCitation(url: string): Citation | undefined {
  const match = CITATION_URL.exec(url.trim())

  if (!match) {
    return undefined
  }

  return { documentKey: match[1].toLowerCase(), page: Number(match[2]) }
}

/** The key citation links use for a document, the last eight hex digits of its id. */
export function citationKey(documentId: string) {
  return documentId.replaceAll("-", "").slice(-8).toLowerCase()
}

/** The attachment a citation points to, if the chat still has it. */
export function citedAttachment(
  attachments: readonly Attachment[],
  citation: Citation
) {
  return attachments.find(
    (attachment) => citationKey(attachment.documentId) === citation.documentKey
  )
}
