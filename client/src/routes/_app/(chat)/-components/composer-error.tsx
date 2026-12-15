import { CircleAlertIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

export interface ComposerErrorProps {
  message: string
  /** Label of the button, such as Reload or Dismiss. */
  actionLabel: string
  onAction: () => void
  /** Disables the button while its action runs. */
  actionPending?: boolean
  className?: string
}

/** An error shown next to the prompt field, with a button that retries or dismisses it. */
export function ComposerError({
  message,
  actionLabel,
  onAction,
  actionPending = false,
  className,
}: ComposerErrorProps) {
  return (
    <div
      role="alert"
      className={cn(
        "flex items-center gap-2 px-5 text-sm text-destructive",
        className
      )}
    >
      <CircleAlertIcon className="size-4 shrink-0" />
      <p className="min-w-0 flex-1">{message}</p>
      <Button
        variant="outline"
        size="sm"
        onClick={onAction}
        disabled={actionPending}
      >
        {actionLabel}
      </Button>
    </div>
  )
}
