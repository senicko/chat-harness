import assert from "node:assert/strict"
import test from "node:test"

import {
  citationKey,
  citedAttachment,
  parseCitation,
} from "../src/routes/_app/(chat)/chats/$chatId/-utils/citations.ts"

test("citation links name a document key and a page", () => {
  assert.deepEqual(parseCitation("pdf:456789AB/12"), {
    documentKey: "456789ab",
    page: 12,
  })
  assert.equal(parseCitation("pdf:456789ab/0"), undefined)
  assert.equal(parseCitation("pdf:4567/12"), undefined)
  assert.equal(parseCitation("https://example.com/12"), undefined)
})

test("citations find the attachment by the end of its document id", () => {
  const attachment = {
    id: "a",
    documentId: "0193f7c2-1d2e-7abc-8def-0123456789ab",
  }

  assert.equal(citationKey(attachment.documentId), "456789ab")
  assert.equal(
    citedAttachment([attachment], { documentKey: "456789ab", page: 3 }),
    attachment
  )
  assert.equal(
    citedAttachment([attachment], { documentKey: "00000000", page: 3 }),
    undefined
  )
})
