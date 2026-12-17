import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import {
  SectionItem,
  SectionItemDescription,
  SectionItemText,
  SectionItemTitle,
} from "@/components/section"
import { FieldError } from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import { chooseModel, type Selection } from "@/features/inference/api"
import { newChatModel, sourceLabel } from "@/features/inference/models"
import { inferenceQueryOptions } from "@/features/inference/queries"

import { ModelSelect } from "./model-select"

/** Picks the model that new chats start with. */
export function DefaultModel({ models }: { models: Selection[] }) {
  const client = useQueryClient()
  const defaults = useQuery(inferenceQueryOptions())

  const current = newChatModel(models, defaults.data)

  const choose = useMutation({
    mutationFn: ({ id, expected }: { id: string; expected: string }) =>
      chooseModel(id, expected),
    onSettled: () => invalidateChanged(client, "chooseModel"),
  })

  return (
    <>
      <SectionItem>
        <SectionItemText>
          <SectionItemTitle htmlFor="default-model">
            New chat model
          </SectionItemTitle>
          <SectionItemDescription>
            {models.length === 0
              ? "Download a model or connect a provider first."
              : current && sourceLabel(current)}
          </SectionItemDescription>
        </SectionItemText>
        <ModelSelect
          id="default-model"
          models={models}
          current={current}
          disabled={!defaults.data || choose.isPending || models.length === 0}
          onChange={(id) => {
            if (defaults.data) {
              choose.mutate({ id, expected: defaults.data.revision })
            }
          }}
        />
      </SectionItem>
      <FieldError>{(defaults.error ?? choose.error)?.message}</FieldError>
    </>
  )
}
