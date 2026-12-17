import assert from "node:assert/strict"
import test from "node:test"

import {
  groupBySource,
  newChatModel,
  pickable,
  pickerShortList,
  pinned,
  searchModels,
  searchText,
  sourceLabel,
} from "../src/features/inference/models.ts"

const local = {
  revision: "local",
  provider: "local",
  endpoint: "",
  model: "google/gemma-3-4b-it-GGUF:Q4_K_M",
  hasKey: false,
}
const remote = {
  revision: "remote",
  provider: "custom",
  endpoint: "https://api.example.org/v1/chat/completions",
  model: "gpt",
  hasKey: true,
}

const claude = {
  revision: "claude",
  provider: "anthropic",
  endpoint: "https://api.anthropic.com/v1/messages",
  model: "claude-sonnet-5-5",
  hasKey: true,
}

const item = (selection, isPinned, state) => ({
  ...selection,
  size: null,
  pinned: isPinned,
  connectionId: null,
  status: { state },
})

test("downloaded and provider models are pickable, and pins pick the short list", () => {
  const library = [
    item(local, true, "ready"),
    item(remote, false, "ready"),
    item({ ...local, revision: "missing" }, true, "missing"),
  ]

  assert.deepEqual(
    pickable(library).map((entry) => entry.revision),
    ["local", "remote"]
  )
  assert.deepEqual(
    pinned(library).map((entry) => entry.revision),
    ["local"]
  )
  assert.deepEqual(pickable(), [])
})

test("models group by source in first appearance order and search by name, ID and source", () => {
  const second = { ...remote, revision: "second" }

  assert.deepEqual(
    groupBySource([remote, local, second]).map(({ label, items }) => [
      label,
      items.map((entry) => entry.revision),
    ]),
    [
      ["api.example.org", ["remote", "second"]],
      ["llama.cpp", ["local"]],
    ]
  )
  assert.equal(searchText(claude), "claude-sonnet-5-5 Anthropic")
  assert.equal(searchText(local), "google/gemma-3-4b-it-GGUF:Q4_K_M llama.cpp")
  assert.deepEqual(searchModels([local, claude], " SONNET "), [claude])
  assert.deepEqual(searchModels([local, claude], "llama.cpp"), [local])
  assert.deepEqual(searchModels([local, claude], ""), [local, claude])
})

test("new chats use the saved default, else the first local model", () => {
  assert.equal(newChatModel([local, remote], remote), remote)
  assert.equal(newChatModel([remote, local], undefined), local)
  assert.equal(
    newChatModel([remote], { ...local, revision: "gone" }),
    undefined
  )
})

test("sources name llama.cpp, the hosted provider or the server host", () => {
  assert.equal(sourceLabel(local), "llama.cpp")
  assert.equal(sourceLabel(remote), "api.example.org")
  assert.equal(sourceLabel(claude), "Anthropic")
})

test("the picker short list leads with a selection that is not pinned", () => {
  const pins = [local, remote]

  assert.equal(pickerShortList(pins, remote), pins)
  assert.equal(pickerShortList(pins), pins)
  assert.equal(pickerShortList(pins, { ...local }), pins)

  const listed = pickerShortList(pins, claude)

  assert.deepEqual(listed, [claude, local, remote])
  assert.equal(listed[0], claude)
})
