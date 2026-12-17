import { ConfirmDialog } from "@/components/confirm-dialog"
import { attachmentLabel, type Attachment } from "@/features/attachments/api"

interface EmbedDialogProps {
  /** Documents offered for embedding. The dialog is closed when empty. */
  documents: Attachment[]
  onEmbed: () => void
  onDismiss: () => void
}

/** Offers to embed newly attached PDFs so the assistant can search them. */
export function EmbedDialog({
  documents,
  onEmbed,
  onDismiss,
}: EmbedDialogProps) {
  const subject =
    documents.length === 1
      ? attachmentLabel(documents[0])
      : `these ${documents.length} documents`

  return (
    <ConfirmDialog
      open={documents.length > 0}
      title="Embed for search?"
      description={
        <>
          Embedding lets the assistant search {subject} and cite pages. It runs
          on this Mac and downloads a 310 MB search model the first time. You
          can embed later from the Documents list.
        </>
      }
      confirmLabel="Embed"
      cancelLabel="Not now"
      onConfirm={onEmbed}
      onDismiss={onDismiss}
    />
  )
}
