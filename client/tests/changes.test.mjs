import assert from "node:assert/strict"
import test from "node:test"

import { changedQueryKeys } from "../src/features/chats/changes.ts"

test("engine changes refresh only the data the method touches", () => {
  assert.deepEqual(changedQueryKeys("attachDocument"), [["attachments"]])
  assert.deepEqual(changedQueryKeys("chooseModel"), [["inference"]])
  assert.deepEqual(changedQueryKeys("archiveChat"), [
    ["chats", "list"],
    ["chats", "archived"],
  ])
})

test("unknown or missing methods refresh every engine query", () => {
  const everything = [["chats"], ["attachments"], ["inference"]]

  assert.deepEqual(changedQueryKeys(null), everything)
  assert.deepEqual(changedQueryKeys("toString"), everything)
})
