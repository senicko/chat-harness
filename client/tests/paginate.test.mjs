import assert from "node:assert/strict"
import test from "node:test"

import { paginate } from "../src/lib/paginate.ts"

const items = [1, 2, 3, 4, 5, 6, 7, 8, 9]

test("a page past the end shows the last page", () => {
  assert.deepEqual(paginate(items, 4, 5), {
    items: [6, 7, 8, 9],
    page: 2,
    pages: 2,
    first: 6,
    last: 9,
  })
})

test("an empty list has one empty page", () => {
  assert.deepEqual(paginate([], 3, 5), {
    items: [],
    page: 1,
    pages: 1,
    first: 0,
    last: 0,
  })
})
