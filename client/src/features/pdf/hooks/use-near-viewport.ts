import { useEffect, useState } from "react"

/** Whether an element is within one viewport height of the visible area of its scroll container. */
export function useNearViewport(element: Element | null, root: Element | null) {
  const [near, setNear] = useState(false)

  useEffect(() => {
    if (!element || !root) {
      return
    }

    const observer = new IntersectionObserver(
      ([entry]) => setNear(entry.isIntersecting),
      { root, rootMargin: "100% 0px" }
    )

    observer.observe(element)

    return () => observer.disconnect()
  }, [element, root])

  return near
}
