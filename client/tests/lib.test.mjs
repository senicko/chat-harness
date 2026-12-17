import assert from "node:assert/strict"
import test from "node:test"

import { fileName } from "../src/lib/file-name.ts"
import { formatBytes } from "../src/lib/format-bytes.ts"
import { formatPercent } from "../src/lib/format-percent.ts"
import { formatCount } from "../src/lib/format-text.ts"
import { formatTokens } from "../src/lib/format-tokens.ts"
import { createStore } from "../src/lib/store.ts"
import { isDataUrl, isWebUrl } from "../src/lib/url.ts"

const units = (unit, digits) =>
  new Intl.NumberFormat(undefined, {
    style: "unit",
    unit,
    maximumFractionDigits: digits,
  })

test("sizes up to a gigabyte are whole megabytes, larger ones gigabytes", () => {
  assert.equal(formatBytes(1_500_000), units("megabyte", 0).format(2))
  assert.equal(formatBytes(1_000_000_000), units("megabyte", 0).format(1000))
  assert.equal(formatBytes(2_345_000_000), units("gigabyte", 2).format(2.35))
})

test("token counts show in binary thousands", () => {
  assert.equal(formatTokens(512), "512")
  assert.equal(formatTokens(8192), "8K")
  assert.equal(formatTokens(131_072), "128K")
})

test("file names come from either path separator", () => {
  assert.equal(fileName("/Users/me/Books/a.pdf"), "a.pdf")
  assert.equal(fileName("C:\\Books\\b.pdf"), "b.pdf")
  assert.equal(fileName("c.pdf"), "c.pdf")
})

test("percentages are whole", () => {
  const percent = new Intl.NumberFormat(undefined, { style: "percent" })

  assert.equal(formatPercent(1.254), percent.format(1.25))
  assert.equal(formatPercent(0.5), percent.format(0.5))
})

test("only http and https links count as web links", () => {
  assert.equal(isWebUrl("https://example.org/a"), true)
  assert.equal(isWebUrl("http://localhost:8080"), true)
  assert.equal(isWebUrl("javascript:alert(1)"), false)
  assert.equal(isWebUrl("file:///etc/passwd"), false)
  assert.equal(isWebUrl("/relative"), false)
})

test("data URLs are recognised regardless of case", () => {
  assert.equal(isDataUrl("data:image/png;base64,AAAA"), true)
  assert.equal(isDataUrl("DATA:image/png;base64,AAAA"), true)
  assert.equal(isDataUrl("https://example.org/a.png"), false)
})

test("stores notify subscribers until they unsubscribe", () => {
  const store = createStore(1)
  let calls = 0

  const unsubscribe = store.subscribe(() => {
    calls += 1
  })

  store.set(2)
  unsubscribe()
  store.set(3)

  assert.equal(store.get(), 3)
  assert.equal(calls, 1)
})

test("counts add an s to the noun unless there is exactly one", () => {
  assert.equal(formatCount(1, "relation"), "1 relation")
  assert.equal(formatCount(0, "relation"), "0 relations")
  assert.equal(formatCount(12, "relation"), "12 relations")
})
