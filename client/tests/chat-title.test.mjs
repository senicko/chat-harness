import assert from "node:assert/strict"
import test from "node:test"

import { truncateWithEllipsis } from "../src/lib/format-text.ts"
import { chatTitle } from "../src/routes/_app/(chat)/-utils/chat-title.ts"

test("chat titles use the first line of the prompt", () => {
  assert.equal(chatTitle("  Plan a trip \nwith details"), "Plan a trip")
  assert.equal(chatTitle("x".repeat(80)), `${"x".repeat(59)}…`)
})

test("truncation counts code points and keeps short text", () => {
  assert.equal(truncateWithEllipsis("short", 10), "short")
  assert.equal(truncateWithEllipsis("ab cd", 4), "ab…")
  assert.equal(truncateWithEllipsis("😀😀😀", 2), "😀…")
  assert.equal(truncateWithEllipsis("text", 0), "")
})
