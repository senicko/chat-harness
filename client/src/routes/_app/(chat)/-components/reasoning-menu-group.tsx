import {
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
} from "@/components/ui/dropdown-menu"
import type { Thinking } from "@/features/inference/api"

import type { ThinkingLevel } from "../-hooks/use-thinking"

interface ReasoningMenuGroupProps {
  /** The saved level, undefined when it could not be loaded. */
  value?: Thinking
  levels: ThinkingLevel[]
  onChange: (value: Thinking) => void
  /** Why loading or saving the level failed. */
  error?: Error | null
}

/** Menu group that picks how much models reason. */
export function ReasoningMenuGroup({
  value,
  levels,
  onChange,
  error,
}: ReasoningMenuGroupProps) {
  return (
    <DropdownMenuGroup>
      <DropdownMenuLabel>Reasoning</DropdownMenuLabel>
      {value !== undefined && (
        <DropdownMenuRadioGroup
          value={value}
          onValueChange={(next: Thinking) => onChange(next)}
        >
          {levels.map((item) => (
            <DropdownMenuRadioItem key={item.value} value={item.value}>
              {item.label}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      )}
      {error && (
        <p
          role="alert"
          className="max-w-64 px-1.5 py-1 text-xs text-destructive"
        >
          {error.message}
        </p>
      )}
    </DropdownMenuGroup>
  )
}
