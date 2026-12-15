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
    <AlertDialog
      open={path !== undefined}
      onOpenChange={(open) => {
        if (!open) {
          onDismiss()
        }
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Use a different file?</AlertDialogTitle>
          <AlertDialogDescription>
            {name} does not match the attached PDF. It may be another version of
            the document.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction disabled={busy} onClick={onConfirm}>
            Use this file
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
