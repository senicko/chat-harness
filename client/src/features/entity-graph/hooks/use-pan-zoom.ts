import { useEffect, useState } from "react"
import { pointer, select } from "d3-selection"
import "d3-transition"
import { zoom, zoomIdentity, zoomTransform, type ZoomTransform } from "d3-zoom"

import { isNodeTarget } from "../utils/graph-events"
import type { Rect } from "../utils/graph-geometry"

export const MIN_ZOOM = 0.25
export const MAX_ZOOM = 4

const ZOOM_STEP = 1.25
const FIT_PADDING = 32
const DURATION = 250

type GestureEvent = UIEvent & {
  scale: number
  clientX: number
  clientY: number
}

/**
 * Pans an SVG by dragging and zooms it toward the pointer with the wheel, pinch gestures and
 * double clicks on the background. Starts with the origin in the middle. Returns the transform to
 * apply to its content and controls that animate to a new view.
 */
export function usePanZoom(svg: SVGSVGElement | null) {
  const [transform, setTransform] = useState<ZoomTransform>(zoomIdentity)
  const [touched, setTouched] = useState(false)

  const [behavior] = useState(() =>
    zoom<SVGSVGElement, unknown>()
      .scaleExtent([MIN_ZOOM, MAX_ZOOM])
      .on("zoom", (event: { transform: ZoomTransform }) =>
        setTransform(event.transform)
      )
  )

  useEffect(() => {
    if (!svg) {
      return
    }

    const selection = select(svg)
    let gesture: { scale: number } | undefined

    behavior
      .filter((event: Event) => {
        if (event.type === "dblclick") {
          return !isNodeTarget(event.target)
        }

        if (event instanceof WheelEvent) {
          return !(event.ctrlKey && gesture)
        }

        return !(event as MouseEvent).button
      })
      .on("start.touched", (event: { sourceEvent: Event | null }) => {
        if (event.sourceEvent) {
          setTouched(true)
        }
      })

    const { width, height } = svg.getBoundingClientRect()

    selection
      .call(behavior)
      .call(behavior.transform, zoomIdentity.translate(width / 2, height / 2))

    const onGestureStart = (event: Event) => {
      event.preventDefault()

      gesture = { scale: zoomTransform(svg).k }
      setTouched(true)
    }

    const onGestureChange = (event: Event) => {
      const { scale, clientX, clientY } = event as GestureEvent

      event.preventDefault()

      if (gesture) {
        behavior.scaleTo(
          selection,
          gesture.scale * scale,
          pointer({ clientX, clientY }, svg)
        )
      }
    }

    const onGestureEnd = () => {
      gesture = undefined
    }

    svg.addEventListener("gesturestart", onGestureStart)
    svg.addEventListener("gesturechange", onGestureChange)
    svg.addEventListener("gestureend", onGestureEnd)

    return () => {
      selection.on(".zoom", null)
      behavior.on("start.touched", null)
      svg.removeEventListener("gesturestart", onGestureStart)
      svg.removeEventListener("gesturechange", onGestureChange)
      svg.removeEventListener("gestureend", onGestureEnd)
    }
  }, [svg, behavior])

  const animate = (change: (svg: SVGSVGElement) => void) => {
    if (svg) {
      change(svg)
    }
  }

  const transition = (svg: SVGSVGElement) =>
    select(svg).transition().duration(DURATION)

  return {
    transform,
    /** Whether the user has moved or zoomed the view. */
    touched,
    zoomIn: () =>
      animate((svg) => behavior.scaleBy(transition(svg), ZOOM_STEP)),
    zoomOut: () =>
      animate((svg) => behavior.scaleBy(transition(svg), 1 / ZOOM_STEP)),
    zoomTo: (scale: number) =>
      animate((svg) => behavior.scaleTo(transition(svg), scale)),
    /** Centers an area of the content, shrinking it to fit the view but never enlarging it. */
    fit: (area: Rect) =>
      animate((svg) => {
        const { width, height } = svg.getBoundingClientRect()
        const scale = Math.max(
          MIN_ZOOM,
          Math.min(
            1,
            (width - FIT_PADDING * 2) / Math.max(area.width, 1),
            (height - FIT_PADDING * 2) / Math.max(area.height, 1)
          )
        )

        behavior.transform(
          transition(svg),
          zoomIdentity
            .translate(width / 2, height / 2)
            .scale(scale)
            .translate(-(area.x + area.width / 2), -(area.y + area.height / 2))
        )
      }),
  }
}
