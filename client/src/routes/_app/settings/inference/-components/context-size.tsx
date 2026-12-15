import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import {
  SectionItem,
  SectionItemDescription,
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

const label = (tokens: number) => `${formatTokens(tokens)} tokens`

/** Picks how many tokens each local model holds at once. */
export function ContextSize() {
  const client = useQueryClient()
  const size = useQuery(contextSizeQueryOptions())

  const change = useMutation({
    mutationFn: setContextSize,
    onSuccess: (tokens) =>
      client.setQueryData(inferenceKeys.contextSize, tokens),
  })

  const shown = change.isPending ? change.variables : size.data

  return (
    <>
      <SectionItem>
        <SectionItemText>
          <SectionItemTitle htmlFor="context-size">
            Context size
          </SectionItemTitle>
          <SectionItemDescription>
            How much of the chat and the found passages a local model reads at
            once. Larger sizes use more memory. Changing it restarts local
            models.
          </SectionItemDescription>
        </SectionItemText>
        <Select
          disabled={size.isPending || change.isPending}
          value={shown ?? null}
          onValueChange={(tokens: number | null) => {
            if (tokens && tokens !== size.data) {
              change.mutate(tokens)
            }
          }}
        >
          <SelectTrigger id="context-size" className="min-w-32">
            <SelectValue>{shown && label(shown)}</SelectValue>
          </SelectTrigger>
          <SelectContent align="end" alignItemWithTrigger={false}>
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
