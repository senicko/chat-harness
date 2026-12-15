/** Formats seconds since the Unix epoch as a medium date in the current locale. */
export function formatEpochDate(seconds: number): string {
  return new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(
    seconds * 1000
  )
}
