import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute, notFound } from "@tanstack/react-router"

import { PromptInput } from "@/components/prompt-input"
import { RouteNotFound } from "@/components/route-not-found"
import type { ChatId } from "@/features/chats/api"
import {
  chatsQueryOptions,
  messagesQueryOptions,
} from "@/features/chats/queries"
import { useStickToBottom } from "@/hooks/use-stick-to-bottom"
import { HttpError } from "@/lib/http"

import { PageHeader } from "../../-components/page-header"
import { MessageList } from "./-components/message-list"
import { useReplyStream } from "./-hooks/use-reply-stream"
import { useSendMessage } from "./-hooks/use-send-message"

export const Route = createFileRoute("/_app/chats/$chatId")({
  loader: async ({ context: { queryClient }, params: { chatId } }) => {
    try {
      await queryClient.ensureQueryData(messagesQueryOptions(chatId))
    } catch (error) {
      // The server answers 400 for ids that are not UUIDs.
      if (
        error instanceof HttpError &&
        (error.status === 400 || error.status === 404)
      ) {
        throw notFound()
      }

      throw error
    }
  },
  component: ChatPage,
  notFoundComponent: () => (
    <RouteNotFound message="This chat does not exist." />
  ),
})

function ChatPage() {
  const { chatId } = Route.useParams()

  return <Conversation key={chatId} chatId={chatId} />
}

function Conversation({ chatId }: { chatId: ChatId }) {
  const { data: chats } = useSuspenseQuery(chatsQueryOptions())
  const { data: messages } = useSuspenseQuery(messagesQueryOptions(chatId))
  const send = useSendMessage(chatId)
  const { ref: scrollRef, scrollToBottom } = useStickToBottom<HTMLDivElement>()
  const [draft, setDraft] = useState("")

  const last = messages.at(-1)
  const reply = last?.status === "generating" ? last : undefined
  const streamed = useReplyStream(chatId, reply?.id)

  const title = chats.find((chat) => chat.id === chatId)?.title ?? "Chat"
  const shownMessages = reply
    ? messages.map((message) =>
        message.id === reply.id ? { ...message, ...streamed } : message
      )
    : messages

  const submit = () => {
    const content = draft.trim()
    setDraft("")
    scrollToBottom()
    send.mutate(content, {
      onError: () => setDraft((current) => current || content),
    })
  }

  return (
    <>
      <PageHeader title={title} />
      <div ref={scrollRef} className="min-h-0 flex-1 overflow-y-auto">
        <MessageList
          messages={shownMessages}
          pendingPrompt={send.isPending ? send.variables : undefined}
        />
      </div>
      <div className="relative mx-auto flex w-full max-w-3xl flex-col gap-2 px-4 pb-4 before:pointer-events-none before:absolute before:inset-x-0 before:bottom-full before:h-12 before:bg-linear-to-t before:from-background before:from-40% before:to-transparent">
        {/* Positioned so its ring and shadow paint above the fade. */}
        <PromptInput
          value={draft}
          onValueChange={setDraft}
          onSubmit={submit}
          busy={send.isPending || reply !== undefined}
          autoFocus
          className="relative"
        />
        {send.isError && (
          <p role="alert" className="px-5 text-sm text-destructive">
            {send.error.message}
          </p>
        )}
      </div>
    </>
  )
}
