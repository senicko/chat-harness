import assert from "node:assert/strict"
import test from "node:test"

import {
  matchOffsets,
  pageMatches,
  searchPattern,
  searchStatus,
  stepMatch,
} from "../src/features/pdf/utils/pdf-search.ts"

test("a blank query has no pattern", () => {
  assert.equal(searchPattern(""), undefined)
  assert.equal(searchPattern("   "), undefined)
})

test("search ignores case and treats special characters literally", () => {
  const pattern = searchPattern("a.b (c)")

  assert.deepEqual(matchOffsets("A.B (C) axb (c)", pattern), [
    { start: 0, end: 7 },
  ])
})

test("spaces in a query also match a line end", () => {
  const pattern = searchPattern("distributed  systems")

  assert.deepEqual(matchOffsets("about distributed\nsystems", pattern), [
    { start: 6, end: 25 },
  ])
})

test("matches are numbered within each page", () => {
  assert.deepEqual(
    pageMatches(["one two one", "", "One"], searchPattern("one")),
    [
      { pageNumber: 1, index: 0 },
      { pageNumber: 1, index: 1 },
      { pageNumber: 3, index: 0 },
    ]
  )
})

test("stepping through matches wraps around", () => {
  assert.equal(stepMatch(2, 3, 1), 0)
  assert.equal(stepMatch(0, 3, -1), 2)
  assert.equal(stepMatch(1, 3, 1), 2)
})

test("search status shows progress, the match position or no results", () => {
  assert.equal(
    searchStatus({ pending: true, query: "a", position: 0, count: 2 }),
    "Searching"
  )
  assert.equal(searchStatus({ pending: false, query: "  ", count: 0 }), "")
  assert.equal(
    searchStatus({ pending: false, query: "a", count: 0 }),
    "No results"
  )
  assert.equal(
    searchStatus({ pending: false, query: "a", position: 1, count: 3 }),
    "2 / 3"
  )
})
