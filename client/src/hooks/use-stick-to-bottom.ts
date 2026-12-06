import { useCallback, useRef } from "react"

const PINNED_THRESHOLD_PX = 64

/**
 * Keeps a scroll container at the bottom while its first child grows, until the user scrolls up.
 * Pass ref to the scroll container.
 */
export function useStickToBottom<T extends HTMLElement>() {
  const containerRef = useRef<T | null>(null)
  const pinnedRef = useRef(true)

  const ref = useCallback((container: T | null) => {
    containerRef.current = container
    const content = container?.firstElementChild
    if (!container || !content) {
      return
    }

    const onScroll = () => {
      const distance =
        container.scrollHeight - container.scrollTop - container.clientHeight
      pinnedRef.current = distance <= PINNED_THRESHOLD_PX
    }

    const observer = new ResizeObserver(() => {
      if (pinnedRef.current) {
        container.scrollTop = container.scrollHeight
      }
    })

    observer.observe(content)
    container.addEventListener("scroll", onScroll, { passive: true })

    return () => {
      observer.disconnect()
      container.removeEventListener("scroll", onScroll)
      containerRef.current = null
    }
  }, [])

  const scrollToBottom = useCallback(() => {
    pinnedRef.current = true
    const container = containerRef.current
    if (container) {
      container.scrollTop = container.scrollHeight
    }
  }, [])

  return { ref, scrollToBottom }
}
