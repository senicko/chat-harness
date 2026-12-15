import assert from "node:assert/strict"
import test from "node:test"

import { indexStatus } from "../src/routes/_app/(chat)/chats/$chatId/-utils/index-status.ts"

test("idle and finished indexes report nothing", () => {
  assert.equal(indexStatus({ state: "none" }), undefined)
  assert.equal(indexStatus({ state: "ready" }), undefined)
})

test("counted steps report their progress", () => {
  assert.deepEqual(
    indexStatus({ state: "downloading", received: 10, total: 40 }),
    { label: "Downloading search model", progress: { done: 10, total: 40 } }
  )
  assert.deepEqual(indexStatus({ state: "extracting", done: 3, total: 9 }), {
    label: "Reading facts",
    progress: { done: 3, total: 9 },
  })
})

test("failures carry the engine message", () => {
  assert.deepEqual(
    indexStatus({
      state: "failed",
      message: "This PDF has no selectable text.",
    }),
    { label: "This PDF has no selectable text.", failed: true }
  )
})
