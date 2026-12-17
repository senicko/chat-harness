import assert from "node:assert/strict"
import test from "node:test"

import { readToolActivity } from "../src/features/chats/tool-details.ts"
import {
  buildGraph,
  entityKey,
  factEdgeId,
  factsOf,
} from "../src/features/entity-graph/utils/entity-graph.ts"
import {
  graphTabId,
  graphTabs,
  graphTitle,
} from "../src/routes/_app/(chat)/chats/$chatId/-utils/graph-tabs.ts"
import { openDocuments } from "../src/routes/_app/(chat)/chats/$chatId/-utils/open-documents.ts"
import {
  layoutKey,
  settleLayout,
} from "../src/features/entity-graph/utils/force-layout.ts"
import {
  borderPoint,
  edgeLabelFits,
} from "../src/features/entity-graph/utils/graph-geometry.ts"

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

const lookup = (id, status, lookupDetails) => ({
  type: "tool",
  ...readToolActivity({
    id,
    name: "lookUpEntity",
    status,
    details: lookupDetails,
  }),
})

const entityFactsOf = (lookupDetails) =>
  lookup("c1", "completed", lookupDetails).entityFacts

test("entity lookup details are read only in their expected shape", () => {
  assert.deepEqual(entityFactsOf(details), details)
  assert.equal(entityFactsOf(undefined), undefined)
  assert.equal(entityFactsOf({ entities: [], facts: [{}] }), undefined)
  assert.equal(entityFactsOf({ entities: {}, facts: [] }), undefined)
  assert.equal(lookup("c1", "running", details).entityFacts, undefined)
  assert.equal("details" in lookup("c1", "completed", details), false)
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
  const first = settleLayout(graph)
  const ids = [...first.keys()]
  const boxes = [...first.values()]

  assert.deepEqual(settleLayout(graph), first)
  assert.deepEqual(
    ids,
    graph.nodes.map((node) => node.id)
  )

  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i]
      const b = boxes[j]
      const apart =
        Math.abs(a.x - b.x) >= (a.width + b.width) / 2 ||
        Math.abs(a.y - b.y) >= (a.height + b.height) / 2

      assert.ok(apart, `${ids[i]} overlaps ${ids[j]}`)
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

test("each fact points at the edge that draws it", () => {
  const graph = buildGraph(details)
  const edges = new Set(graph.edges.map((edge) => edge.id))

  assert.ok(details.facts.slice(0, 3).every((f) => edges.has(factEdgeId(f))))
  assert.equal(edges.has(factEdgeId(details.facts[3])), false)
})

test("graphs are named after the closest match", () => {
  assert.equal(graphTitle(details), "Two-Phase Commit")
  assert.equal(graphTitle({ entities: [], facts: [] }), "Entity graph")
})

const messages = [
  {
    id: "m1",
    parts: [
      lookup("c1", "completed", details),
      lookup("c2", "running", details),
      lookup("c3", "completed", { entities: [], facts: [] }),
      { type: "tool", id: "c4", name: "getTime", status: "completed" },
    ],
  },
  { id: "m2", parts: [lookup("c1", "completed", details)] },
]

test("only completed lookups that found facts open as graph tabs", () => {
  const tabs = graphTabs(messages)

  assert.deepEqual(
    [...tabs.keys()],
    [graphTabId("m1", "c1"), graphTabId("m2", "c1")]
  )
  assert.deepEqual(tabs.get(graphTabId("m1", "c1")), {
    id: graphTabId("m1", "c1"),
    title: "Two-Phase Commit",
    entityFacts: details,
  })
})

test("graph tabs sit between document tabs and vanish with their message", () => {
  const graph = graphTabId("m1", "c1")
  const attachment = { id: "a", name: "Book.pdf" }
  const tabs = { open: ["a", graph, graphTabId("gone", "c1")], active: graph }

  const shown = openDocuments(tabs, [attachment], graphTabs(messages))

  assert.deepEqual(
    shown.open.map((tab) => [tab.kind, tab.id]),
    [
      ["document", "a"],
      ["graph", graph],
    ]
  )
  assert.equal(shown.active?.kind, "graph")
  assert.equal(openDocuments(tabs, [attachment], new Map()).active?.id, "a")
})

test("layoutKey matches graphs built from equal facts and differs when a fact is added", () => {
  const facts = [fact("Ada", "wrote", "Notes"), fact("Ada", "knew", "Babbage")]
  const entities = [{ name: "Ada", kind: "person", mentions: 3 }]

  const first = buildGraph({ entities, facts })
  const again = buildGraph({
    entities: structuredClone(entities),
    facts: structuredClone(facts),
  })
  const grown = buildGraph({
    entities,
    facts: [...facts, fact("Babbage", "built", "Engine")],
  })

  assert.notEqual(first, again)
  assert.equal(layoutKey(first), layoutKey(again))
  assert.notEqual(layoutKey(first), layoutKey(grown))
})
