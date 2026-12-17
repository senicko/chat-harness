import { LinkIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

interface AttachmentsButtonProps {
  /** Number of attached documents. */
  count: number
  onExpand: () => void
  className?: string
}

/** Small floating button that stands for the hidden list of attached documents and shows it again. */
export function AttachmentsButton({
  count,
  onExpand,
  className,
}: AttachmentsButtonProps) {
  return (
    <Button
      variant="outline"
      size="sm"
      aria-label="Show attached documents"
      title="Show attached documents"
      onClick={onExpand}
      className={cn(
        "bg-glass font-normal text-muted-foreground shadow-md hover:text-foreground dark:bg-glass",
        className
      )}
    >
      <LinkIcon />
      <span className="tabular-nums">{count}</span>
    </Button>
  )
}
