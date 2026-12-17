/** Turns a camel-case, hyphenated, or underscored identifier into a lowercase label. */
export function formatIdentifier(identifier: string): string {
  return identifier
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/[_-]/g, " ")
    .toLowerCase()
}

/** Shortens text to the given number of Unicode code points, including the ellipsis. */
export function truncateWithEllipsis(text: string, maxLength: number): string {
  if (maxLength < 1) {
    return ""
  }

  const characters = Array.from(text)
  if (characters.length <= maxLength) {
    return text
  }

  return `${characters
    .slice(0, maxLength - 1)
    .join("")
    .trimEnd()}…`
}

/** Writes a count before a noun, adding an s to the noun unless the count is one. */
export function formatCount(count: number, noun: string): string {
  return `${count} ${count === 1 ? noun : `${noun}s`}`
}
