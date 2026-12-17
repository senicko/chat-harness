import type { ReactNode } from "react"
import { ZoomInIcon, ZoomOutIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { formatPercent } from "@/lib/format-percent"
import { cn } from "@/lib/utils"

interface FloatingToolbarProps {
  /** Names the toolbar for assistive technology. */
  label: string
  className?: string
  children: ReactNode
}

/** A row of control groups that floats over a view. */
export function FloatingToolbar({
  label,
  className,
  children,
}: FloatingToolbarProps) {
  return (
    <div
      role="toolbar"
      aria-label={label}
      className={cn(
        "flex items-center gap-0.5 rounded-xl border bg-glass p-1 text-popover-foreground shadow-lg",
        className
      )}
    >
      {children}
    </div>
  )
}

interface ToolbarGroupProps {
  /** Names the group for assistive technology. */
  label: string
  children: ReactNode
}

/**
 * Controls of a toolbar that serve one purpose. A thin line sets a group apart from the group
 * before it.
 */
export function ToolbarGroup({ label, children }: ToolbarGroupProps) {
  return (
    <div
      role="group"
      aria-label={label}
      className="flex items-center gap-0.5 not-first:before:mx-0.5 not-first:before:h-4 not-first:before:w-px not-first:before:bg-border"
    >
      {children}
    </div>
  )
}

interface ToolbarToggleProps {
  pressed: boolean
  onPressedChange: (pressed: boolean) => void
  /** Names the button while it is not pressed. */
  label: string
  /** Names the button while it is pressed. */
  pressedLabel: string
  /** The tooltip while not pressed. Defaults to the label. */
  title?: string
  className?: string
  children: ReactNode
}

/** An icon button of a toolbar that stays pressed while what it shows is on. */
export function ToolbarToggle({
  pressed,
  onPressedChange,
  label,
  pressedLabel,
  title = label,
  className,
  children,
}: ToolbarToggleProps) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-pressed={pressed}
      aria-label={pressed ? pressedLabel : label}
      title={pressed ? pressedLabel : title}
      onClick={() => onPressedChange(!pressed)}
      className={cn("aria-pressed:selected", className)}
    >
      {children}
    </Button>
  )
}

interface ZoomControlsProps {
  /** The zoom as a ratio, where 1 is shown as 100%. */
  zoom: number
  min: number
  max: number
  onZoomIn: () => void
  onZoomOut: () => void
  onReset: () => void
  /** Says what the zoom resets to, for example Fit to width. */
  resetLabel: string
}

/** Zoom out and zoom in buttons of a toolbar around the current zoom, which resets it when pressed. */
export function ZoomControls({
  zoom,
  min,
  max,
  onZoomIn,
  onZoomOut,
  onReset,
  resetLabel,
}: ZoomControlsProps) {
  const percent = formatPercent(zoom)

  return (
    <>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Zoom out"
        title="Zoom out"
        disabled={zoom <= min}
        onClick={onZoomOut}
      >
        <ZoomOutIcon />
      </Button>
      <Button
        variant="ghost"
        size="sm"
        aria-label={`Zoom ${percent}, ${resetLabel.toLowerCase()}`}
        title={resetLabel}
        onClick={onReset}
        className="w-12 px-0 text-xs font-normal tabular-nums"
      >
        {percent}
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Zoom in"
        title="Zoom in"
        disabled={zoom >= max}
        onClick={onZoomIn}
      >
        <ZoomInIcon />
      </Button>
    </>
  )
}
