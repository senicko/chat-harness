import { createFileRoute } from "@tanstack/react-router"

import { inferenceQueryOptions } from "@/features/inference/queries"

import { PageHeader } from "../-components/page-header"
import { Composer } from "./-components/composer"
import { useNewChatComposer } from "./-hooks/use-new-chat-composer"

export const Route = createFileRoute("/_app/(chat)/")({
  loader: async ({ context: { queryClient } }) => {
    await queryClient
      .query({ ...inferenceQueryOptions(), staleTime: "static" })
      .catch(() => undefined)
  },
  component: NewChatPage,
})

function NewChatPage() {
  const composer = useNewChatComposer()

  return (
    <>
      <PageHeader title="New chat" />
      <div className="flex flex-1 flex-col items-center justify-center gap-6 pb-24">
        <h2 className="px-4 text-center text-[15px]/[22px] font-medium text-muted-foreground">
          What can I help with?
        </h2>
        <Composer controller={composer} />
      </div>
    </>
  )
}
