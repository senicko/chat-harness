import { useState } from "react"

import { ConfirmDialog } from "@/components/confirm-dialog"
import type { ArchivedChat } from "@/features/chats/api"

interface DeleteChatDialogProps {
  /** The chat waiting for confirmation, or undefined when the dialog is closed. */
  chat?: ArchivedChat
  busy: boolean
  error: Error | null
  onConfirm: (chat: ArchivedChat) => void
  onDismiss: () => void
}

/** Asks before deleting an archived chat for good. */
export function DeleteChatDialog({
  chat,
  busy,
  error,
  onConfirm,
  onDismiss,
}: DeleteChatDialogProps) {
  const [lastChat, setLastChat] = useState(chat)

  if (chat && chat !== lastChat) {
    setLastChat(chat)
  }

  const shown = chat ?? lastChat

  return (
    <ConfirmDialog
      open={chat !== undefined}
      title="Delete this chat?"
      description={
        <>
          {shown?.title} and all of its messages will be deleted. This cannot be
          undone. Attached PDF files stay on your disk.
        </>
      }
      confirmLabel="Delete"
      destructive
      confirmDisabled={busy || !chat}
      onConfirm={() => {
        if (chat) {
          onConfirm(chat)
        }
      }}
      onDismiss={onDismiss}
    >
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error.message}
        </p>
      )}
    </ConfirmDialog>
  )
}
