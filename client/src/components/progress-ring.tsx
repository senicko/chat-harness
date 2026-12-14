import type { ComponentProps } from "react"

import { cn } from "@/lib/utils"

const RADIUS = 8
const CIRCUMFERENCE = 2 * Math.PI * RADIUS

interface ProgressRingProps extends ComponentProps<"svg"> {
  /** Completion from 0 to 100. */
  value: number
}

/** A ring that fills clockwise from the top as the value grows. */
export function ProgressRing({
  value,
  className,
  ...props
}: ProgressRingProps) {
  const clamped = Math.min(Math.max(value, 0), 100)

  return (
    <svg
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={clamped}
      viewBox="0 0 20 20"
      fill="none"
      strokeWidth={2.5}
      className={cn("size-5 -rotate-90", className)}
      {...props}
    >
      <circle cx={10} cy={10} r={RADIUS} className="stroke-foreground/15" />
      <circle
        cx={10}
        cy={10}
        r={RADIUS}
        strokeLinecap="round"
        strokeDasharray={CIRCUMFERENCE}
        strokeDashoffset={CIRCUMFERENCE * (1 - clamped / 100)}
        className="stroke-foreground transition-[stroke-dashoffset] duration-300"
      />
    </svg>
  )
}
