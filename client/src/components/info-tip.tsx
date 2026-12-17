import type { ReactNode } from "react"
import { InfoIcon } from "lucide-react"

import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip"

/** An info icon that shows an explanation in a translucent box on hover or focus. */
export function InfoTip({
  label = "More information",
  children,
}: {
  label?: string
  children: ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger
        delay={150}
        render={
          <button
            type="button"
            aria-label={label}
            className="shrink-0 rounded-full text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
          />
        }
      >
        <InfoIcon className="size-3.5" />
      </TooltipTrigger>
      <TooltipContent
        arrow={false}
        className="block w-80 max-w-[min(20rem,90vw)] bg-popover/70 p-3 leading-relaxed backdrop-blur-xl backdrop-saturate-150"
      >
        {children}
      </TooltipContent>
    </Tooltip>
  )
}
