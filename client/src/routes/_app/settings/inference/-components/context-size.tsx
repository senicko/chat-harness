import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import {
  SectionItem,
  SectionItemHeading,
  SectionItemText,
  SectionItemTitle,
} from "@/components/section"
import { FieldError } from "@/components/ui/field"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { CONTEXT_SIZES, setContextSize } from "@/features/inference/api"
import {
  contextSizeQueryOptions,
  inferenceKeys,
} from "@/features/inference/queries"
import { formatTokens } from "@/lib/format-tokens"

type Choice = number | "auto"

const label = (choice: Choice) =>
  choice === "auto" ? "Auto" : `${formatTokens(choice)} tokens`

/** Picks how many tokens each local model holds at once, or Auto for the most each model
 * supports in this Mac's memory. */
export function ContextSize() {
  const client = useQueryClient()
  const size = useQuery(contextSizeQueryOptions())

  const change = useMutation({
    mutationFn: setContextSize,
    onSuccess: (tokens) =>
      client.setQueryData(inferenceKeys.contextSize, tokens),
  })

  const saved: Choice | undefined =
    size.data === undefined ? undefined : (size.data ?? "auto")
  const shown: Choice | undefined = change.isPending
    ? (change.variables ?? "auto")
    : saved

  return (
    <>
      <SectionItem>
        <SectionItemText>
          <SectionItemHeading info="How much text a local model holds at once. Auto gives each model the most it supports in this Mac’s memory, and a fixed size uses less. Long chats send the newest messages that fit. Changing it restarts local models.">
            <SectionItemTitle htmlFor="context-size">
              Context length
            </SectionItemTitle>
          </SectionItemHeading>
        </SectionItemText>
        <Select<Choice>
          disabled={size.isPending || change.isPending}
          value={shown ?? null}
          onValueChange={(choice: Choice | null) => {
            if (choice !== null && choice !== saved) {
              change.mutate(choice === "auto" ? null : choice)
            }
          }}
        >
          <SelectTrigger id="context-size" className="min-w-32">
            <SelectValue>{shown !== undefined && label(shown)}</SelectValue>
          </SelectTrigger>
          <SelectContent align="end" alignItemWithTrigger={false}>
            <SelectItem value="auto">{label("auto")}</SelectItem>
            {CONTEXT_SIZES.map((tokens) => (
              <SelectItem key={tokens} value={tokens}>
                {label(tokens)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </SectionItem>
      <FieldError>{(size.error ?? change.error)?.message}</FieldError>
    </>
  )
}
