import { execFileSync } from "node:child_process"
import { copyFileSync, existsSync, mkdirSync } from "node:fs"
import { availableParallelism } from "node:os"
import { resolve } from "node:path"

import { fetchVerified } from "./fetch-verified.mjs"

const version = "1.1.1"
const digest =
  "fc070bab744397dba8bff7caf1b14346ff6305418da6a456ac5b74e293e4ed7b"
const url = `https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/v${version}`
const cache = resolve(import.meta.dirname, "../../engine/target/llama-cli")
const source = resolve(cache, `llama.cpp-${version}`)

function unpackSource() {
  const archive = fetchVerified(
    resolve(cache, `llama.cpp-${version}.tar.gz`),
    url,
    digest
  )

  execFileSync("tar", ["-xzf", archive, "-C", cache])
}

/** Builds llama-server for the architecture unless cached and stages it for the target as a sidecar binary, with its licenses. */
export function stageLlama(binaries, target, arch) {
  const build = resolve(cache, `server-${version}-${arch}`)
  const server = resolve(build, "bin", "llama-server")

  if (!existsSync(server)) {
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
        "-DLLAMA_BUILD_BORINGSSL=ON",
        "-DLLAMA_BUILD_EXAMPLES=OFF",
        "-DLLAMA_BUILD_TESTS=OFF",
        "-DLLAMA_BUILD_APP=OFF",
        "-DLLAMA_BUILD_SERVER=ON",
        "-DLLAMA_BUILD_UI=OFF",
        "-DLLAMA_USE_PREBUILT_UI=OFF",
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
        "llama-server",
        "--parallel",
        String(Math.min(8, availableParallelism())),
      ],
      options
    )
  }

  copyFileSync(server, resolve(binaries, `llama-server-${target}`))
  copyFileSync(
    resolve(source, "LICENSE"),
    resolve(binaries, "llama.cpp-LICENSE")
  )
  copyFileSync(
    resolve(build, "_deps/boringssl-src/LICENSE"),
    resolve(binaries, "boringssl-LICENSE")
  )
}
