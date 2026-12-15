import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import {
  detachAttachment,
  indexDocument,
  relinkAttachment,
  type AttachmentId,
} from "@/features/attachments/api"
import {
  attachmentKeys,
  attachmentsQueryOptions,
} from "@/features/attachments/queries"
import type { ChatId } from "@/features/chats/api"
import { invalidateChanged } from "@/features/chats/changes"
import { desktop } from "@/integrations/desktop"
import { SidecarError } from "@/integrations/sidecar"

import { openDocument } from "../../../-hooks/use-reading-state"
import { attachPdfs } from "../../../-utils/attach-pdfs"

interface Relink {
  id: AttachmentId
  path: string
  replace: boolean
}

/**
 * Attached PDFs of a chat with attach, relink, detach and embed actions.
 * Newly attached PDFs open and, when not embedded yet, are offered for embedding.
 * A relink to a file with different content waits in pendingReplace until confirmed or dismissed.
 */
export function useAttachments(chatId: ChatId) {
  const queryClient = useQueryClient()
  const list = useQuery(attachmentsQueryOptions(chatId))
  const [pendingReplace, setPendingReplace] = useState<Relink>()

  const refresh = () =>
    queryClient.invalidateQueries({ queryKey: attachmentKeys.list(chatId) })

  const attach = useMutation({
    mutationFn: async () =>
      attachPdfs(chatId, await desktop.pickPdfs({ multiple: true })),
    onSettled: () => invalidateChanged(queryClient, "attachDocument"),
  })

  const relink = useMutation({
    mutationFn: ({ id, path, replace }: Relink) =>
      relinkAttachment(chatId, id, path, replace),
    onSuccess: (attachment) => {
      setPendingReplace(undefined)

      openDocument(chatId, attachment.id)
    },
    onError: (error, variables) => {
      if (error instanceof SidecarError && error.code === "mismatch") {
        setPendingReplace({ ...variables, replace: true })
      }
    },
    onSettled: () => invalidateChanged(queryClient, "relinkAttachment"),
  })

  const pickRelink = useMutation({
    mutationFn: async (id: AttachmentId) => {
      const [path] = await desktop.pickPdfs({ multiple: false })

      if (path) {
        relink.mutate({ id, path, replace: false })
      }
    },
  })

  const detach = useMutation({
    mutationFn: (id: AttachmentId) => detachAttachment(chatId, id),
    onSettled: () => invalidateChanged(queryClient, "detachAttachment"),
  })

  const reveal = useMutation({
    mutationFn: (id: AttachmentId) => {
      const attachment = list.data?.find((item) => item.id === id)

      return attachment ? desktop.revealPdf(attachment.path) : Promise.resolve()
    },
  })

  const embed = useMutation({
    mutationFn: async (ids: AttachmentId[]) => {
      for (const id of ids) {
        await indexDocument(chatId, id)
      }
    },
    onSettled: () => invalidateChanged(queryClient, "indexDocument"),
  })

  const relinkError =
    relink.error instanceof SidecarError && relink.error.code === "mismatch"
      ? null
      : relink.error

  return {
    attachments: list.data ?? [],
    error:
      list.error ??
      attach.error ??
      pickRelink.error ??
      relinkError ??
      detach.error ??
      reveal.error ??
      embed.error,
    busy:
      attach.isPending ||
      pickRelink.isPending ||
      relink.isPending ||
      detach.isPending,
    attach: () => attach.mutate(),
    startRelink: (id: AttachmentId) => pickRelink.mutate(id),
    detach: (id: AttachmentId) => detach.mutate(id),
    reveal: (id: AttachmentId) => reveal.mutate(id),
    embed: (ids: AttachmentId[]) => embed.mutate(ids),
    refresh,
    pendingReplace,
    confirmReplace: () => pendingReplace && relink.mutate(pendingReplace),
    dismissReplace: () => setPendingReplace(undefined),
  }
}
