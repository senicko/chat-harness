import { ArrowDownIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

interface JumpToLatestProps {
  onJump: () => void
  className?: string
}

/** A round button that scrolls the transcript to the latest message. */
export function JumpToLatest({ onJump, className }: JumpToLatestProps) {
  return (
    <Button
      type="button"
      variant="outline"
      size="icon"
      aria-label="Jump to latest"
      onClick={onJump}
      className={cn("bg-glass shadow-sm dark:bg-glass", className)}
    >
      <ArrowDownIcon />
    </Button>
  )
}
