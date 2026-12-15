import { execFileSync } from "node:child_process"
import { copyFileSync, mkdirSync } from "node:fs"
import { resolve } from "node:path"

import { stageLlama } from "./llama.mjs"
import { stageVector } from "./vector.mjs"

const engine = resolve(import.meta.dirname, "../../engine")
const binaries = resolve(import.meta.dirname, "../src-tauri/binaries")
const release = process.argv.includes("--release")
const host = execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(
  /^host: (.+)$/m
)[1]
const target = process.env.TAURI_ENV_TARGET_TRIPLE || host
const arch = {
  "aarch64-apple-darwin": "arm64",
  "x86_64-apple-darwin": "x86_64",
}[target]

if (!arch) {
  throw new Error(`Unsupported desktop target: ${target}`)
}

const args = ["build", "--locked", "--target-dir", resolve(engine, "target")]

if (release) {
  args.push("--release")
}

if (host !== target) {
  args.push("--target", target)
}

execFileSync("cargo", args, { cwd: engine, stdio: "inherit" })

mkdirSync(binaries, { recursive: true })
stageLlama(binaries, target, arch)
stageVector(binaries, target, arch)
copyFileSync(
  resolve(
    engine,
    "target",
    host === target ? "" : target,
    release ? "release" : "debug",
    "engine"
  ),
  resolve(binaries, `engine-${target}`)
)
