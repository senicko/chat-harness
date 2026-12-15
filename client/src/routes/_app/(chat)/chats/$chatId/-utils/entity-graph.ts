import { formatIdentifier } from "@/lib/format-text"

import type { EntityFact, EntityFacts } from "./entity-facts"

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

/**
 * Turns facts into a graph with one node per distinct name. A fact whose subject and object
 * share a name adds no edge, and names without an edge are left out.
 */
export function buildGraph({ entities, facts }: EntityFacts): EntityGraphData {
  const nodes = new Map<string, GraphNode>()
  const edges = new Map<string, GraphEdge>()

  const node = (name: string, focus: boolean) => {
    const id = entityKey(name) || name
    const existing = nodes.get(id)

    if (existing) {
      existing.focus ||= focus
      return id
    }

    nodes.set(id, { id, label: name.trim(), focus })

    return id
  }

  for (const entity of entities) {
    node(entity.name, true)
  }

  for (const fact of facts) {
    const source = node(fact.subject, false)
    const target = node(fact.object, false)

    if (source === target) {
      continue
    }

    const id = `${source}\u0000${target}`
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

/** The facts that have the node as subject or object, or every fact without a node. */
export function factsOf(facts: EntityFact[], id: string | undefined) {
  if (id === undefined) {
    return facts
  }

  return facts.filter(
    (fact) => entityKey(fact.subject) === id || entityKey(fact.object) === id
  )
}
