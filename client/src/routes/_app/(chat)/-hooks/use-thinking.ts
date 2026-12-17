import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import { invalidateChanged } from "@/features/chats/changes"
import { setThinking, type Thinking } from "@/features/inference/api"
import {
  inferenceKeys,
  thinkingQueryOptions,
} from "@/features/inference/queries"

export interface ThinkingLevel {
  value: Thinking
  label: string
}

const LEVELS: ThinkingLevel[] = [
  { value: "auto", label: "Auto" },
  { value: "off", label: "Off" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
]

/**
 * How much models reason before they reply, with the levels to choose from.
 * The level is undefined until the saved one has loaded. The error says why loading or saving
 * the level failed.
 */
export function useThinking() {
  const client = useQueryClient()
  const thinking = useQuery(thinkingQueryOptions())

  const changeThinking = useMutation({
    mutationFn: setThinking,
    onMutate: (next) => client.setQueryData(inferenceKeys.thinking, next),
    onSettled: () => invalidateChanged(client, "setThinking"),
  })

  const level = LEVELS.find((item) => item.value === thinking.data)

  return {
    level,
    levels: LEVELS,
    error: thinking.error ?? changeThinking.error,
    /** Saves another level and shows it right away. Does nothing for the current level. */
    change: (next: Thinking) => {
      if (next !== level?.value) {
        changeThinking.mutate(next)
      }
    },
  }
}
