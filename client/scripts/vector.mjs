import { execFileSync } from "node:child_process"
import { copyFileSync, mkdirSync } from "node:fs"
import { resolve } from "node:path"

import { fetchVerified } from "./fetch-verified.mjs"

const version = "1.2.0"
const release = `https://github.com/sqliteai/sqlite-vector/releases/download/${version}`
const archives = {
  arm64: {
    name: `vector-macos-arm64-${version}.tar.gz`,
    digest: "8bbd521a2276f2b7d2c63e582981096bebbd817d1b85534cae7fe09ec426861e",
  },
  x86_64: {
    name: `vector-macos-x86_64-${version}.tar.gz`,
    digest: "d93d477effd07e940fb790919d80952b67065a9bcd9ea0f43f1bed37bffb72b0",
  },
}
const license = {
  name: `sqlite-vector-${version}-LICENSE.md`,
  url: `https://raw.githubusercontent.com/sqliteai/sqlite-vector/${version}/LICENSE.md`,
  digest: "421717de661f6707b9829bd7d459994af9fc5c7b400335da822a817ffd8a42a1",
}
const cache = resolve(import.meta.dirname, "../../engine/target/sqlite-vector")

/** Stages the sqlite-vector extension for the target as a sidecar binary, with its license. */
export function stageVector(binaries, target, arch) {
  const archive = archives[arch]

  mkdirSync(cache, { recursive: true })

  const file = fetchVerified(
    resolve(cache, archive.name),
    `${release}/${archive.name}`,
    archive.digest
  )
  const unpacked = resolve(cache, target)

  mkdirSync(unpacked, { recursive: true })
  execFileSync("tar", ["-xzf", file, "-C", unpacked])

  copyFileSync(
    resolve(unpacked, "vector.dylib"),
    resolve(binaries, `sqlite-vector-${target}`)
  )
  copyFileSync(
    fetchVerified(resolve(cache, license.name), license.url, license.digest),
    resolve(binaries, "sqlite-vector-LICENSE.md")
  )
}
