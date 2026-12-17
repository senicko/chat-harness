import { useState } from "react"
import { LocateFixedIcon, TableOfContentsIcon } from "lucide-react"

import {
  FloatingToolbar,
  ToolbarGroup,
  ToolbarToggle,
  ZoomControls,
} from "@/components/floating-toolbar"
import { Button } from "@/components/ui/button"
import type { EntityFacts } from "@/features/chats/tool-details"
import { cn } from "@/lib/utils"

import { GraphDrawing } from "./components/graph-drawing"
import { RelationsPanel } from "./components/relations-panel"
import { useForceLayout } from "./hooks/use-force-layout"
import { MAX_ZOOM, MIN_ZOOM, usePanZoom } from "./hooks/use-pan-zoom"
import { buildGraph, factsOf } from "./utils/entity-graph"
import { isNodeTarget } from "./utils/graph-events"
import { bounds } from "./utils/graph-geometry"

interface GraphViewProps {
  entityFacts: EntityFacts
  /** Opens the citation link of a fact. */
  onOpenSource?: (href: string) => void
  className?: string
}

/**
 * The graph of an entity lookup filling a view that pans and zooms, under a floating list of
 * every relation it found. The layout animates into place and centers itself once it settles.
 * Selecting a node narrows the list to its relations, and pointing at a relation highlights its
 * arrow.
 */
export function GraphView({
  entityFacts,
  onOpenSource,
  className,
}: GraphViewProps) {
  const graph = buildGraph(entityFacts)

  const [svg, setSvg] = useState<SVGSVGElement | null>(null)
  const [selected, setSelected] = useState<string>()
  const [hoveredNode, setHoveredNode] = useState<string>()
  const [hoveredEdge, setHoveredEdge] = useState<string>()
  const [relationsOpen, setRelationsOpen] = useState(true)
  const view = usePanZoom(svg)

  const boxes = useForceLayout(graph, (settled) => {
    if (!view.touched) {
      view.fit(bounds(settled.values()))
    }
  })

  const selectedNode = graph.nodes.find((node) => node.id === selected)
  const facts = factsOf(entityFacts.facts, selected)

  const zoom = view.transform.k

  const toggle = (id: string) =>
    setSelected((current) => (current === id ? undefined : id))

  return (
    <div className={cn("relative min-h-0 overflow-hidden bg-muted", className)}>
      <svg
        ref={setSvg}
        onClick={(event) => {
          if (!isNodeTarget(event.target)) {
            setSelected(undefined)
          }
        }}
        className="absolute inset-0 size-full cursor-grab touch-none select-none active:cursor-grabbing"
      >
        <g transform={view.transform.toString()}>
          <GraphDrawing
            graph={graph}
            boxes={boxes}
            selected={selected}
            activeNode={hoveredNode ?? selected}
            activeEdge={hoveredEdge}
            onToggle={toggle}
            onHoverNode={setHoveredNode}
          />
        </g>
      </svg>
      {relationsOpen && (
        <RelationsPanel
          facts={facts}
          nodeLabel={selectedNode?.label}
          onShowAll={() => setSelected(undefined)}
          onHoverEdge={setHoveredEdge}
          onOpenSource={onOpenSource}
          onClose={() => setRelationsOpen(false)}
          className="absolute top-2 left-2 z-10 max-h-[calc(100%-1rem)] max-w-[calc(100%-1rem)]"
        />
      )}
      <FloatingToolbar
        label="Graph view"
        className="absolute bottom-2 left-1/2 z-20 w-max -translate-x-1/2"
      >
        <ToolbarGroup label="Panels">
          <ToolbarToggle
            pressed={relationsOpen}
            onPressedChange={setRelationsOpen}
            label="Show relations"
            pressedLabel="Hide relations"
          >
            <TableOfContentsIcon />
          </ToolbarToggle>
        </ToolbarGroup>
        <ToolbarGroup label="Zoom">
          <ZoomControls
            zoom={zoom}
            min={MIN_ZOOM}
            max={MAX_ZOOM}
            onZoomIn={view.zoomIn}
            onZoomOut={view.zoomOut}
            onReset={() => view.zoomTo(1)}
            resetLabel="Actual size"
          />
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Center graph"
            title="Center graph"
            onClick={() => view.fit(bounds(boxes.values()))}
          >
            <LocateFixedIcon />
          </Button>
        </ToolbarGroup>
      </FloatingToolbar>
    </div>
  )
}
