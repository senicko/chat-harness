import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import {
  SectionItem,
  SectionItemDescription,
  SectionItemText,
  SectionItemTitle,
} from "@/components/section"
import { FieldError } from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import { chooseExtractionModel, type Selection } from "@/features/inference/api"
import { extractionModelQueryOptions } from "@/features/inference/queries"

import { ModelSelect } from "./model-select"

/** Picks the model that reads facts from attached documents. */
export function ExtractionModel({ models }: { models: Selection[] }) {
  const client = useQueryClient()
  const chosen = useQuery(extractionModelQueryOptions())

  const current = models.find((item) => item.revision === chosen.data?.revision)

  const choose = useMutation({
    mutationFn: chooseExtractionModel,
    onSettled: () => invalidateChanged(client, "chooseExtractionModel"),
  })

  return (
    <>
      <SectionItem>
        <SectionItemText>
          <SectionItemTitle htmlFor="extraction-model">
            Fact reading
          </SectionItemTitle>
          <SectionItemDescription>
            Reads facts from attached documents. A smaller model finishes
            sooner.
          </SectionItemDescription>
        </SectionItemText>
        <ModelSelect
          id="extraction-model"
          models={models}
          current={current}
          disabled={chosen.isPending || choose.isPending || models.length === 0}
          onChange={(id) => choose.mutate(id)}
        />
      </SectionItem>
      <FieldError>{(chosen.error ?? choose.error)?.message}</FieldError>
    </>
  )
}
