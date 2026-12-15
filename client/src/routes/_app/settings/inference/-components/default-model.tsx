import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import {
  Section,
  SectionContent,
  SectionHeader,
  SectionItem,
  SectionItemDescription,
  SectionItemText,
  SectionItemTitle,
  SectionTitle,
} from "@/components/section"
import { FieldError } from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import { chooseModel } from "@/features/inference/api"
import {
  newChatModel,
  pickable,
  sourceLabel,
} from "@/features/inference/models"
import {
  inferenceQueryOptions,
  modelsQueryOptions,
} from "@/features/inference/queries"

import { ContextSize } from "./context-size"
import { ExtractionModel } from "./extraction-model"
import { ModelSelect } from "./model-select"

export function DefaultModel() {
  const client = useQueryClient()
  const models = useQuery(modelsQueryOptions())
  const defaults = useQuery(inferenceQueryOptions())

  const ready = pickable(models.data)
  const current = newChatModel(ready, defaults.data)

  const choose = useMutation({
    mutationFn: ({ id, expected }: { id: string; expected: string }) =>
      chooseModel(id, expected),
    onSettled: () => invalidateChanged(client, "chooseModel"),
  })

  return (
    <Section>
      <SectionHeader>
        <SectionTitle>Inference</SectionTitle>
      </SectionHeader>
      <SectionContent>
        <SectionItem>
          <SectionItemText>
            <SectionItemTitle htmlFor="default-model">Chat</SectionItemTitle>
            <SectionItemDescription>
              {ready.length === 0
                ? "Install a model or add a server first."
                : current && sourceLabel(current)}
            </SectionItemDescription>
          </SectionItemText>
          <ModelSelect
            id="default-model"
            models={ready}
            current={current}
            disabled={!defaults.data || choose.isPending || ready.length === 0}
            onChange={(id) => {
              if (defaults.data) {
                choose.mutate({ id, expected: defaults.data.revision })
              }
            }}
          />
        </SectionItem>
        <FieldError>{(defaults.error ?? choose.error)?.message}</FieldError>
        <ContextSize />
        <ExtractionModel models={ready} />
      </SectionContent>
    </Section>
  )
}
