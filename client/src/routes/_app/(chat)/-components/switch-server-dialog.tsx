import { ConfirmDialog } from "@/components/confirm-dialog"
import type { Selection } from "@/features/inference/api"
import { sourceLabel } from "@/features/inference/models"

interface SwitchServerDialogProps {
  /** The model waiting for confirmation, or undefined when the dialog is closed. */
  item?: Selection
  /** Paused messages of the chat, mentioned as part of what the server receives. */
  queued?: number
  onConfirm: () => void
  onDismiss: () => void
}

/** Asks before a chat switches to a model on another server, which receives the chat history. */
export function SwitchServerDialog({
  item,
  queued,
  onConfirm,
  onDismiss,
}: SwitchServerDialogProps) {
  return (
    <ConfirmDialog
      open={!!item}
      title={<>Switch to {item?.model}?</>}
      description={
        <>
          Your next message will send this chat’s completed history
          {queued ? " and paused messages" : ""} to {item && sourceLabel(item)}.
        </>
      }
      confirmLabel="Switch model"
      onConfirm={onConfirm}
      onDismiss={onDismiss}
    />
  )
}
