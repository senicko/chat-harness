import type { Attachment } from "@/features/attachments/api"

import { visibleTabs, type DocumentTabs } from "../../../-utils/document-tabs"

/** The attachments open in document tabs and the active one, ignoring tabs of detached attachments. */
export function openDocuments(tabs: DocumentTabs, attachments: Attachment[]) {
  const visible = visibleTabs(
    tabs,
    attachments.map((attachment) => attachment.id)
  )
  const byId = new Map(
    attachments.map((attachment) => [attachment.id, attachment])
  )

  return {
    open: visible.open.flatMap((id) => byId.get(id) ?? []),
    active: visible.active === undefined ? undefined : byId.get(visible.active),
  }
}
