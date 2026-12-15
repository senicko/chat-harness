import type { AttachmentId } from "@/features/attachments/api"

export interface DocumentTabs {
  open: AttachmentId[]
  active?: AttachmentId
}

export const NO_TABS: DocumentTabs = { open: [] }

/** Activates a document, adding its tab at the end when it is not open yet. */
export function openTab(tabs: DocumentTabs, id: AttachmentId): DocumentTabs {
  const open = tabs.open.includes(id) ? tabs.open : [...tabs.open, id]

  return { open, active: id }
}

/** Closes a tab. Closing the active tab activates its right neighbour, or the left one at the end. */
export function closeTab(tabs: DocumentTabs, id: AttachmentId): DocumentTabs {
  const index = tabs.open.indexOf(id)
  if (index === -1) {
    return tabs
  }

  const open = tabs.open.filter((tab) => tab !== id)
  const active =
    tabs.active === id ? (open[index] ?? open[index - 1]) : tabs.active

  return { open, active }
}

/** Keeps the tabs of attachments that still exist, falling back to the last tab when the active one is gone. */
export function visibleTabs(
  tabs: DocumentTabs,
  attachments: readonly AttachmentId[]
): DocumentTabs {
  const open = tabs.open.filter((id) => attachments.includes(id))
  const active =
    tabs.active !== undefined && open.includes(tabs.active)
      ? tabs.active
      : open.at(-1)

  return { open, active }
}
