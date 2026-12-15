import type { ComponentProps } from "react"

import { SelectContent, SelectItem } from "@/components/ui/select"

import type { Selection } from "./api"
import { modelLabel, sourceLabel } from "./models"

interface ModelSelectContentProps {
  models: Selection[]
  side?: ComponentProps<typeof SelectContent>["side"]
}

/** Select popup listing models, with the server of each remote model. */
export function ModelSelectContent({ models, side }: ModelSelectContentProps) {
  return (
    <SelectContent
      align="end"
      side={side}
      alignItemWithTrigger={false}
      className="w-max max-w-[min(22rem,85vw)] min-w-48"
    >
      {models.map((item) => (
        <SelectItem
          key={item.revision}
          value={item.revision}
          title={item.endpoint || item.model}
        >
          <span className="min-w-0 truncate">{modelLabel(item)}</span>
          {item.endpoint && (
            <span className="max-w-[50%] shrink-0 truncate text-xs text-muted-foreground">
              {sourceLabel(item)}
            </span>
          )}
        </SelectItem>
      ))}
    </SelectContent>
  )
}
