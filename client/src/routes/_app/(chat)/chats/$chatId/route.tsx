import { useQuery } from "@tanstack/react-query"
import { createFileRoute, notFound } from "@tanstack/react-router"

import { RouteNotFound } from "@/components/route-not-found"
import { Spinner } from "@/components/ui/spinner"
import type { ChatId } from "@/features/chats/api"
import {
  chatsQueryOptions,
  messagesQueryOptions,
} from "@/features/chats/queries"
import { inferenceQueryOptions } from "@/features/inference/queries"
import { SidecarError } from "@/integrations/sidecar"

import { PageHeader } from "../../../-components/page-header"
import { Composer } from "../../-components/composer"
import { useInference } from "../../-hooks/use-inference"
import { AttachmentsButton } from "./-components/attachments-button"
import { AttachmentsCard } from "./-components/attachments-card"
import { DocumentPane } from "./-components/document-pane"
import { EmbedDialog } from "./-components/embed-dialog"
import { JumpToLatest } from "./-components/jump-to-latest"
import { MessageList } from "./-components/message-list"
import { ReadingLinksProvider } from "./-components/reading-links"
import { ReadingPanes } from "./-components/reading-panes"
import { ReplaceDialog } from "./-components/replace-dialog"
import { useAttachments } from "./-hooks/use-attachments"
import { useChatComposer } from "./-hooks/use-chat-composer"
import { useReadingPane } from "./-hooks/use-reading-pane"
import { useReplyAction } from "./-hooks/use-reply-action"
import { useReplyStream } from "./-hooks/use-reply-stream"
import { useSendMessage } from "./-hooks/use-send-message"
import { useStickToBottom } from "./-hooks/use-stick-to-bottom"
import { messageQueue } from "./-utils/message-queue"
import { withStreamedReply } from "./-utils/reply-parts"

export const Route = createFileRoute("/_app/(chat)/chats/$chatId")({
  loader: async ({ context: { queryClient }, params: { chatId } }) => {
    try {
      await Promise.all([
        queryClient.query({
          ...messagesQueryOptions(chatId),
          staleTime: "static",
        }),
        queryClient.query({
          ...inferenceQueryOptions(chatId),
          staleTime: "static",
        }),
      ])
    } catch (error) {
      if (
        error instanceof SidecarError &&
        (error.code === "invalid" || error.code === "notFound")
      ) {
        throw notFound()
      }
      // Other failures still render the chat.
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
  const title = useChatTitle(chatId)
  const history = useQuery(messagesQueryOptions(chatId))
  const send = useSendMessage(chatId)
  const inference = useInference(chatId)
  const attachments = useAttachments(chatId)

  const {
    ref: scrollRef,
    atBottom,
    scrollToBottom,
  } = useStickToBottom<HTMLDivElement>()

  const messages = history.data ?? []

  const { reply, anchor, count, pendingPrompt } = messageQueue(
    messages,
    send.isPending ? send.variables : undefined
  )

  const streamed = useReplyStream(chatId, reply?.id)
  const replyAction = useReplyAction(
    chatId,
    reply?.id,
    inference.selection?.revision
  )

  const shownMessages = withStreamedReply(messages, reply?.id, streamed)
  const reading = useReadingPane(chatId, attachments, shownMessages)

  const composer = useChatComposer({
    chatId,
    history,
    send,
    inference,
    replyAction,
    attachments,
    replying: !!reply,
    queued: count,
    onSubmit: () => scrollToBottom(),
  })

  return (
    <div className="relative flex min-h-0 flex-1">
      <ReadingLinksProvider
        openCitation={reading.openCitation}
        openGraph={reading.openGraph}
      >
        <ReadingPanes
          documentPane={
            reading.documents.active && (
              <DocumentPane
                chatId={chatId}
                tabs={reading.documents.open}
                active={reading.documents.active}
                onActivate={reading.showTab}
                onClose={reading.closeTab}
                onRelink={attachments.startRelink}
                className="flex-1 pt-12"
              />
            )
          }
        >
          <div
            ref={scrollRef}
            className="transcript-scroller @container min-w-0 flex-1 overflow-x-hidden overflow-y-auto"
          >
            <div className="flex min-h-full flex-col">
              <MessageList
                messages={shownMessages}
                pendingPrompt={pendingPrompt}
                queue={
                  anchor && {
                    id: anchor.id,
                    count,
                    disabled: composer.disabled,
                    sendNow: () => replyAction.sendNow(anchor.id),
                  }
                }
              />
              <div className="sticky bottom-0 z-10 mt-auto bg-[linear-gradient(to_bottom,transparent,var(--background)_2rem)] pt-2 pb-3">
                {!atBottom && (
                  <JumpToLatest
                    onJump={() => scrollToBottom({ animated: true })}
                    className="absolute bottom-full left-1/2 mb-2 -translate-x-1/2"
                  />
                )}
                <Composer controller={composer} />
              </div>
            </div>
          </div>
          {(attachments.attachments.length > 0 || reading.attachmentsError) &&
            (reading.cardCollapsed ? (
              <AttachmentsButton
                count={attachments.attachments.length}
                onExpand={() => reading.setCardCollapsed(false)}
                className="absolute top-14 right-2 z-20 max-w-[calc(100%-1rem)]"
              />
            ) : (
              <AttachmentsCard
                attachments={attachments.attachments}
                activeId={reading.documents.active?.id}
                error={reading.attachmentsError}
                busy={attachments.busy}
                onCollapse={() => reading.setCardCollapsed(true)}
                onOpen={reading.showTab}
                onRelink={attachments.startRelink}
                onDetach={attachments.detach}
                onEmbed={(id) => attachments.embed([id])}
                onReveal={attachments.reveal}
                className="absolute top-14 right-2 z-20 max-w-[calc(100%-1rem)]"
              />
            ))}
        </ReadingPanes>
      </ReadingLinksProvider>
      <EmbedDialog
        documents={reading.embedDocuments}
        onEmbed={reading.acceptEmbedOffer}
        onDismiss={reading.dismissEmbedOffer}
      />
      <ReplaceDialog
        path={attachments.pendingReplace?.path}
        busy={attachments.busy}
        onConfirm={attachments.confirmReplace}
        onDismiss={attachments.dismissReplace}
      />
      <PageHeader
        title={title}
        className="absolute inset-x-0 top-0 z-10 border-b bg-background"
      />
    </div>
  )
}
