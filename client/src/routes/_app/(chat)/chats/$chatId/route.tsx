import { useQuery } from "@tanstack/react-query"
import { createFileRoute, notFound } from "@tanstack/react-router"

import { RouteNotFound } from "@/components/route-not-found"
import { Spinner } from "@/components/ui/spinner"
import { canEmbed } from "@/features/attachments/api"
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
import { useReadingState } from "../../-hooks/use-reading-state"
import { AttachmentsCard } from "./-components/attachments-card"
import { DocumentPane } from "./-components/document-pane"
import { EmbedDialog } from "./-components/embed-dialog"
import { JumpToLatest } from "./-components/jump-to-latest"
import { MessageList } from "./-components/message-list"
import { ReadingPanes } from "./-components/reading-panes"
import { ReplaceDialog } from "./-components/replace-dialog"
import { useAttachments } from "./-hooks/use-attachments"
import { useChatComposer } from "./-hooks/use-chat-composer"
import { useReplyAction } from "./-hooks/use-reply-action"
import { useReplyStream } from "./-hooks/use-reply-stream"
import { useSendMessage } from "./-hooks/use-send-message"
import { useStickToBottom } from "./-hooks/use-stick-to-bottom"
import { citedAttachment, parseCitation } from "./-utils/citations"
import { messageQueue } from "./-utils/message-queue"
import { openDocuments } from "./-utils/open-documents"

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
  const title = useChatTitle(chatId)
  const history = useQuery(messagesQueryOptions(chatId))
  const send = useSendMessage(chatId)
  const inference = useInference(chatId)
  const reading = useReadingState(chatId)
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

  const shownMessages =
    reply && streamed
      ? messages.map((message) =>
          message.id === reply.id ? { ...message, ...streamed } : message
        )
      : messages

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

  const documents = openDocuments(reading.tabs, attachments.attachments)

  const openCitation = (url: string) => {
    const citation = parseCitation(url)
    const attachment =
      citation && citedAttachment(attachments.attachments, citation)

    if (citation && attachment) {
      reading.openDocument(attachment.id, citation.page)
    }
  }

  const attachmentsError =
    attachments.error ??
    (reading.attachFailure ? new Error(reading.attachFailure) : null)

  return (
    <div className="relative flex min-h-0 flex-1">
      <ReadingPanes
        documentPane={
          documents.active && (
            <DocumentPane
              chatId={chatId}
              tabs={documents.open}
              active={documents.active}
              onActivate={reading.openDocument}
              onClose={reading.closeDocument}
              onRelink={attachments.startRelink}
              onMissing={attachments.refresh}
              pageRequest={reading.pageRequest}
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
              onAppLink={openCitation}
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
        {(attachments.attachments.length > 0 || attachmentsError) && (
          <AttachmentsCard
            attachments={attachments.attachments}
            activeId={documents.active?.id}
            error={attachmentsError}
            busy={attachments.busy}
            collapsed={reading.cardCollapsed}
            onCollapsedChange={reading.setCardCollapsed}
            onOpen={reading.openDocument}
            onRelink={attachments.startRelink}
            onDetach={attachments.detach}
            onEmbed={(id) => attachments.embed([id])}
            onReveal={attachments.reveal}
            className="absolute top-14 right-2 z-20 max-w-[calc(100%-1rem)]"
          />
        )}
      </ReadingPanes>
      <EmbedDialog
        documents={attachments.attachments.filter(
          (attachment) =>
            reading.embedOffer.includes(attachment.id) && canEmbed(attachment)
        )}
        onEmbed={() => {
          attachments.embed(reading.embedOffer)

          reading.dismissEmbedOffer()
        }}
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
        className="absolute inset-x-0 top-0 z-10 border-b bg-glass"
      />
    </div>
  )
}
