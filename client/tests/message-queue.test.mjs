import assert from "node:assert/strict"
import test from "node:test"

import { messageQueue } from "../src/routes/_app/(chat)/chats/$chatId/-utils/message-queue.ts"

test("stacking prompts keeps the current stream and moves the shared action", () => {
  const reply = { id: "a", status: "generating" }
  const first = { id: "q1", status: "queued" }
  const last = { id: "q2", status: "queued", clientRequestId: "request" }

  const pending = { content: "follow-up", clientRequestId: "request" }

  assert.equal(
    messageQueue([reply, first], pending).pendingPrompt,
    pending.content
  )

  assert.deepEqual(messageQueue([reply, first, last], pending), {
    reply,
    anchor: last,
    count: 2,
    pendingPrompt: undefined,
  })
})

for (const status of ["failed", "interrupted"]) {
  test(`the queue can resume after the previous reply was ${status}`, () => {
    const prior = { id: "a", status }
    const queued = { id: "q", status: "queued" }

    const paused = messageQueue([prior, queued])

    assert.equal(paused.reply, undefined)
    assert.equal(paused.anchor, queued)

    const next = { id: "b", status: "generating" }
    const resumed = messageQueue([
      prior,
      { ...queued, status: "completed" },
      next,
    ])

    assert.equal(resumed.reply, next)
    assert.equal(resumed.count, 0)
    assert.equal(resumed.anchor, undefined)
  })
}
