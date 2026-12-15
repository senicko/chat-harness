import { useId, useState, type KeyboardEvent } from "react"

import { formatIdentifier, truncateWithEllipsis } from "@/lib/format-text"
import { cn } from "@/lib/utils"

import type { EntityFacts } from "../-utils/entity-facts"
import { buildGraph, factsOf, type GraphNode } from "../-utils/entity-graph"
import {
  borderPoint,
  bounds,
  edgeLabelFits,
  layoutGraph,
  nodeSize,
  type Box,
} from "../-utils/graph-layout"

const MAX_LABEL = 32
const MARGIN = 16

interface EntityGraphProps {
  data: EntityFacts
  /** Opens the citation link of a fact. */
  onOpenSource?: (href: string) => void
}

const nodeLabel = (node: GraphNode) =>
  truncateWithEllipsis(node.label, MAX_LABEL)

/** Draws the facts of an entity lookup as a graph above the list of facts of the selected node. */
export function EntityGraph({ data, onOpenSource }: EntityGraphProps) {
  const graph = buildGraph(data)
  const boxes = layoutGraph(
    graph.nodes.map((node) => ({
      id: node.id,
      size: nodeSize(nodeLabel(node)),
      focus: node.focus,
    })),
    graph.edges
  )
  const area = bounds(boxes.values())

  const markerId = `entity-graph-${useId().replace(/[^\w-]/g, "")}`
  const [selected, setSelected] = useState(
    graph.nodes.find((node) => node.focus)?.id
  )
  const [hovered, setHovered] = useState<string>()

  const active = hovered ?? selected
  const selectedNode = graph.nodes.find((node) => node.id === selected)
  const facts = factsOf(data.facts, selected)

  const neighbors = new Set(
    graph.edges.flatMap((edge) =>
      edge.source === active
        ? [edge.target]
        : edge.target === active
          ? [edge.source]
          : []
    )
  )

  const toggle = (id: string) =>
    setSelected((current) => (current === id ? undefined : id))

  const toggleWithKey = (event: KeyboardEvent, id: string) => {
    if (event.key !== "Enter" && event.key !== " ") {
      return
    }

    event.preventDefault()

    toggle(id)
  }

  return (
    <figure className="mt-2 overflow-hidden rounded-xl border bg-background text-foreground">
      <div className="max-h-96 overflow-y-auto bg-muted">
        <svg
          role="group"
          aria-label="Entity graph"
          width={area.width + MARGIN * 2}
          height={area.height + MARGIN * 2}
          viewBox={`${area.x - MARGIN} ${area.y - MARGIN} ${area.width + MARGIN * 2} ${area.height + MARGIN * 2}`}
          className="mx-auto block h-auto max-w-full font-sans"
        >
          <defs>
            {(["idle", "active"] as const).map((state) => (
              <marker
                key={state}
                id={`${markerId}-${state}`}
                markerUnits="userSpaceOnUse"
                markerWidth={8}
                markerHeight={8}
                refX={7}
                refY={4}
                orient="auto"
              >
                <path
                  d="M0,0 L8,4 L0,8 z"
                  className={
                    state === "active"
                      ? "fill-muted-foreground"
                      : "fill-muted-foreground/40"
                  }
                />
              </marker>
            ))}
          </defs>
          {graph.edges.map((edge) => {
            const source = boxes.get(edge.source)
            const target = boxes.get(edge.target)

            if (!source || !target) {
              return null
            }

            const highlighted = edge.source === active || edge.target === active

            return (
              <Edge
                key={edge.id}
                source={source}
                target={target}
                marker={`url(#${markerId}-${highlighted ? "active" : "idle"})`}
                highlighted={highlighted}
                dimmed={active !== undefined && !highlighted}
              />
            )
          })}
          {graph.nodes.map((node) => {
            const box = boxes.get(node.id)

            if (!box) {
              return null
            }

            const isSelected = node.id === selected
            const dimmed =
              active !== undefined &&
              node.id !== active &&
              !neighbors.has(node.id)

            return (
              <g
                key={node.id}
                role="button"
                tabIndex={0}
                aria-pressed={isSelected}
                aria-label={node.label}
                transform={`translate(${box.x - box.width / 2} ${box.y - box.height / 2})`}
                onClick={() => toggle(node.id)}
                onKeyDown={(event) => toggleWithKey(event, node.id)}
                onPointerEnter={() => setHovered(node.id)}
                onPointerLeave={() => setHovered(undefined)}
                onFocus={() => setHovered(node.id)}
                onBlur={() => setHovered(undefined)}
                className={cn(
                  "cursor-pointer transition-opacity outline-none",
                  dimmed && "opacity-40"
                )}
              >
                <title>{node.label}</title>
                <rect
                  width={box.width}
                  height={box.height}
                  rx={6}
                  className={cn(
                    node.focus
                      ? "fill-primary stroke-primary"
                      : "fill-background stroke-border",
                    isSelected && "stroke-ring",
                    "[g:focus-visible>&]:stroke-ring"
                  )}
                  strokeWidth={isSelected ? 2 : 1}
                />
                <text
                  x={box.width / 2}
                  y={box.height / 2}
                  textAnchor="middle"
                  dominantBaseline="central"
                  className={cn(
                    "text-xs",
                    node.focus ? "fill-primary-foreground" : "fill-foreground"
                  )}
                >
                  {nodeLabel(node)}
                </text>
              </g>
            )
          })}
          {graph.edges.map((edge) => {
            const source = boxes.get(edge.source)
            const target = boxes.get(edge.target)

            if (
              !source ||
              !target ||
              (edge.source !== active && edge.target !== active)
            ) {
              return null
            }

            const start = borderPoint(target, source, 0)
            const end = borderPoint(source, target)

            if (!edgeLabelFits(start, end, edge.label)) {
              return null
            }

            return (
              <text
                key={edge.id}
                x={(start.x + end.x) / 2}
                y={(start.y + end.y) / 2}
                textAnchor="middle"
                dominantBaseline="central"
                className="pointer-events-none fill-muted-foreground stroke-muted [stroke-width:4px] text-[10px] [paint-order:stroke]"
              >
                {edge.label}
              </text>
            )
          })}
        </svg>
      </div>
      <figcaption className="border-t px-3 py-2 text-xs/[18px]">
        <div className="flex items-baseline justify-between gap-2 text-muted-foreground">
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

interface EdgeProps {
  source: Box
  target: Box
  marker: string
  highlighted: boolean
  dimmed: boolean
}

function Edge({ source, target, marker, highlighted, dimmed }: EdgeProps) {
  const start = borderPoint(target, source, 0)
  const end = borderPoint(source, target)

  return (
    <line
      x1={start.x}
      y1={start.y}
      x2={end.x}
      y2={end.y}
      markerEnd={marker}
      className={cn(
        "transition-opacity",
        highlighted ? "stroke-muted-foreground" : "stroke-muted-foreground/40",
        dimmed && "opacity-40"
      )}
    />
  )
}
