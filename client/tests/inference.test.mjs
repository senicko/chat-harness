import assert from "node:assert/strict"
import test from "node:test"

import {
  modelLabel,
  newChatModel,
  pickable,
  sourceLabel,
} from "../src/features/inference/models.ts"

const local = {
  revision: "local",
  provider: "local",
  endpoint: "",
  model: "Gemma 3 Instruct",
  hasKey: false,
}
const remote = {
  revision: "remote",
  provider: "custom",
  endpoint: "https://api.example.org/v1/chat/completions",
  model: "gpt",
  hasKey: true,
}

const item = (selection, available, state) => ({
  ...selection,
  size: null,
  available,
  status: { state },
})

test("only downloaded models switched on in settings are pickable", () => {
  const library = [
    item(local, true, "ready"),
    item(remote, false, "ready"),
    item({ ...local, revision: "missing" }, true, "missing"),
  ]

  assert.deepEqual(
    pickable(library).map((entry) => entry.revision),
    ["local"]
  )
  assert.deepEqual(pickable(), [])
})

test("new chats use the saved default, else the first local model", () => {
  assert.equal(newChatModel([local, remote], remote), remote)
  assert.equal(newChatModel([remote, local], undefined), local)
  assert.equal(
    newChatModel([remote], { ...local, revision: "gone" }),
    undefined
  )
})

test("labels drop the instruct suffix of local models and name the server host", () => {
  assert.equal(modelLabel(local), "Gemma 3")
  assert.equal(modelLabel(remote), "gpt")
  assert.equal(sourceLabel(local), "llama.cpp")
  assert.equal(sourceLabel(remote), "api.example.org")
})
