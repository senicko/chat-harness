/** Returns one page of items with the page number clamped to the available pages. */
export function paginate<T>(items: T[], page: number, size: number) {
  const pages = Math.max(1, Math.ceil(items.length / size))
  const current = Math.min(Math.max(page, 1), pages)
  const start = (current - 1) * size

  return {
    items: items.slice(start, start + size),
    page: current,
    pages,
    first: items.length === 0 ? 0 : start + 1,
    last: Math.min(start + size, items.length),
  }
}
