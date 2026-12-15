/** Formats a ratio such as 1.25 as a whole percentage in the current locale. */
export function formatPercent(ratio: number): string {
  return new Intl.NumberFormat(undefined, {
    style: "percent",
    maximumFractionDigits: 0,
  }).format(ratio)
}

/** Returns the percentage rounded down, or zero when there is no positive total. */
export function wholePercent(part: number, total: number): number {
  if (total <= 0) {
    return 0
  }

  return Math.floor((100 * part) / total)
}

/** Formats part of a total as a percentage rounded down in the current locale. */
export function formatWholePercent(part: number, total: number): string {
  return formatPercent(wholePercent(part, total) / 100)
}
