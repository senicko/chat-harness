import assert from "node:assert/strict"
import test from "node:test"

import { parseEntityFacts } from "../src/routes/_app/(chat)/chats/$chatId/-utils/entity-facts.ts"
import {
  buildGraph,
  entityKey,
  factsOf,
} from "../src/routes/_app/(chat)/chats/$chatId/-utils/entity-graph.ts"
import {
  borderPoint,
  edgeLabelFits,
  layoutGraph,
  nodeSize,
} from "../src/routes/_app/(chat)/chats/$chatId/-utils/graph-layout.ts"

const fact = (subject, predicate, object) => ({
  subject,
  predicate,
  object,
  confidence: 0.9,
  source: "Book.pdf, p. 3",
  href: "pdf:1a2b3c4d/3",
})

const details = {
  entities: [{ name: "Two-Phase Commit", kind: "method", mentions: 4 }],
  facts: [
    fact("Two-Phase Commit", "is_a", "atomic commit protocol"),
    fact("two phase commit", "uses", "transaction coordinator"),
    fact("transaction coordinator", "may_block", "Two-Phase Commit"),
    fact("Two-Phase Commit", "is_a", "two-phase commit"),
  ],
}

test("entity lookup details are read only in their expected shape", () => {
  assert.deepEqual(parseEntityFacts(details), details)
  assert.equal(parseEntityFacts(undefined), undefined)
  assert.equal(parseEntityFacts({ entities: [], facts: [{}] }), undefined)
  assert.equal(parseEntityFacts({ entities: {}, facts: [] }), undefined)
})

test("spellings of one name share a node and facts become labelled edges", () => {
  const graph = buildGraph(details)

  assert.equal(entityKey(" Two-Phase  commit "), "two phase commit")
  assert.deepEqual(
    graph.nodes.map((node) => [node.label, node.focus]),
    [
      ["Two-Phase Commit", true],
      ["atomic commit protocol", false],
      ["transaction coordinator", false],
    ]
  )
  assert.deepEqual(
    graph.edges.map((edge) => [edge.source, edge.target, edge.label]),
    [
      ["two phase commit", "atomic commit protocol", "is a"],
      ["two phase commit", "transaction coordinator", "uses"],
      ["transaction coordinator", "two phase commit", "may block"],
    ]
  )
  assert.equal(factsOf(details.facts, "atomic commit protocol").length, 1)
  assert.equal(factsOf(details.facts, undefined).length, 4)
})

test("layouts are repeatable and keep labels apart", () => {
  const graph = buildGraph({
    entities: details.entities,
    facts: Array.from({ length: 24 }, (_, index) =>
      fact("Two-Phase Commit", "relates_to", `concept number ${index}`)
    ),
  })
  const nodes = graph.nodes.map((node) => ({
    id: node.id,
    size: nodeSize(node.label),
    focus: node.focus,
  }))
  const first = layoutGraph(nodes, graph.edges)
  const boxes = [...first.values()]

  assert.deepEqual(layoutGraph(nodes, graph.edges), first)

  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i]
      const b = boxes[j]
      const apart =
        Math.abs(a.x - b.x) >= (a.width + b.width) / 2 ||
        Math.abs(a.y - b.y) >= (a.height + b.height) / 2

      assert.ok(apart, `${nodes[i].id} overlaps ${nodes[j].id}`)
    }
  }
})

test("arrows end at the border of the target box", () => {
  const box = { x: 0, y: 0, width: 40, height: 20 }

  assert.deepEqual(borderPoint({ x: 100, y: 0 }, box, 0), { x: 20, y: 0 })
  assert.deepEqual(borderPoint({ x: 0, y: -50 }, box, 0), { x: 0, y: -10 })
  assert.deepEqual(borderPoint({ x: 0, y: 0 }, box), { x: 0, y: 0 })
})

test("edge labels show only where the line between nodes is long enough", () => {
  const start = { x: 0, y: 0 }

  assert.equal(edgeLabelFits(start, { x: 100, y: 0 }, "is a"), true)
  assert.equal(
    edgeLabelFits(start, { x: 30, y: 0 }, "decides to commit"),
    false
  )
  assert.equal(edgeLabelFits(start, { x: 0, y: 40 }, "decides to commit"), true)
  assert.equal(edgeLabelFits(start, start, "is a"), false)
})
