import {
  forceLink,
  forceManyBody,
  forceSimulation,
  forceX,
  forceY,
  type Force,
  type Simulation,
  type SimulationLinkDatum,
  type SimulationNodeDatum,
} from "d3-force"

import {
  edgeLabelWidth,
  NODE_GAP,
  nodeLabel,
  nodeSize,
  separate,
  type Box,
} from "./graph-geometry"
import type { EntityGraphData } from "./entity-graph"

interface LayoutNode extends SimulationNodeDatum {
  id: string
  width: number
  height: number
  focus: boolean
}

interface LayoutLink extends SimulationLinkDatum<LayoutNode> {
  label: string
}

/** A running spring layout of a graph. */
export type GraphSimulation = Simulation<LayoutNode, LayoutLink>

const ARROW_LENGTH = { min: 40, max: 140 }

/** Pushes overlapping node boxes apart along the axis where they overlap least. */
function collideBoxes(): Force<LayoutNode, LayoutLink> {
  let nodes: LayoutNode[] = []

  const force = () => {
    for (let i = 0; i < nodes.length; i++) {
      for (let j = i + 1; j < nodes.length; j++) {
        const a = nodes[i]
        const b = nodes[j]
        const dx = b.x! + b.vx! - (a.x! + a.vx!)
        const dy = b.y! + b.vy! - (a.y! + a.vy!)
        const overlapX = (a.width + b.width) / 2 + NODE_GAP - Math.abs(dx)
        const overlapY = (a.height + b.height) / 2 + NODE_GAP - Math.abs(dy)

        if (overlapX <= 0 || overlapY <= 0) {
          continue
        }

        if (overlapX < overlapY) {
          const shift = (overlapX / 2) * (dx < 0 ? -1 : 1)

          a.vx! -= shift
          b.vx! += shift
        } else {
          const shift = (overlapY / 2) * (dy < 0 ? -1 : 1)

          a.vy! -= shift
          b.vy! += shift
        }
      }
    }
  }

  force.initialize = (initial: LayoutNode[]) => {
    nodes = initial
  }

  return force
}

const linkDistance = ({ source, target, label }: LayoutLink) => {
  const { width: sourceWidth } = source as LayoutNode
  const { width: targetWidth } = target as LayoutNode
  const arrow = Math.min(
    Math.max(edgeLabelWidth(label), ARROW_LENGTH.min),
    ARROW_LENGTH.max
  )

  return (sourceWidth + targetWidth) / 2 + arrow
}

/**
 * Creates a stopped spring layout of a graph centered on the origin, with matched entities pulled
 * toward the middle and the graph spread wider than it is tall. The same graph always settles the
 * same way.
 */
export function createSimulation(graph: EntityGraphData): GraphSimulation {
  const nodes = graph.nodes.map((node) => ({
    id: node.id,
    focus: node.focus,
    ...nodeSize(nodeLabel(node.label)),
  }))
  const links = graph.edges.map((edge) => ({
    source: edge.source,
    target: edge.target,
    label: edge.label,
  }))

  return forceSimulation<LayoutNode, LayoutLink>(nodes)
    .force(
      "link",
      forceLink<LayoutNode, LayoutLink>(links)
        .id((node) => node.id)
        .distance(linkDistance)
    )
    .force("charge", forceManyBody<LayoutNode>().strength(-300))
    .force(
      "x",
      forceX<LayoutNode>(0).strength((node) => (node.focus ? 0.12 : 0.03))
    )
    .force(
      "y",
      forceY<LayoutNode>(0).strength((node) => (node.focus ? 0.3 : 0.1))
    )
    .force("collide", collideBoxes())
    .stop()
}

/** Identifies everything about a graph that changes its layout. Equal graphs give equal keys. */
export function layoutKey(graph: EntityGraphData) {
  return JSON.stringify([
    graph.nodes.map((node) => [node.id, node.label, node.focus]),
    graph.edges.map((edge) => [edge.source, edge.target, edge.label]),
  ])
}

/** The current place of every node of a simulation, by node id. */
export function simulationBoxes(simulation: GraphSimulation) {
  return new Map<string, Box>(
    simulation
      .nodes()
      .map((node) => [
        node.id,
        { x: node.x!, y: node.y!, width: node.width, height: node.height },
      ])
  )
}

/** Runs a spring layout to rest at once and returns where every node ends up, without overlaps. */
export function settleLayout(graph: EntityGraphData) {
  const simulation = createSimulation(graph)
  const steps = Math.ceil(
    Math.log(simulation.alphaMin()) / Math.log(1 - simulation.alphaDecay())
  )

  simulation.tick(steps)

  const boxes = simulationBoxes(simulation)

  separate([...boxes.values()])

  return boxes
}
