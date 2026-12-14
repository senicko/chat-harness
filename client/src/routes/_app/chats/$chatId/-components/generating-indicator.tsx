import { buttonVariants } from "@/components/ui/button"
import { cn } from "@/lib/utils"

/** Style shared by the round buttons that float above the composer. */
export const floatingButtonClassName = cn(
  buttonVariants({ variant: "outline", size: "icon" }),
  "rounded-full bg-background/70 shadow-sm backdrop-blur-sm dark:bg-background/70"
)

interface GeneratingIndicatorProps {
  /** Turns the indicator into a button that scrolls to the latest message. */
  onJumpToLatest?: () => void
}

/** Three dots that rise and fall in a wave while a reply is on its way. */
export function GeneratingIndicator({
  onJumpToLatest,
}: GeneratingIndicatorProps) {
  const className = cn(floatingButtonClassName, "w-auto gap-[3px] px-3")
  const dots = [0, 150, 300].map((delay) => (
    <span
      key={delay}
      aria-hidden
      style={{ animationDelay: `${delay}ms` }}
      className="size-1 animate-wave rounded-full bg-muted-foreground motion-reduce:animate-none"
    />
  ))

  return onJumpToLatest ? (
    <button
      type="button"
      aria-label="Generating a reply. Jump to latest"
      title="Jump to latest"
      onClick={onJumpToLatest}
      className={className}
    >
      {dots}
    </button>
  ) : (
    <div role="status" aria-label="Generating a reply" className={className}>
      {dots}
    </div>
  )
}
