import { useState } from "react"
import { Maximize2Icon } from "lucide-react"

import { Button } from "@/components/ui/button"
import type { EntityFacts } from "@/features/chats/tool-details"
import { formatIdentifier } from "@/lib/format-text"

import { GraphDrawing } from "./components/graph-drawing"
import { buildGraph, factsOf, focusNode } from "./utils/entity-graph"
import { settleLayout } from "./utils/force-layout"
import { isNodeTarget } from "./utils/graph-events"
import { bounds } from "./utils/graph-geometry"

const MARGIN = 16

interface EntityGraphProps {
  entityFacts: EntityFacts
  /** Opens the citation link of a fact. */
  onOpenSource?: (href: string) => void
  /** Opens the graph in a document pane tab. */
  onExpand?: () => void
}

/** Draws the facts of an entity lookup as a graph above the list of facts of the selected node. */
export function EntityGraph({
  entityFacts,
  onOpenSource,
  onExpand,
}: EntityGraphProps) {
  const graph = buildGraph(entityFacts)
  const boxes = settleLayout(graph)
  const area = bounds(boxes.values())

  const [selected, setSelected] = useState(focusNode(graph))
  const [hovered, setHovered] = useState<string>()

  const selectedNode = graph.nodes.find((node) => node.id === selected)
  const facts = factsOf(entityFacts.facts, selected)

  const toggle = (id: string) =>
    setSelected((current) => (current === id ? undefined : id))

  return (
    <figure className="mt-2 overflow-hidden rounded-xl border bg-background text-foreground">
      <div className="relative">
        <div
          onClick={(event) => {
            if (!isNodeTarget(event.target)) {
              setSelected(undefined)
            }
          }}
          className="max-h-96 overflow-y-auto bg-muted"
        >
          <svg
            width={area.width + MARGIN * 2}
            height={area.height + MARGIN * 2}
            viewBox={`${area.x - MARGIN} ${area.y - MARGIN} ${area.width + MARGIN * 2} ${area.height + MARGIN * 2}`}
            className="mx-auto block h-auto max-w-full"
          >
            <GraphDrawing
              graph={graph}
              boxes={boxes}
              selected={selected}
              activeNode={hovered ?? selected}
              onToggle={toggle}
              onHoverNode={setHovered}
            />
          </svg>
        </div>
        {onExpand && (
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label="Open graph in a tab"
            title="Open graph in a tab"
            onClick={onExpand}
            className="absolute top-1.5 right-1.5 text-muted-foreground"
          >
            <Maximize2Icon />
          </Button>
        )}
      </div>
      <figcaption className="border-t px-3 py-2 text-xs/[18px]">
        <div className="-mx-3 flex items-baseline justify-between gap-2 border-b px-3 pb-2 text-muted-foreground">
          <span className="min-w-0 truncate">
            {selectedNode ? `Facts about ${selectedNode.label}` : "All facts"}
          </span>
          {selectedNode && (
            <button
              type="button"
              onClick={() => setSelected(undefined)}
              className="shrink-0 rounded-sm hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
            >
              Show all
            </button>
          )}
        </div>
        <ul className="mt-1 max-h-40 overflow-y-auto">
          {facts.map((fact, index) => (
            <li key={index} className="flex items-baseline gap-2 py-0.5">
              <span className="min-w-0 flex-1">
                {fact.subject}{" "}
                <span className="text-muted-foreground">
                  {formatIdentifier(fact.predicate)}
                </span>{" "}
                {fact.object}
              </span>
              <button
                type="button"
                onClick={() => onOpenSource?.(fact.href)}
                className="shrink-0 rounded-sm text-primary underline-offset-2 hover:underline focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
              >
                {fact.source}
              </button>
            </li>
          ))}
        </ul>
      </figcaption>
    </figure>
  )
}
