import { useQueryClient, type UseQueryResult } from "@tanstack/react-query"

import type { ChatId } from "@/features/chats/api"
import { invalidateChat } from "@/features/chats/queries"

import type { ComposerController } from "../../../-components/composer"
import { useDraft } from "../../../-hooks/use-draft"
import type { useInference } from "../../../-hooks/use-inference"
import type { useAttachments } from "./use-attachments"
import type { useReplyAction } from "./use-reply-action"
import type { useSendMessage } from "./use-send-message"

interface ChatComposerOptions {
  chatId: ChatId
  history: Pick<UseQueryResult<unknown>, "error" | "isError" | "isFetching">
  send: ReturnType<typeof useSendMessage>
  inference: ReturnType<typeof useInference>
  replyAction: ReturnType<typeof useReplyAction>
  attachments: Pick<ReturnType<typeof useAttachments>, "attach" | "busy">
  /** Whether a reply is running or waiting to start. */
  replying: boolean
  /** How many prompts wait behind the running reply. */
  queued: number
  /** Runs right before a prompt is sent. */
  onSubmit: () => void
}

/** A composer for an existing chat. Prompts and PDFs go to the chat and a picked model is saved on it. */
export function useChatComposer({
  chatId,
  history,
  send,
  inference,
  replyAction,
  attachments,
  replying,
  queued,
  onSubmit,
}: ChatComposerOptions): ComposerController {
  const queryClient = useQueryClient()
  const [draft, setDraft] = useDraft(chatId)

  const busy =
    history.isError ||
    inference.change.isPending ||
    send.isPending ||
    replyAction.isPending

  const submit = () => {
    if (!inference.selection) {
      return
    }

    const content = draft.trim()

    setDraft("")

    onSubmit()

    send.mutate({
      content,
      revision: inference.selection.revision,
      clientRequestId: crypto.randomUUID(),
    })
  }

  const reload = () => {
    send.reset()
    inference.reload()
    replyAction.reset()

    void invalidateChat(queryClient, chatId)
  }

  const error = history.isError
    ? history.error
    : (send.error ?? replyAction.error ?? inference.error)

  return {
    draft,
    setDraft,
    submit,
    stop: replyAction.stop,
    disabled: busy || inference.unavailable,
    attachPdfs: attachments.attach,
    attachBusy: attachments.busy,
    picker: {
      ...inference.picker,
      existing: true,
      queued,
      disabled: busy || replying,
    },
    errors: error
      ? [
          {
            message: error.message,
            actionLabel: "Reload",
            onAction: reload,
            actionPending: history.isFetching,
          },
        ]
      : [],
  }
}
