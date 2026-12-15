import { useEffect, useEffectEvent } from "react"

const WHEEL_STEP = 50

/** Zooms on pinch gestures and on wheel scrolling with Control or Command held over the scroll container. */
export function useGestureZoom(
  scroller: HTMLElement | null,
  zoom: number,
  onZoom: (zoom: number) => void
) {
  const onGestureZoom = useEffectEvent(onZoom)
  const currentZoom = useEffectEvent(() => zoom)

  useEffect(() => {
    if (!scroller) {
      return
    }

    let gestureStart = 1

    const onWheel = (event: WheelEvent) => {
      if (!event.ctrlKey && !event.metaKey) {
        return
      }

      event.preventDefault()

      const delta = Math.min(Math.max(event.deltaY, -WHEEL_STEP), WHEEL_STEP)

      onGestureZoom(currentZoom() * Math.exp(-delta / 150))
    }

    const onGestureStart = (event: Event) => {
      event.preventDefault()

      gestureStart = currentZoom()
    }

    const onGestureChange = (event: Event) => {
      event.preventDefault()

      onGestureZoom(gestureStart * (event as Event & { scale: number }).scale)
    }

    scroller.addEventListener("wheel", onWheel, { passive: false })
    scroller.addEventListener("gesturestart", onGestureStart)
    scroller.addEventListener("gesturechange", onGestureChange)

    return () => {
      scroller.removeEventListener("wheel", onWheel)
      scroller.removeEventListener("gesturestart", onGestureStart)
      scroller.removeEventListener("gesturechange", onGestureChange)
    }
  }, [scroller])
}
