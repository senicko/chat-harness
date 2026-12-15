import assert from "node:assert/strict"
import test from "node:test"

import { canEmbed, isIndexing } from "../src/features/attachments/api.ts"

const attachment = (state, available = true) => ({
  id: "a",
  documentId: "d",
  name: "a.pdf",
  path: "/a.pdf",
  size: 1,
  available,
  index: { ...state, searchable: false },
})

test("queued and running indexes count as indexing", () => {
  for (const state of [
    { state: "queued" },
    { state: "downloading", received: 1, total: 2 },
    { state: "reading" },
    { state: "embedding", done: 1, total: 2 },
    { state: "extracting", done: 1, total: 2 },
  ]) {
    assert.equal(isIndexing({ ...state, searchable: false }), true)
  }

  for (const state of [
    { state: "none" },
    { state: "ready" },
    { state: "failed", message: "x" },
  ]) {
    assert.equal(isIndexing({ ...state, searchable: false }), false)
  }
})

test("only available documents that are not or no longer indexed can be embedded", () => {
  assert.equal(canEmbed(attachment({ state: "none" })), true)
  assert.equal(canEmbed(attachment({ state: "failed", message: "x" })), true)
  assert.equal(canEmbed(attachment({ state: "ready" })), false)
  assert.equal(canEmbed(attachment({ state: "queued" })), false)
  assert.equal(canEmbed(attachment({ state: "none" }, false)), false)
})
