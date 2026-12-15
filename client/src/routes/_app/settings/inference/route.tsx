import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"

import { FieldError } from "@/components/ui/field"
import { Spinner } from "@/components/ui/spinner"
import {
  contextSizeQueryOptions,
  extractionModelQueryOptions,
  inferenceQueryOptions,
  modelsQueryOptions,
} from "@/features/inference/queries"

import { SettingsPage } from "../-components/settings-page"
import { DefaultModel } from "./-components/default-model"
import { InferenceServers } from "./-components/inference-servers"
import { LocalModels } from "./-components/local-models"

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

  const local = models.data?.filter((item) => item.provider === "local") ?? []
  const servers = models.data?.filter((item) => item.provider !== "local") ?? []

  return (
    <SettingsPage title="Inference">
      <DefaultModel />
      <LocalModels models={local} />
      <InferenceServers servers={servers} />
      <FieldError className="mx-auto w-full max-w-2xl px-6">
        {models.error?.message}
      </FieldError>
    </SettingsPage>
  )
}
