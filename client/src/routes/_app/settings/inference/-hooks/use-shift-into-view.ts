import { useLayoutEffect, useRef } from "react"

import { rightOverflow } from "@/lib/overflow"

/**
 * Returns a ref for an element that is shown while active. The element is moved left by as much
 * as it sticks out past the right edge of the area that clips it, plus the margin, and follows
 * size changes of itself and the window.
 */
export function useShiftIntoView(active: boolean, margin = 8) {
  const target = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    const element = target.current

    if (!element) {
      return
    }

    function fit(element: HTMLDivElement) {
      element.style.translate = ""

      const overflow = rightOverflow(element, margin)

      element.style.translate = overflow > 0 ? `${-overflow}px 0` : ""
    }

    fit(element)

    const observer = new ResizeObserver(() => fit(element))

    observer.observe(element)
    observer.observe(document.documentElement)

    return () => observer.disconnect()
  }, [active, margin])

  return target
}
