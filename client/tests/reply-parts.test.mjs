import assert from "node:assert/strict"
import test from "node:test"

import {
  appendPart,
  emptyReply,
  visibleParts,
  withStreamedReply,
} from "../src/routes/_app/(chat)/chats/$chatId/-utils/reply-parts.ts"

const running = {
  type: "tool",
  id: "call_1",
  name: "getTime",
  status: "running",
}

const completed = {
  ...running,
  status: "completed",
  result: "14:37 · Europe/Warsaw",
}

test("coalesces fragments while keeping thoughts on either side of a tool separate", () => {
  const reply = [
    { type: "reasoning", text: "one" },
    { type: "reasoning", text: "." },
    running,
    completed,
    { type: "reasoning", text: "two" },
    { type: "text", text: "14:" },
    { type: "text", text: "37" },
  ].reduce(appendPart, emptyReply)

  assert.deepEqual(reply.parts, [
    { type: "reasoning", text: "one." },
    completed,
    { type: "reasoning", text: "two" },
    { type: "text", text: "14:37" },
  ])
  assert.equal(reply.content, "14:37")
  assert.equal(reply.reasoning, "one.two")
  assert.deepEqual(visibleParts(reply), reply.parts)
  assert.deepEqual(emptyReply.parts, [])
})

test("replayed tool events update the matching row without duplicating it", () => {
  const failed = { ...running, id: "call_2", status: "failed" }

  const reply = [running, completed, failed, completed].reduce(
    appendPart,
    emptyReply
  )

  assert.deepEqual(reply.parts, [completed, failed])
})

test("old messages render their reasoning followed by their answer", () => {
  const message = { reasoning: "one", content: "two", parts: [] }
  assert.deepEqual(visibleParts(message), [
    { type: "reasoning", text: "one" },
    { type: "text", text: "two" },
  ])
})

test("a streamed reply replaces the saved parts of its message only", () => {
  const messages = [
    { id: "m1", content: "hi", reasoning: "", parts: [] },
    { id: "m2", content: "", reasoning: "", parts: [] },
  ]
  const streamed = appendPart(emptyReply, { type: "text", text: "Hello" })

  assert.equal(withStreamedReply(messages, "m2", undefined), messages)
  assert.equal(withStreamedReply(messages, undefined, streamed), messages)
  assert.deepEqual(withStreamedReply(messages, "m2", streamed), [
    messages[0],
    { ...messages[1], ...streamed },
  ])
})
