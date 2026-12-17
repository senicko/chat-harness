import type { ReactNode } from "react"
import { Minimize2Icon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

interface FloatingPanelProps {
  /** Names the panel for assistive technology and labels its header unless heading is given. */
  label: string
  heading?: ReactNode
  /** Controls shown in the header before the hide button. */
  actions?: ReactNode
  /** Names the hide button. */
  closeLabel: string
  onClose: () => void
  children: ReactNode
  className?: string
}

/** A card that floats over a view with a header and a body that scrolls once it reaches its maximum height. */
export function FloatingPanel({
  label,
  heading,
  actions,
  closeLabel,
  onClose,
  children,
  className,
}: FloatingPanelProps) {
  return (
    <section
      aria-label={label}
      className={cn(
        "flex w-72 flex-col overflow-hidden rounded-xl border bg-glass text-popover-foreground shadow-lg",
        className
      )}
    >
      <div className="flex shrink-0 items-center justify-between gap-2 border-b bg-background py-1.5 pr-2 pl-4">
        <h2 className="min-w-0 truncate text-xs font-medium text-muted-foreground">
          {heading ?? label}
        </h2>
        <div className="flex shrink-0 items-center gap-1">
          {actions}
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={closeLabel}
            title={closeLabel}
            onClick={onClose}
          >
            <Minimize2Icon />
          </Button>
        </div>
      </div>
      <div className="list-scroller min-h-0 overflow-y-auto px-2 pt-1.5 pb-2">
        {children}
      </div>
    </section>
  )
}
