import { ConfirmDialog } from "@/components/confirm-dialog"
import { fileName } from "@/lib/file-name"

interface ReplaceDialogProps {
  /** Path of the chosen file, or undefined when nothing waits for confirmation. */
  path?: string
  busy: boolean
  onConfirm: () => void
  onDismiss: () => void
}

/** Confirms relinking an attachment to a file with different content. */
export function ReplaceDialog({
  path,
  busy,
  onConfirm,
  onDismiss,
}: ReplaceDialogProps) {
  const name = path && fileName(path)

  return (
    <ConfirmDialog
      open={path !== undefined}
      title="Use a different file?"
      description={
        <>
          {name} does not match the attached PDF. It may be another version of
          the document.
        </>
      }
      confirmLabel="Use this file"
      confirmDisabled={busy}
      onConfirm={onConfirm}
      onDismiss={onDismiss}
    />
  )
}
