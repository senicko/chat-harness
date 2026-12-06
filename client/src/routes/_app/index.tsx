import { useState } from "react"
import { createFileRoute } from "@tanstack/react-router"

import { PromptInput } from "@/components/prompt-input"

import { PageHeader } from "./-components/page-header"
import { useStartChat } from "./-hooks/use-start-chat"

export const Route = createFileRoute("/_app/")({
  component: NewChatPage,
})

function NewChatPage() {
  const navigate = Route.useNavigate()
  const startChat = useStartChat()
  const [draft, setDraft] = useState("")

  const submit = () => {
    startChat.mutate(draft.trim(), {
      onSuccess: (chat) =>
        navigate({ to: "/chats/$chatId", params: { chatId: chat.id } }),
    })
  }

  return (
    <>
      <PageHeader title="New chat" />
      <div className="flex flex-1 flex-col items-center justify-center gap-8 px-4 pb-24">
        <h2 className="text-center text-3xl font-medium tracking-tight">
          What can I help with?
        </h2>
        <div className="flex w-full max-w-3xl flex-col gap-2">
          <PromptInput
            value={draft}
            onValueChange={setDraft}
            onSubmit={submit}
            busy={startChat.isPending}
            autoFocus
          />
          {startChat.isError && (
            <p role="alert" className="px-5 text-sm text-destructive">
              {startChat.error.message}
            </p>
          )}
        </div>
      </div>
    </>
  )
}
