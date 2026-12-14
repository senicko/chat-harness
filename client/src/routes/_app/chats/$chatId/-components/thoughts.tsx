import { useState } from "react"
import { ChevronDownIcon, ChevronRightIcon } from "lucide-react"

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
      <CollapsibleTrigger className="flex items-center gap-1.5 rounded-md text-xs/[18px] text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">
        {thinking && <Spinner aria-hidden className="ml-0.5 size-3.5" />}
        <span className={thinking ? "animate-pulse" : undefined}>
          {thinking ? "Thinking…" : "Thoughts"}
        </span>
        {open ? (
          <ChevronDownIcon aria-hidden className="size-3.5" />
        ) : (
          <ChevronRightIcon aria-hidden className="size-3.5" />
        )}
      </CollapsibleTrigger>
      {reasoning !== "" && (
        <CollapsibleContent className="mt-2 border-l-2 pl-4 text-xs/[18px] wrap-break-word whitespace-pre-wrap text-muted-foreground">
          {reasoning}
        </CollapsibleContent>
      )}
    </Collapsible>
  )
}
