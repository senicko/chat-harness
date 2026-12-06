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
  /** Whether the model is still thinking and has not started its answer. */
  thinking: boolean
}

/** The reasoning of a reply, open while the model thinks and collapsed once it answers. */
export function Thoughts({ reasoning, thinking }: ThoughtsProps) {
  const [openedByUser, setOpenedByUser] = useState<boolean>()
  const open = openedByUser ?? thinking

  return (
    <Collapsible open={open} onOpenChange={setOpenedByUser}>
      <CollapsibleTrigger className="group flex items-center gap-2 rounded-md text-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
        {thinking && <Spinner aria-hidden />}
        <span className={thinking ? "animate-pulse" : undefined}>
          {thinking ? "Thinking…" : "Thoughts"}
        </span>
        <ChevronRightIcon
          aria-hidden
          className="size-4 transition-transform group-data-panel-open:rotate-90"
        />
      </CollapsibleTrigger>
      {reasoning !== "" && (
        <CollapsibleContent className="mt-3 border-l-2 pl-4 text-sm/6 wrap-break-word whitespace-pre-wrap text-muted-foreground">
          {reasoning}
        </CollapsibleContent>
      )}
    </Collapsible>
  )
}
