import { CircleAlertIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

interface ComposerErrorProps {
  message: string
  onReload: () => void
  reloading?: boolean
  className?: string
}

/** An error shown next to the prompt field, with a button that loads the chat again. */
export function ComposerError({
  message,
  onReload,
  reloading = false,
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
        onClick={onReload}
        disabled={reloading}
      >
        Reload
      </Button>
    </div>
  )
}
