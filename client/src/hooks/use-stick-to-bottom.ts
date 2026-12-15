import { useCallback, useRef, useState } from "react"

const PINNED_THRESHOLD_PX = 64

/**
 * Keeps a scroll container at the bottom while its first child grows, until the user scrolls up.
 * Pass ref to the scroll container. atBottom tells whether the container is scrolled to the bottom.
 */
export function useStickToBottom<T extends HTMLElement>() {
  const containerRef = useRef<T | null>(null)
  const pinnedRef = useRef(true)
  // Set while an animated scroll to the bottom is under way.
  const jumpingRef = useRef(false)
  const [atBottom, setAtBottom] = useState(true)

  const ref = useCallback((container: T | null) => {
    containerRef.current = container

    const content = container?.firstElementChild
    if (!container || !content) {
      return
    }

    const onScroll = () => {
      const distance =
        container.scrollHeight - container.scrollTop - container.clientHeight
      const pinned = distance <= PINNED_THRESHOLD_PX
      if (pinned) {
        jumpingRef.current = false
      }

      pinnedRef.current = pinned || jumpingRef.current
      setAtBottom(pinnedRef.current)
    }

    const onUserScroll = () => {
      jumpingRef.current = false
    }

    const observer = new ResizeObserver(() => {
      if (pinnedRef.current && !jumpingRef.current) {
        container.scrollTop = container.scrollHeight
      }
    })

    observer.observe(container)
    observer.observe(content)

    container.addEventListener("scroll", onScroll, { passive: true })
    container.addEventListener("wheel", onUserScroll, { passive: true })
    container.addEventListener("touchstart", onUserScroll, { passive: true })

    return () => {
      observer.disconnect()

      container.removeEventListener("scroll", onScroll)
      container.removeEventListener("wheel", onUserScroll)
      container.removeEventListener("touchstart", onUserScroll)

      containerRef.current = null
    }
  }, [])

  const scrollToBottom = useCallback(
    ({ animated = false }: { animated?: boolean } = {}) => {
      const container = containerRef.current

      pinnedRef.current = true
      setAtBottom(true)

      if (!container) {
        return
      }

      const smooth =
        animated &&
        !window.matchMedia("(prefers-reduced-motion: reduce)").matches

      jumpingRef.current = smooth
      container.scrollTo({
        top: container.scrollHeight,
        behavior: smooth ? "smooth" : "instant",
      })
    },
    []
  )

  return { ref, atBottom, scrollToBottom }
}
