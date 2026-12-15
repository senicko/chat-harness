import { useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute, notFound } from "@tanstack/react-router"
import { ArrowDownIcon } from "lucide-react"

import { inferenceOptions } from "@/features/chats/inference"
import { PromptInput } from "@/components/prompt-input"
import { RouteNotFound } from "@/components/route-not-found"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import type { ChatId } from "@/features/chats/api"
import {
  chatKeys,
  chatsQueryOptions,
  messagesQueryOptions,
} from "@/features/chats/queries"
import { useStickToBottom } from "@/hooks/use-stick-to-bottom"
import { SidecarError } from "@/integrations/sidecar"

import { InferencePicker } from "../../-components/inference-picker"
import { useInference } from "../../-hooks/use-inference"
import { ComposerError } from "../../-components/composer-error"
import { PageHeader } from "../../../-components/page-header"
import { useDraft } from "../../-hooks/use-draft"
import { MessageList } from "./-components/message-list"
import { useReplyAction } from "./-hooks/use-reply-action"
import { useReplyStream } from "./-hooks/use-reply-stream"
import { useSendMessage } from "./-hooks/use-send-message"
import { messageQueue } from "./-utils/message-queue"

export const Route = createFileRoute("/_app/(chat)/chats/$chatId")({
  loader: async ({ context: { queryClient }, params: { chatId } }) => {
    try {
      await queryClient.query({
        ...messagesQueryOptions(chatId),
        staleTime: "static",
      })

      await queryClient.query({
        ...inferenceOptions(chatId),
        staleTime: "static",
      })
    } catch (error) {
      if (
        error instanceof SidecarError &&
        (error.code === "invalid" || error.code === "notFound")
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
  const inference = useInference(chatId)
  const replyAction = useReplyAction(chatId)
  const [draft, setDraft] = useDraft(chatId)

  const {
    ref: scrollRef,
    atBottom,
    scrollToBottom,
  } = useStickToBottom<HTMLDivElement>()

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
    if (!inference.selection) {
      return
    }

    const content = draft.trim()

    setDraft("")
    scrollToBottom()

    send.mutate({
      content,
      revision: inference.selection.revision,
      clientRequestId: crypto.randomUUID(),
    })
  }

  const reload = () => {
    send.reset()
    void inference.reload()
    replyAction.reset()

    void Promise.all([
      queryClient.invalidateQueries({ queryKey: chatKeys.messages(chatId) }),
      queryClient.invalidateQueries({ queryKey: chatKeys.list }),
    ])
  }

  const actionsDisabled =
    historyFailed ||
    inference.change.isPending ||
    send.isPending ||
    replyAction.isPending

  const jumpToLatest = () => scrollToBottom({ animated: true })

  const error = historyFailed
    ? history.error
    : (send.error ?? replyAction.error ?? inference.error)

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <div
        ref={scrollRef}
        className="transcript-scroller min-h-0 flex-1 overflow-x-hidden overflow-y-auto"
      >
        <div className="flex min-h-full flex-col">
          <MessageList
            messages={shownMessages}
            pendingPrompt={pendingPrompt}
            queue={
              anchor && {
                id: anchor.id,
                count,
                disabled: actionsDisabled || inference.unavailable,
                sendNow: () => {
                  if (!inference.selection) {
                    return
                  }

                  replyAction.mutate({
                    revision: inference.selection.revision,
                    type: "sendNow",
                    queuedId: anchor.id,
                    expectedReplyId: reply?.id ?? null,
                  })
                },
              }
            }
          />
          <div className="sticky bottom-0 z-10 mt-auto">
            <div className="relative mx-auto w-full max-w-3xl px-4 pt-2">
              {!atBottom && (
                <Button
                  type="button"
                  variant="outline"
                  size="icon"
                  aria-label="Jump to latest"
                  onClick={jumpToLatest}
                  className="absolute bottom-full left-1/2 mb-2 -translate-x-1/2 rounded-full bg-background/70 shadow-sm backdrop-blur-sm dark:bg-background/70"
                >
                  <ArrowDownIcon />
                </Button>
              )}
              <div className="relative isolate">
                <div
                  aria-hidden
                  className="absolute top-[calc(50%-0.5rem)] bottom-0 left-1/2 -z-10 w-screen -translate-x-1/2 bg-[linear-gradient(to_bottom,transparent,var(--background)_1rem)]"
                />
                <PromptInput
                  value={draft}
                  onValueChange={setDraft}
                  onSubmit={submit}
                  onStop={
                    reply &&
                    (() =>
                      replyAction.mutate({ type: "stop", replyId: reply.id }))
                  }
                  disabled={actionsDisabled || inference.unavailable}
                  autoFocus
                />
              </div>
            </div>
            <div className="bg-background">
              <div className="mx-auto flex w-full max-w-3xl flex-col gap-2 px-4 pt-2 pb-3">
                <InferencePicker
                  inference={inference}
                  existing
                  queued={count}
                  disabled={actionsDisabled || !!reply}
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
          </div>
        </div>
      </div>
      <PageHeader
        title={title}
        className="absolute inset-x-0 top-0 z-10 border-b bg-background/70 backdrop-blur-sm"
      />
    </div>
  )
}
