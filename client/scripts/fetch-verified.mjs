import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { existsSync, readFileSync, renameSync, rmSync } from "node:fs"

const sha256 = (file) =>
  createHash("sha256").update(readFileSync(file)).digest("hex")

/**
 * Downloads a URL to a file unless a copy with the expected SHA-256 digest is already there.
 * Throws on a checksum mismatch and leaves no file behind.
 */
export function fetchVerified(file, url, digest) {
  if (existsSync(file) && sha256(file) === digest) {
    return file
  }

  const part = `${file}.part`

  execFileSync("curl", ["-fsSL", "--retry", "2", url, "-o", part], {
    stdio: "inherit",
  })

  if (sha256(part) !== digest) {
    rmSync(part, { force: true })

    throw new Error(`${url} checksum mismatch`)
  }

  renameSync(part, file)

  return file
}
