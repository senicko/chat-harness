import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
} from "node:fs"
import { availableParallelism } from "node:os"
import { resolve } from "node:path"

const version = "1.1.1"
const digest =
  "fc070bab744397dba8bff7caf1b14346ff6305418da6a456ac5b74e293e4ed7b"
const url = `https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/v${version}`
const cache = resolve(import.meta.dirname, "../../engine/target/llama-cli")
const source = resolve(cache, `llama.cpp-${version}`)

function unpackSource() {
  const archive = resolve(cache, `llama.cpp-${version}.tar.gz`)
  const file = existsSync(archive) ? archive : archive + ".part"
  if (file !== archive) {
    execFileSync("curl", ["-fsSL", "--retry", "2", url, "-o", file], {
      stdio: "inherit",
    })
  }
  if (
    createHash("sha256").update(readFileSync(file)).digest("hex") !== digest
  ) {
    throw new Error("llama.cpp source checksum mismatch")
  }
  if (file !== archive) {
    renameSync(file, archive)
  }
  execFileSync("tar", ["-xzf", archive, "-C", cache])
}

export function stageLlama(binaries, target) {
  const arch = {
    "aarch64-apple-darwin": "arm64",
    "x86_64-apple-darwin": "x86_64",
  }[target]
  if (!arch) {
    throw new Error(`Unsupported desktop target: ${target}`)
  }
  const build = resolve(cache, `build-${version}-${arch}`)
  const cli = resolve(build, "bin/llama-completion")
  if (!existsSync(cli)) {
    mkdirSync(cache, { recursive: true })
    unpackSource()
    const options = {
      stdio: "inherit",
      env: { ...process.env, GIT_CEILING_DIRECTORIES: cache },
    }
    execFileSync(
      "cmake",
      [
        "-S",
        source,
        "-B",
        build,
        `-DCMAKE_OSX_ARCHITECTURES=${arch}`,
        "-DLLAMA_BUILD_IS_DEV=OFF",
        "-DCMAKE_BUILD_TYPE=Release",
        "-DBUILD_SHARED_LIBS=OFF",
        "-DGGML_NATIVE=OFF",
        "-DGGML_METAL_EMBED_LIBRARY=ON",
        "-DGGML_OPENMP=OFF",
        "-DLLAMA_OPENSSL=OFF",
        "-DLLAMA_BUILD_EXAMPLES=OFF",
        "-DLLAMA_BUILD_TESTS=OFF",
        "-DLLAMA_BUILD_APP=OFF",
        "-DLLAMA_BUILD_SERVER=OFF",
        "-DGGML_CCACHE=OFF",
      ],
      options
    )
    execFileSync(
      "cmake",
      [
        "--build",
        build,
        "--target",
        "llama-completion",
        "--parallel",
        String(Math.min(8, availableParallelism())),
      ],
      options
    )
  }
  copyFileSync(cli, resolve(binaries, `llama-completion-${target}`))
  copyFileSync(
    resolve(source, "LICENSE"),
    resolve(binaries, "llama.cpp-LICENSE")
  )
}
