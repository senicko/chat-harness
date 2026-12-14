import { useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"

import { inferenceOptions } from "@/features/chats/inference"
import { PromptInput } from "@/components/prompt-input"
import { chatKeys } from "@/features/chats/queries"

import { InferencePicker } from "./-components/inference-picker"
import { useInference } from "./-hooks/use-inference"
import { ComposerError } from "./-components/composer-error"
import { PageHeader } from "../-components/page-header"
import { NEW_CHAT_DRAFT, useDraft } from "./-hooks/use-draft"
import { useStartChat } from "./-hooks/use-start-chat"

export const Route = createFileRoute("/_app/(chat)/")({
  loader: async ({ context: { queryClient } }) => {
    await queryClient
      .query({ ...inferenceOptions(), staleTime: "static" })
      .catch(() => undefined)
  },
  component: NewChatPage,
})

function NewChatPage() {
  const navigate = Route.useNavigate()
  const queryClient = useQueryClient()
  const inference = useInference()
  const startChat = useStartChat()
  const [draft, setDraft] = useDraft(NEW_CHAT_DRAFT)

  const submit = () => {
    if (!inference.selection) {
      return
    }

    const prompt = draft.trim()

    setDraft("")

    startChat.mutate(
      { prompt, revision: inference.selection.revision },
      {
        onSuccess: (chat) => {
          inference.reset()

          return navigate({ to: "/chats/$chatId", params: { chatId: chat.id } })
        },
      }
    )
  }

  const reload = () => {
    startChat.reset()

    void queryClient.invalidateQueries({ queryKey: chatKeys.list })
  }

  return (
    <>
      <PageHeader title="New chat" />
      <div className="flex flex-1 flex-col items-center justify-center gap-6 px-4 pb-24">
        <h2 className="text-center text-[15px]/[22px] font-medium text-muted-foreground">
          What can I help with?
        </h2>
        <div className="flex w-full max-w-3xl flex-col gap-1">
          <PromptInput
            value={draft}
            onValueChange={(value) => {
              inference.pinDraft()

              setDraft(value)
            }}
            onSubmit={submit}
            disabled={startChat.isPending || inference.unavailable}
            autoFocus
          />
          <InferencePicker
            inference={inference}
            disabled={startChat.isPending}
          />
          {inference.error && (
            <ComposerError
              message={inference.error.message}
              onReload={() => void inference.reload()}
            />
          )}
          {startChat.isError && (
            <ComposerError
              message={startChat.error.message}
              onReload={reload}
            />
          )}
        </div>
      </div>
    </>
  )
}
