import assert from "node:assert/strict"
import test from "node:test"

import {
  NO_TABS,
  closeTab,
  openTab,
  visibleTabs,
} from "../src/routes/_app/(chat)/-utils/document-tabs.ts"

test("opening a document adds a tab once and activates it", () => {
  const tabs = openTab(openTab(NO_TABS, "a"), "b")

  assert.deepEqual(tabs, { open: ["a", "b"], active: "b" })
  assert.deepEqual(openTab(tabs, "a"), { open: ["a", "b"], active: "a" })
})

test("closing the active tab activates a neighbour", () => {
  const tabs = { open: ["a", "b", "c"], active: "b" }

  assert.deepEqual(closeTab(tabs, "b"), { open: ["a", "c"], active: "c" })
  assert.deepEqual(closeTab({ ...tabs, active: "c" }, "c"), {
    open: ["a", "b"],
    active: "b",
  })
  assert.deepEqual(closeTab(tabs, "a"), { open: ["b", "c"], active: "b" })
  assert.deepEqual(closeTab({ open: ["a"], active: "a" }, "a"), {
    open: [],
    active: undefined,
  })
})

test("tabs of detached documents disappear", () => {
  const tabs = { open: ["a", "b", "c"], active: "c" }

  assert.deepEqual(visibleTabs(tabs, ["a", "b", "c"]), tabs)
  assert.deepEqual(visibleTabs(tabs, ["a", "b"]), {
    open: ["a", "b"],
    active: "b",
  })
  assert.deepEqual(visibleTabs(tabs, []), { open: [], active: undefined })
})
