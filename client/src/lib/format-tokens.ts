/** Formats a token count in binary thousands, for example 32768 as 32K. */
export function formatTokens(tokens: number): string {
  if (tokens < 1024) {
    return String(tokens)
  }

  return `${Math.round(tokens / 1024)}K`
}
