import type { Attachment } from "@/features/attachments/api"
import type { DocumentTabs, TabId } from "@/store/use-reading-store"

import type { GraphTab } from "./graph-tabs"

/** A tab of the document pane. */
export type PaneTab =
  | { kind: "document"; id: TabId; attachment: Attachment }
  | ({ kind: "graph" } & GraphTab)

/** Keeps the tabs whose content still exists, falling back to the last tab when the active one is gone. */
function visibleTabs(
  tabs: DocumentTabs,
  existing: readonly TabId[]
): DocumentTabs {
  const open = tabs.open.filter((id) => existing.includes(id))
  const active =
    tabs.active !== undefined && open.includes(tabs.active)
      ? tabs.active
      : open.at(-1)

  return { open, active }
}

/**
 * The tabs open in the document pane and the active one, ignoring tabs of detached attachments
 * and of graphs that no longer exist.
 */
export function openDocuments(
  tabs: DocumentTabs,
  attachments: Attachment[],
  graphs: ReadonlyMap<TabId, GraphTab>
) {
  const byId = new Map<TabId, PaneTab>()

  for (const attachment of attachments) {
    byId.set(attachment.id, { kind: "document", id: attachment.id, attachment })
  }

  for (const graph of graphs.values()) {
    byId.set(graph.id, { kind: "graph", ...graph })
  }

  const visible = visibleTabs(tabs, [...byId.keys()])

  return {
    open: visible.open.flatMap((id) => byId.get(id) ?? []),
    active: visible.active === undefined ? undefined : byId.get(visible.active),
  }
}
