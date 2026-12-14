import { useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute, notFound } from "@tanstack/react-router"
import { ArrowDownIcon } from "lucide-react"

import { PromptInput } from "@/components/prompt-input"
import { RouteNotFound } from "@/components/route-not-found"
import { Spinner } from "@/components/ui/spinner"
import type { ChatId } from "@/features/chats/api"
import {
  chatKeys,
  chatsQueryOptions,
  messagesQueryOptions,
} from "@/features/chats/queries"
import { useStickToBottom } from "@/hooks/use-stick-to-bottom"
import { HttpError } from "@/lib/http"

import { ComposerError } from "../../-components/composer-error"
import { PageHeader } from "../../-components/page-header"
import { useDraft } from "../../-hooks/use-draft"
import {
  floatingButtonClassName,
  GeneratingIndicator,
} from "./-components/generating-indicator"
import { MessageList } from "./-components/message-list"
import { useReplyStream } from "./-hooks/use-reply-stream"
import { useSendMessage } from "./-hooks/use-send-message"
import { useSendNow } from "./-hooks/use-send-now"
import { messageQueue } from "./-utils/message-queue"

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
      // Other failures are shown next to the composer.
    }
  },
  component: ChatPage,
  pendingComponent: ChatPending,
  notFoundComponent: () => (
    <RouteNotFound message="This chat does not exist." />
  ),
})

function useChatTitle(chatId: ChatId) {
  const { data: chats } = useQuery(chatsQueryOptions())

  return chats?.find((chat) => chat.id === chatId)?.title ?? "Chat"
}

function ChatPending() {
  const { chatId } = Route.useParams()
  const title = useChatTitle(chatId)

  return (
    <>
      <PageHeader title={title} />
      <div className="flex flex-1 items-center justify-center gap-2 text-sm text-muted-foreground">
        <Spinner aria-hidden />
        Loading messages
      </div>
    </>
  )
}

function ChatPage() {
  const { chatId } = Route.useParams()

  return <Conversation key={chatId} chatId={chatId} />
}

function Conversation({ chatId }: { chatId: ChatId }) {
  const queryClient = useQueryClient()
  const title = useChatTitle(chatId)
  const history = useQuery(messagesQueryOptions(chatId))
  const send = useSendMessage(chatId)
  const sendNow = useSendNow(chatId)
  const {
    ref: scrollRef,
    atBottom,
    scrollToBottom,
  } = useStickToBottom<HTMLDivElement>()
  const [draft, setDraft] = useDraft(chatId)

  const messages = history.data ?? []
  const historyFailed = history.isError
  const { reply, anchor, count, pendingPrompt } = messageQueue(
    messages,
    send.isPending ? send.variables : undefined
  )
  const streamed = useReplyStream(chatId, reply?.id)

  const shownMessages = reply
    ? messages.map((message) =>
        message.id === reply.id ? { ...message, ...streamed } : message
      )
    : messages

  const submit = () => {
    const content = draft.trim()
    setDraft("")
    scrollToBottom()
    send.mutate({ content, clientRequestId: crypto.randomUUID() })
  }

  const reload = () => {
    send.reset()
    sendNow.reset()
    void Promise.all([
      queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
      queryClient.invalidateQueries({ queryKey: chatKeys.list }),
    ])
  }

  const generating = reply !== undefined
  const jumpToLatest = () => scrollToBottom({ animated: true })
  const error = historyFailed ? history.error : (send.error ?? sendNow.error)

  return (
    <div className="relative min-h-0 flex-1">
      <div
        ref={scrollRef}
        className="transcript-scroller absolute inset-0 overflow-y-auto"
      >
        <MessageList
          messages={shownMessages}
          pendingPrompt={pendingPrompt}
          queue={
            anchor && {
              id: anchor.id,
              count,
              disabled: sendNow.isPending || send.isPending || historyFailed,
              sendNow: () =>
                sendNow.mutate({
                  queuedId: anchor.id,
                  expectedReplyId: reply?.id ?? null,
                }),
            }
          }
        />
      </div>
      <PageHeader
        title={title}
        className="absolute inset-x-0 top-0 z-10 border-b bg-background/70 backdrop-blur-sm"
      />
      <div className="pointer-events-none absolute inset-x-0 bottom-0 z-10 mx-auto flex w-full max-w-3xl flex-col gap-2 px-4 pb-4 *:pointer-events-auto">
        {(generating || !atBottom) && (
          <div className="absolute bottom-full left-1/2 mb-2 -translate-x-1/2">
            {generating ? (
              <GeneratingIndicator
                onJumpToLatest={atBottom ? undefined : jumpToLatest}
              />
            ) : (
              <button
                type="button"
                aria-label="Jump to latest"
                onClick={jumpToLatest}
                className={floatingButtonClassName}
              >
                <ArrowDownIcon />
              </button>
            )}
          </div>
        )}
        <PromptInput
          value={draft}
          onValueChange={setDraft}
          onSubmit={submit}
          busy={send.isPending}
          disabled={historyFailed}
          autoFocus
          className="bg-background/70 backdrop-blur-md"
        />
        {error && (
          <ComposerError
            message={error.message}
            onReload={reload}
            reloading={history.isFetching}
            className="rounded-2xl bg-background/70 py-1.5 backdrop-blur-md"
          />
        )}
      </div>
    </div>
  )
}
