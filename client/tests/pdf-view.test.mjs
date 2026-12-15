import assert from "node:assert/strict"
import test from "node:test"

import {
  activeOutlineItem,
  MAX_ZOOM,
  MIN_ZOOM,
  pageRows,
  positionAt,
  zoomIn,
  zoomOut,
} from "../src/routes/_app/(chat)/chats/$chatId/-utils/pdf-view.ts"

test("zoom steps to the next preset and stops at the limits", () => {
  assert.equal(zoomIn(1), 1.1)
  assert.equal(zoomIn(1.3), 1.5)
  assert.equal(zoomOut(1), 0.9)
  assert.equal(zoomOut(1.3), 1.25)
  assert.equal(zoomIn(MAX_ZOOM), MAX_ZOOM)
  assert.equal(zoomOut(MIN_ZOOM), MIN_ZOOM)
})

test("a spread pairs pages and leaves an odd last page alone", () => {
  assert.deepEqual(pageRows(3, false), [[1], [2], [3]])
  assert.deepEqual(pageRows(5, true), [[1, 2], [3, 4], [5]])
})

test("the active outline entry is the last one starting at or before the page", () => {
  const outline = [
    {
      title: "Chapter 1",
      pageNumber: 3,
      items: [
        { title: "Section 1.1", pageNumber: 4, items: [] },
        { title: "Web link", items: [] },
      ],
    },
    { title: "Chapter 2", pageNumber: 9, items: [] },
  ]

  assert.equal(activeOutlineItem(outline, 1), undefined)
  assert.equal(activeOutlineItem(outline, 3)?.title, "Chapter 1")
  assert.equal(activeOutlineItem(outline, 8)?.title, "Section 1.1")
  assert.equal(activeOutlineItem(outline, 9)?.title, "Chapter 2")
})

test("a leading entry without a page is active before the first chapter", () => {
  const outline = [
    { title: "Cover", items: [] },
    { title: "Chapter 1", pageNumber: 3, items: [] },
  ]

  assert.equal(activeOutlineItem(outline, 1)?.title, "Cover")
  assert.equal(activeOutlineItem(outline, 3)?.title, "Chapter 1")
})

test("the reading position is the row at a height and how far down it is", () => {
  const rows = [
    { top: 16, height: 100 },
    { top: 132, height: 100 },
    { top: 248, height: 100 },
  ]
  const row = (index) => rows[index]

  assert.deepEqual(positionAt(3, row, 16, false), { page: 1, offset: 0 })
  assert.deepEqual(positionAt(3, row, 182, false), { page: 2, offset: 0.5 })
  assert.deepEqual(positionAt(3, row, 120, false), { page: 2, offset: 0 })
  assert.deepEqual(positionAt(3, row, 1000, true), { page: 5, offset: 1 })
})
