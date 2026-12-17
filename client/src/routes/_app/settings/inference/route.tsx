import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"

import {
  Section,
  SectionContent,
  SectionHeader,
  SectionTitle,
} from "@/components/section"
import { FieldError } from "@/components/ui/field"
import { Spinner } from "@/components/ui/spinner"
import { pickable } from "@/features/inference/models"
import {
  connectionsQueryOptions,
  contextSizeQueryOptions,
  extractionModelQueryOptions,
  inferenceQueryOptions,
  modelsQueryOptions,
} from "@/features/inference/queries"

import { SettingsPage } from "../-components/settings-page"
import { DefaultModel } from "./-components/default-model"
import { ExtractionModel } from "./-components/extraction-model"
import { LocalModels } from "./-components/local-models"
import { PickerModels } from "./-components/picker-models"
import { Providers } from "./-components/providers"

export const Route = createFileRoute("/_app/settings/inference")({
  loader: async ({ context: { queryClient } }) => {
    await Promise.all([
      queryClient.query({ ...modelsQueryOptions(), staleTime: "static" }),
      queryClient.query({ ...inferenceQueryOptions(), staleTime: "static" }),
      queryClient.query({
        ...extractionModelQueryOptions(),
        staleTime: "static",
      }),
      queryClient.query({ ...contextSizeQueryOptions(), staleTime: "static" }),
      queryClient.query({
        ...connectionsQueryOptions(),
        staleTime: "static",
      }),
    ]).catch(() => undefined)
  },
  component: InferenceSettings,
})

function InferenceSettings() {
  const models = useQuery(modelsQueryOptions())

  if (models.isPending) {
    return (
      <SettingsPage title="Inference">
        <Spinner className="mx-auto mt-6" />
      </SettingsPage>
    )
  }

  const library = models.data ?? []
  const ready = pickable(library)
  const local = library.filter((item) => item.provider === "local")

  return (
    <SettingsPage title="Inference">
      <Section>
        <SectionHeader>
          <SectionTitle>Inference</SectionTitle>
        </SectionHeader>
        <SectionContent>
          <DefaultModel models={ready} />
          <ExtractionModel models={ready} />
        </SectionContent>
      </Section>
      <PickerModels models={library} />
      <Providers models={library} />
      <LocalModels models={local} />
      <FieldError className="mx-auto w-full max-w-2xl px-6">
        {models.error?.message}
      </FieldError>
    </SettingsPage>
  )
}
