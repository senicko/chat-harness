import type { Message, MessageId } from "@/features/chats/api"
import type { EntityFacts } from "@/features/chats/tool-details"
import type { TabId } from "@/store/use-reading-store"

/** A document pane tab that shows the graph of an entity lookup. */
export interface GraphTab {
  id: TabId
  title: string
  entityFacts: EntityFacts
}

/** Names a graph after its closest matching entity. */
export function graphTitle({ entities }: EntityFacts) {
  return entities[0]?.name.trim() || "Entity graph"
}

/** The tab id of the graph of an entity lookup in a message. */
export function graphTabId(messageId: MessageId, toolId: string): TabId {
  return `graph:${messageId}:${toolId}`
}

/** The graphs of the completed entity lookups that found facts, by tab id. */
export function graphTabs(messages: Message[]) {
  const tabs = new Map<TabId, GraphTab>()

  for (const message of messages) {
    for (const part of message.parts) {
      if (part.type !== "tool" || !part.entityFacts?.facts.length) {
        continue
      }

      const id = graphTabId(message.id, part.id)

      tabs.set(id, {
        id,
        title: graphTitle(part.entityFacts),
        entityFacts: part.entityFacts,
      })
    }
  }

  return tabs
}
