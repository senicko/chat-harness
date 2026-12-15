import type { KeyboardEvent } from "react"

import { useSidebar } from "@/components/ui/sidebar"

import {
  SIDEBAR_WIDTH,
  type useSidebarWidth,
} from "../-hooks/use-sidebar-width"

const KEYBOARD_STEP = 16

type SidebarResizeHandleProps = ReturnType<typeof useSidebarWidth>

/** Draggable edge of the expanded desktop sidebar. Double click restores the initial width. */
export function SidebarResizeHandle({
  width,
  startResize,
  resize,
  endResize,
  setWidth,
}: SidebarResizeHandleProps) {
  const { isMobile, state } = useSidebar()

  if (isMobile || state === "collapsed") {
    return null
  }

  const onKeyDown = (event: KeyboardEvent) => {
    const step = { ArrowLeft: -KEYBOARD_STEP, ArrowRight: KEYBOARD_STEP }[
      event.key
    ]

    if (step) {
      event.preventDefault()

      setWidth(width + step)
    }
  }

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize sidebar"
      aria-valuenow={width}
      aria-valuemin={SIDEBAR_WIDTH.min}
      aria-valuemax={SIDEBAR_WIDTH.max}
      tabIndex={0}
      style={{ left: width }}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId)

        startResize()
      }}
      onPointerMove={(event) => {
        if (event.currentTarget.hasPointerCapture(event.pointerId)) {
          resize(event.clientX)
        }
      }}
      onLostPointerCapture={endResize}
      onDoubleClick={() => setWidth(SIDEBAR_WIDTH.initial)}
      onKeyDown={onKeyDown}
      className="group/resize fixed inset-y-0 z-20 hidden w-2 -translate-x-1/2 cursor-col-resize touch-none outline-none md:block"
    >
      <div className="mx-auto h-full w-px transition-colors group-hover/resize:bg-ring/50 group-focus-visible/resize:bg-ring group-active/resize:bg-ring" />
    </div>
  )
}
