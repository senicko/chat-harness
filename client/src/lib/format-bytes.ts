/** Formats bytes as decimal megabytes or gigabytes in the current locale. */
export function formatBytes(bytes: number): string {
  const megabyte = 1_000_000
  const gigabyte = 1_000_000_000
  const useGigabytes = bytes > gigabyte

  const formatter = new Intl.NumberFormat(undefined, {
    style: "unit",
    unit: useGigabytes ? "gigabyte" : "megabyte",
    maximumFractionDigits: useGigabytes ? 2 : 0,
  })

  return formatter.format(bytes / (useGigabytes ? gigabyte : megabyte))
}
