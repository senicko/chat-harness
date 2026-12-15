import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { BrainIcon } from "lucide-react"

import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { invalidateChanged } from "@/features/chats/changes"
import { setThinking, type Thinking } from "@/features/inference/api"
import {
  inferenceKeys,
  thinkingQueryOptions,
} from "@/features/inference/queries"

const LEVELS: { value: Thinking; label: string }[] = [
  { value: "auto", label: "Auto" },
  { value: "off", label: "Off" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
]

/** Picks how much models think before they answer, for every chat. */
export function ThinkingPicker({ disabled }: { disabled: boolean }) {
  const client = useQueryClient()
  const level = useQuery(thinkingQueryOptions())

  const change = useMutation({
    mutationFn: setThinking,
    onMutate: (next) => client.setQueryData(inferenceKeys.thinking, next),
    onSettled: () => invalidateChanged(client, "setThinking"),
  })

  const current = LEVELS.find((item) => item.value === level.data)

  if (!current) {
    return null
  }

  return (
    <Select
      value={current.value}
      onValueChange={(value) => {
        if (value && value !== current.value) {
          change.mutate(value)
        }
      }}
      disabled={disabled}
    >
      <SelectTrigger
        aria-label="Thinking"
        size="sm"
        title="Thinking"
        className="gap-1 border-0 bg-transparent px-2 text-[13px] font-normal text-muted-foreground shadow-none hover:bg-muted hover:text-foreground dark:bg-transparent dark:hover:bg-muted"
      >
        <BrainIcon />
        <SelectValue>{current.label}</SelectValue>
      </SelectTrigger>
      <SelectContent
        align="end"
        side="top"
        alignItemWithTrigger={false}
        className="w-max min-w-32"
      >
        {LEVELS.map((item) => (
          <SelectItem key={item.value} value={item.value}>
            {item.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}
