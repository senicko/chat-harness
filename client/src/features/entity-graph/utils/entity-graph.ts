import type { EntityFact, EntityFacts } from "@/features/chats/tool-details"
import { formatIdentifier } from "@/lib/format-text"

export interface GraphNode {
  id: string
  label: string
  /** Whether the node is one of the entities that matched the lookup. */
  focus: boolean
}

/** Every fact from one node to another, drawn as a single arrow. */
export interface GraphEdge {
  id: string
  source: string
  target: string
  /** The distinct predicates of the facts, as readable words. */
  label: string
  facts: EntityFact[]
}

export interface EntityGraphData {
  /** Matched entities first, closest match first, then in order of appearance. */
  nodes: GraphNode[]
  edges: GraphEdge[]
}

/** Identifies a name regardless of case, spacing and punctuation. */
export function entityKey(name: string) {
  return name
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean)
    .map((word) => word.toLowerCase())
    .join(" ")
}

const nodeId = (name: string) => entityKey(name) || name

const edgeId = (source: string, target: string) => `${source}\u0000${target}`

/** The id of the edge that draws a fact. */
export function factEdgeId(fact: EntityFact) {
  return edgeId(nodeId(fact.subject), nodeId(fact.object))
}

/**
 * Turns facts into a graph with one node per distinct name. A fact whose subject and object
 * share a name adds no edge, and names without an edge are left out.
 */
export function buildGraph({ entities, facts }: EntityFacts): EntityGraphData {
  const nodes = new Map<string, GraphNode>()
  const edges = new Map<string, GraphEdge>()

  const addNode = (name: string, focus: boolean) => {
    const id = nodeId(name)
    const existing = nodes.get(id)

    if (existing) {
      existing.focus ||= focus

      return id
    }

    nodes.set(id, { id, label: name.trim(), focus })

    return id
  }

  for (const entity of entities) {
    addNode(entity.name, true)
  }

  for (const fact of facts) {
    const source = addNode(fact.subject, false)
    const target = addNode(fact.object, false)

    if (source === target) {
      continue
    }

    const id = edgeId(source, target)
    const edge = edges.get(id) ?? { id, source, target, label: "", facts: [] }

    edge.facts.push(fact)
    edges.set(id, edge)
  }

  for (const edge of edges.values()) {
    edge.label = [
      ...new Set(edge.facts.map((fact) => formatIdentifier(fact.predicate))),
    ].join(", ")
  }

  const connected = new Set(
    [...edges.values()].flatMap((edge) => [edge.source, edge.target])
  )

  return {
    nodes: [...nodes.values()].filter((node) => connected.has(node.id)),
    edges: [...edges.values()],
  }
}

/** The id of the node that matched the lookup best. */
export function focusNode({ nodes }: EntityGraphData) {
  return nodes.find((node) => node.focus)?.id
}

/** The ids of a node, its edges and the nodes at their other ends. */
function neighborhood({ edges }: EntityGraphData, id: string) {
  const touching = edges.filter(
    (edge) => edge.source === id || edge.target === id
  )

  return {
    nodes: new Set([
      id,
      ...touching.flatMap((edge) => [edge.source, edge.target]),
    ]),
    edges: new Set(touching.map((edge) => edge.id)),
  }
}

interface GraphHighlightOptions {
  /** The node the graph is narrowed to. */
  selected?: string
  /** A node whose edges are lit. */
  activeNode?: string
  /** An edge to light instead of the edges of the active node. */
  activeEdge?: string
  /** Whether a node has a place in the drawing. */
  placed: (id: string) => boolean
}

/**
 * What a drawing of a graph shows and emphasizes. A selected node that has a place narrows the
 * graph to its neighborhood. An active edge that is shown is lit alone, otherwise the shown edges
 * of the active node are lit. Lit nodes are the ends of the lit edges and the active node.
 * Focused is true while a node or an edge is active.
 */
export function graphHighlight(
  graph: EntityGraphData,
  { selected, activeNode, activeEdge, placed }: GraphHighlightOptions
) {
  const shown =
    selected !== undefined && placed(selected)
      ? neighborhood(graph, selected)
      : undefined
  const isShownNode = (id: string) => !shown || shown.nodes.has(id)
  const isShownEdge = (id: string) => !shown || shown.edges.has(id)

  const edgeActive =
    activeEdge !== undefined &&
    isShownEdge(activeEdge) &&
    graph.edges.some((edge) => edge.id === activeEdge)
  const litEdges = new Set(
    graph.edges
      .filter((edge) =>
        edgeActive
          ? edge.id === activeEdge
          : edge.source === activeNode || edge.target === activeNode
      )
      .map((edge) => edge.id)
      .filter(isShownEdge)
  )
  const litNodes = new Set(
    graph.edges
      .filter((edge) => litEdges.has(edge.id))
      .flatMap((edge) => [edge.source, edge.target])
  )

  if (!edgeActive && activeNode !== undefined) {
    litNodes.add(activeNode)
  }

  return {
    isShownNode,
    isShownEdge,
    litEdges,
    litNodes,
    focused: edgeActive || activeNode !== undefined,
  }
}

/** The facts that have the node as subject or object, or every fact without a node. */
export function factsOf(facts: EntityFact[], id: string | undefined) {
  if (id === undefined) {
    return facts
  }

  return facts.filter(
    (fact) => entityKey(fact.subject) === id || entityKey(fact.object) === id
  )
}
