import { useId, type KeyboardEvent } from "react"

import { cn } from "@/lib/utils"

import { graphHighlight, type EntityGraphData } from "../utils/entity-graph"
import {
  arrowBetween,
  edgeLabelFits,
  nodeLabel,
  type Box,
} from "../utils/graph-geometry"

interface GraphDrawingProps {
  graph: EntityGraphData
  /** Where every node is, by node id. Nodes without a place are left out. */
  boxes: Map<string, Box>
  selected?: string
  /** A node whose arrows are highlighted. */
  activeNode?: string
  /** An arrow to highlight instead of the arrows of the active node. */
  activeEdge?: string
  onToggle: (id: string) => void
  onHoverNode: (id: string | undefined) => void
}

/**
 * Draws the nodes and arrows of a graph inside an SVG, in graph coordinates. Labels of highlighted
 * arrows are shown when they fit.
 */
export function GraphDrawing({
  graph,
  boxes,
  selected,
  activeNode,
  activeEdge,
  onToggle,
  onHoverNode,
}: GraphDrawingProps) {
  const markerId = `entity-graph-${useId().replace(/[^\w-]/g, "")}`

  const { isShownNode, isShownEdge, litEdges, litNodes, focused } =
    graphHighlight(graph, {
      selected,
      activeNode,
      activeEdge,
      placed: (id) => boxes.has(id),
    })

  const toggleWithKey = (event: KeyboardEvent, id: string) => {
    if (event.key !== "Enter" && event.key !== " ") {
      return
    }

    event.preventDefault()

    onToggle(id)
  }

  return (
    <g role="group" aria-label="Entity graph" className="font-sans">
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

        const highlighted = litEdges.has(edge.id)

        return (
          <Edge
            key={edge.id}
            source={source}
            target={target}
            marker={`url(#${markerId}-${highlighted ? "active" : "idle"})`}
            highlighted={highlighted}
            dimmed={focused && !highlighted}
            hidden={!isShownEdge(edge.id)}
          />
        )
      })}
      {graph.nodes.map((node) => {
        const box = boxes.get(node.id)

        if (!box) {
          return null
        }

        const isSelected = node.id === selected
        const hidden = !isShownNode(node.id)
        const dimmed = focused && !litNodes.has(node.id)

        return (
          <g
            key={node.id}
            data-graph-node
            role="button"
            tabIndex={hidden ? -1 : 0}
            aria-hidden={hidden || undefined}
            aria-pressed={isSelected}
            aria-label={node.label}
            transform={`translate(${box.x - box.width / 2} ${box.y - box.height / 2})`}
            onClick={() => onToggle(node.id)}
            onKeyDown={(event) => toggleWithKey(event, node.id)}
            onPointerEnter={() => onHoverNode(node.id)}
            onPointerLeave={() => onHoverNode(undefined)}
            onFocus={() => onHoverNode(node.id)}
            onBlur={() => onHoverNode(undefined)}
            className={cn(
              "cursor-pointer transition-opacity outline-none",
              dimmed && "opacity-40",
              hidden && "pointer-events-none opacity-0"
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
              {nodeLabel(node.label)}
            </text>
          </g>
        )
      })}
      {graph.edges.map((edge) => {
        const source = boxes.get(edge.source)
        const target = boxes.get(edge.target)

        if (!source || !target || !litEdges.has(edge.id)) {
          return null
        }

        const { start, end } = arrowBetween(source, target)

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
    </g>
  )
}

interface EdgeProps {
  source: Box
  target: Box
  marker: string
  highlighted: boolean
  dimmed: boolean
  hidden: boolean
}

function Edge({
  source,
  target,
  marker,
  highlighted,
  dimmed,
  hidden,
}: EdgeProps) {
  const { start, end } = arrowBetween(source, target)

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
        dimmed && "opacity-40",
        hidden && "opacity-0"
      )}
    />
  )
}
