import { useEffect, useState } from "react"

/**
 * The page at the top third of the scroll container, starting at page 1.
 * Each child of the column is a row of one page, or of two pages when spread.
 */
export function useVisiblePage(
  scroller: HTMLElement | null,
  column: HTMLElement | null,
  spread: boolean
) {
  const [page, setPage] = useState(1)

  useEffect(() => {
    if (!scroller || !column) {
      return
    }

    const onScroll = () => {
      const line = scroller.scrollTop + scroller.clientHeight / 3
      const children = column.children
      let low = 0
      let high = children.length - 1

      while (low < high) {
        const middle = Math.floor((low + high) / 2)
        const row = children[middle] as HTMLElement

        if (row.offsetTop + row.offsetHeight < line) {
          low = middle + 1
        } else {
          high = middle
        }
      }

      setPage(spread ? low * 2 + 1 : low + 1)
    }

    scroller.addEventListener("scroll", onScroll)

    return () => scroller.removeEventListener("scroll", onScroll)
  }, [scroller, column, spread])

  return page
}
