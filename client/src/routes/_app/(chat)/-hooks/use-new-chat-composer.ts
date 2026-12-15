import { useQueryClient } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"

import type { ChatId } from "@/features/chats/api"
import { chatKeys } from "@/features/chats/queries"

import type { ComposerController } from "../-components/composer"
import type { ComposerErrorProps } from "../-components/composer-error"
import { NEW_CHAT_DRAFT, restoreDraft, useDraft } from "./use-draft"
import { useInference } from "./use-inference"
import { useStartChat, useStartChatWithPdfs } from "./use-start-chat"

/**
 * A composer for a chat that does not exist yet. Sending a prompt or attaching PDFs creates the chat
 * and opens it. Picking a model only remembers it for that chat.
 */
export function useNewChatComposer(): ComposerController {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const inference = useInference()
  const startChat = useStartChat()
  const startWithPdfs = useStartChatWithPdfs()
  const [draft, setDraft] = useDraft(NEW_CHAT_DRAFT)

  const starting = startChat.isPending || startWithPdfs.isPending

  const open = (chatId: ChatId) => {
    inference.reset()

    return navigate({ to: "/chats/$chatId", params: { chatId } })
  }

  const submit = () => {
    if (!inference.selection) {
      return
    }

    const prompt = draft.trim()

    setDraft("")

    startChat.mutate(
      { prompt, revision: inference.selection.revision },
      { onSuccess: (chat) => open(chat.id) }
    )
  }

  const attachPdfs = () => {
    if (!inference.selection) {
      return
    }

    startWithPdfs.mutate(
      { revision: inference.selection.revision },
      {
        onSuccess: (chat) => {
          if (!chat) {
            return
          }

          restoreDraft(chat.id, draft)
          setDraft("")

          return open(chat.id)
        },
      }
    )
  }

  const errors: ComposerErrorProps[] = []

  if (inference.error) {
    errors.push({
      message: inference.error.message,
      actionLabel: "Reload",
      onAction: inference.reload,
    })
  }

  if (startWithPdfs.error) {
    errors.push({
      message: startWithPdfs.error.message,
      actionLabel: "Dismiss",
      onAction: startWithPdfs.reset,
    })
  }

  if (startChat.error) {
    errors.push({
      message: startChat.error.message,
      actionLabel: "Dismiss",
      onAction: () => {
        startChat.reset()

        void queryClient.invalidateQueries({ queryKey: chatKeys.list })
      },
    })
  }

  return {
    draft,
    setDraft: (value) => {
      inference.pinDraft()

      setDraft(value)
    },
    submit,
    disabled: starting || inference.unavailable,
    attachPdfs,
    attachBusy: starting || !inference.selection,
    picker: { ...inference.picker, disabled: starting },
    errors,
  }
}
