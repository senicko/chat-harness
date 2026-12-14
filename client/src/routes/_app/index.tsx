import { useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"

import { PromptInput } from "@/components/prompt-input"
import { chatKeys } from "@/features/chats/queries"

import { ComposerError } from "./-components/composer-error"
import { PageHeader } from "./-components/page-header"
import { NEW_CHAT_DRAFT, useDraft } from "./-hooks/use-draft"
import { useStartChat } from "./-hooks/use-start-chat"

export const Route = createFileRoute("/_app/")({
  component: NewChatPage,
})

function NewChatPage() {
  const navigate = Route.useNavigate()
  const queryClient = useQueryClient()
  const startChat = useStartChat()
  const [draft, setDraft] = useDraft(NEW_CHAT_DRAFT)

  const submit = () => {
    const prompt = draft.trim()
    setDraft("")
    startChat.mutate(prompt, {
      onSuccess: (chat) =>
        navigate({ to: "/chats/$chatId", params: { chatId: chat.id } }),
    })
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
        <div className="flex w-full max-w-3xl flex-col gap-2">
          <PromptInput
            value={draft}
            onValueChange={setDraft}
            onSubmit={submit}
            disabled={startChat.isPending}
            autoFocus
          />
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
