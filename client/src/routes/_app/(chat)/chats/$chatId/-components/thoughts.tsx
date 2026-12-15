import { useState } from "react"
import { ChevronRightIcon } from "lucide-react"

import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@/components/ui/collapsible"
import { Spinner } from "@/components/ui/spinner"

interface ThoughtsProps {
  reasoning: string
  /** Whether this section is receiving reasoning fragments. */
  thinking: boolean
}

/** A reasoning section that starts collapsed, even while the model is thinking. */
export function Thoughts({ reasoning, thinking }: ThoughtsProps) {
  const [open, setOpen] = useState(false)

  return (
    <Collapsible open={open} onOpenChange={setOpen}>
      <CollapsibleTrigger className="group flex items-center gap-1.5 rounded-md text-xs/[18px] text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
        {thinking ? (
          <Spinner aria-hidden className="size-3.5" />
        ) : (
          <ChevronRightIcon
            aria-hidden
            className="size-3.5 transition-transform group-aria-expanded:rotate-90 motion-reduce:transition-none"
          />
        )}
        <span className={thinking ? "animate-pulse" : undefined}>
          {thinking ? "Thinking…" : "Thoughts"}
        </span>
      </CollapsibleTrigger>
      {reasoning !== "" && (
        <CollapsibleContent className="h-(--collapsible-panel-height) overflow-hidden transition-[height] duration-150 ease-out data-ending-style:h-0 data-starting-style:h-0 motion-reduce:transition-none">
          <div className="mt-2 border-l-2 pl-4 text-xs/[18px] wrap-break-word whitespace-pre-wrap text-muted-foreground">
            {reasoning}
          </div>
        </CollapsibleContent>
      )}
    </Collapsible>
  )
}
