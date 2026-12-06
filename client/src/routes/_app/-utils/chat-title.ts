const MAX_TITLE_LENGTH = 60

/** Titles a chat after the first line of its opening prompt. */
export function chatTitle(prompt: string): string {
  const firstLine = prompt.trim().split("\n", 1)[0].trim()
  const characters = Array.from(firstLine)

  if (characters.length <= MAX_TITLE_LENGTH) {
    return firstLine
  }

  return `${characters
    .slice(0, MAX_TITLE_LENGTH - 1)
    .join("")
    .trimEnd()}…`
}
