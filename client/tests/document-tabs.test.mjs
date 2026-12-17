import assert from "node:assert/strict"
import test from "node:test"

import { useReadingStore } from "../src/store/use-reading-store.ts"
import { openDocuments } from "../src/routes/_app/(chat)/chats/$chatId/-utils/open-documents.ts"

const tabsAfter = (...actions) => {
  useReadingStore.setState({ chats: {} })

  const store = useReadingStore.getState()

  for (const [action, id] of actions) {
    store[action]("chat", id)
  }

  return useReadingStore.getState().chats.chat?.tabs
}

const open = (...ids) => ids.map((id) => ["showTab", id])

test("opening a document adds a tab once and activates it", () => {
  assert.deepEqual(tabsAfter(...open("a", "b")), {
    open: ["a", "b"],
    active: "b",
  })
  assert.deepEqual(tabsAfter(...open("a", "b", "a")), {
    open: ["a", "b"],
    active: "a",
  })
})

test("closing the active tab activates a neighbour", () => {
  const abc = open("a", "b", "c", "b")

  assert.deepEqual(tabsAfter(...abc, ["closeTab", "b"]), {
    open: ["a", "c"],
    active: "c",
  })
  assert.deepEqual(tabsAfter(...open("a", "b", "c"), ["closeTab", "c"]), {
    open: ["a", "b"],
    active: "b",
  })
  assert.deepEqual(tabsAfter(...abc, ["closeTab", "a"]), {
    open: ["b", "c"],
    active: "b",
  })
  assert.deepEqual(tabsAfter(...open("a"), ["closeTab", "a"]), {
    open: [],
    active: undefined,
  })
})

test("tabs of detached documents disappear", () => {
  const tabs = { open: ["a", "b", "c"], active: "c" }
  const attachments = (...ids) => ids.map((id) => ({ id }))
  const shown = (existing) => {
    const { open, active } = openDocuments(tabs, existing, new Map())

    return { open: open.map((tab) => tab.id), active: active?.id }
  }

  assert.deepEqual(shown(attachments("a", "b", "c")), tabs)
  assert.deepEqual(shown(attachments("a", "b")), {
    open: ["a", "b"],
    active: "b",
  })
  assert.deepEqual(shown([]), { open: [], active: undefined })
})

test("a page request is cleared once shown unless a newer one replaced it", () => {
  useReadingStore.setState({ chats: {} })

  const store = useReadingStore.getState()
  const pageRequest = () => useReadingStore.getState().chats.chat?.pageRequest

  store.openDocument("chat", "a", 3)

  const first = pageRequest()

  store.openDocument("chat", "a", 5)
  store.pageRequestShown("chat", first.request)

  assert.equal(pageRequest()?.page, 5)

  store.pageRequestShown("chat", pageRequest().request)

  assert.equal(pageRequest(), undefined)
})
