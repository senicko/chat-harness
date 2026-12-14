/** Returns the percentage rounded down, or zero when there is no positive total. */
export function wholePercent(part: number, total: number): number {
  if (total <= 0) {
    return 0
  }

  return Math.floor((100 * part) / total)
}
