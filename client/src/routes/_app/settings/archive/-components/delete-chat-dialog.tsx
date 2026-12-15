import { useState } from "react"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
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
    <AlertDialog
      open={chat !== undefined}
      onOpenChange={(open) => {
        if (!open) {
          onDismiss()
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete this chat?</AlertDialogTitle>
          <AlertDialogDescription>
            {shown?.title} and all of its messages will be deleted. This cannot
            be undone. Attached PDF files stay on your disk.
          </AlertDialogDescription>
        </AlertDialogHeader>
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {error.message}
          </p>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={busy || !chat}
            onClick={() => {
              if (chat) {
                onConfirm(chat)
              }
            }}
          >
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
