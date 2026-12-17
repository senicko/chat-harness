import { FloatingPanel } from "@/components/floating-panel"
import type { EntityFact } from "@/features/chats/tool-details"
import { formatCount, formatIdentifier } from "@/lib/format-text"

import { factEdgeId } from "../utils/entity-graph"

interface RelationsPanelProps {
  facts: EntityFact[]
  /** The node the facts are narrowed to. */
  nodeLabel?: string
  onShowAll: () => void
  /** Called with the edge of the fact under the pointer or focus, or undefined when it leaves. */
  onHoverEdge: (id: string | undefined) => void
  /** Opens the citation link of a fact. */
  onOpenSource?: (href: string) => void
  onClose: () => void
  className?: string
}

/** Floating list of the facts of a graph, or of one node. */
export function RelationsPanel({
  facts,
  nodeLabel,
  onShowAll,
  onHoverEdge,
  onOpenSource,
  onClose,
  className,
}: RelationsPanelProps) {
  return (
    <FloatingPanel
      label="Relations"
      heading={
        nodeLabel !== undefined
          ? `Relations of ${nodeLabel}`
          : formatCount(facts.length, "relation")
      }
      actions={
        nodeLabel !== undefined && (
          <button
            type="button"
            onClick={onShowAll}
            className="rounded-sm text-xs text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
          >
            Show all
          </button>
        )
      }
      closeLabel="Hide relations"
      onClose={onClose}
      className={className}
    >
      <ul className="flex flex-col">
        {facts.map((fact, index) => (
          <li
            key={index}
            onPointerEnter={() => onHoverEdge(factEdgeId(fact))}
            onPointerLeave={() => onHoverEdge(undefined)}
            onFocus={() => onHoverEdge(factEdgeId(fact))}
            onBlur={() => onHoverEdge(undefined)}
            className="mt-0.5 rounded-md px-2 py-1.5 text-[13px]/[18px] hover:bg-muted"
          >
            <p>
              {fact.subject}{" "}
              <span className="text-muted-foreground">
                {formatIdentifier(fact.predicate)}
              </span>{" "}
              {fact.object}
            </p>
            <button
              type="button"
              onClick={() => onOpenSource?.(fact.href)}
              className="mt-0.5 rounded-sm text-left text-xs text-primary underline-offset-2 hover:underline focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
            >
              {fact.source}
            </button>
          </li>
        ))}
      </ul>
    </FloatingPanel>
  )
}
