import { queryOptions } from "@tanstack/react-query"

import type { ChatId } from "@/features/chats/api"
import { desktop } from "@/integrations/desktop"

import { isIndexing, listAttachments, type Attachment } from "./api"

export const attachmentKeys = {
  all: ["attachments"] as const,
  list: (chatId: ChatId) => ["attachments", chatId] as const,
}

const documentKeys = {
  file: (documentId: string, path: string) =>
    ["documents", "file", documentId, path] as const,
}

/** Attachments of a chat, polled while any of them is being indexed. */
export function attachmentsQueryOptions(chatId: ChatId) {
  return queryOptions({
    queryKey: attachmentKeys.list(chatId),
    queryFn: () => listAttachments(chatId),
    refetchInterval: (query) =>
      query.state.data?.some((attachment) => isIndexing(attachment.index))
        ? 1000
        : false,
  })
}

/** Bytes of an attached PDF, read once per document and path. */
export function documentFileQueryOptions({ documentId, path }: Attachment) {
  return queryOptions({
    queryKey: documentKeys.file(documentId, path),
    queryFn: async () =>
      new Blob([await desktop.readPdf(path)], { type: "application/pdf" }),
    staleTime: Infinity,
    gcTime: 60_000,
    structuralSharing: false,
    retry: false,
  })
}
