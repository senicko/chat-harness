import { useEffect, useState } from "react"

const SETTLE_DELAY_MS = 150

/** Content box width of an element. Later changes apply once the element stops resizing. */
export function useSettledWidth(element: Element | null) {
  const [width, setWidth] = useState<number>()

  useEffect(() => {
    if (!element) {
      return
    }

    let measured = false
    let timeout: ReturnType<typeof setTimeout> | undefined

    const observer = new ResizeObserver(([entry]) => {
      const next = entry.contentRect.width

      clearTimeout(timeout)

      if (measured) {
        timeout = setTimeout(() => setWidth(next), SETTLE_DELAY_MS)
      } else {
        measured = true

        setWidth(next)
      }
    })

    observer.observe(element)

    return () => {
      observer.disconnect()
      clearTimeout(timeout)
    }
  }, [element])

  return width
}
