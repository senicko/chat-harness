import { truncateWithEllipsis } from "@/lib/format-text"

const MAX_TITLE_LENGTH = 60

/** Titles a chat after the first line of its opening prompt. */
export function chatTitle(prompt: string): string {
  const firstLine = prompt.trim().split("\n", 1)[0].trim()

  return truncateWithEllipsis(firstLine, MAX_TITLE_LENGTH)
}
