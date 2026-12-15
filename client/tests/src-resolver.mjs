import { statSync } from "node:fs"

const SRC = new URL("../src/", import.meta.url)

function isFile(url) {
  return statSync(new URL(url), { throwIfNoEntry: false })?.isFile() ?? false
}

/** Resolves the @/ alias and extensionless TypeScript imports of the app sources. */
export async function resolve(specifier, context, nextResolve) {
  const aliased = specifier.startsWith("@/")
    ? new URL(specifier.slice(2), SRC).href
    : specifier

  if (aliased.startsWith(".") || aliased.startsWith("file:")) {
    const base = new URL(aliased, context.parentURL).href
    const found = [base, `${base}.ts`, `${base}/index.ts`].find(isFile)

    if (found) {
      return nextResolve(found, context)
    }
  }

  return nextResolve(aliased, context)
}
