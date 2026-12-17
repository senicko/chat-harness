import { useMutation, useQueryClient } from "@tanstack/react-query"

import { ConfirmDialog } from "@/components/confirm-dialog"
import { FieldError } from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import { uninstallModel, type LibraryItem } from "@/features/inference/api"
import { formatBytes } from "@/lib/format-bytes"

interface UninstallModelDialogProps {
  /** The model to confirm deleting. The dialog is closed while this is unset. */
  removing?: LibraryItem
  onClose: () => void
}

/** Confirms deleting a downloaded model, deletes it and shows why the last delete failed. */
export function UninstallModelDialog({
  removing,
  onClose,
}: UninstallModelDialogProps) {
  const client = useQueryClient()

  const uninstall = useMutation({
    mutationFn: uninstallModel,
    onSettled: () => invalidateChanged(client, "uninstallModel"),
  })

  return (
    <>
      <FieldError>{uninstall.error?.message}</FieldError>
      <ConfirmDialog
        open={!!removing}
        title={<>Delete {removing?.model}?</>}
        description={
          <>
            This frees {formatBytes(removing?.size ?? 0)} on this Mac. Chats
            that use it can’t reply until you download it again.
          </>
        }
        confirmLabel="Delete"
        destructive
        onConfirm={() => {
          if (removing) {
            uninstall.mutate(removing.model)
          }

          onClose()
        }}
        onDismiss={onClose}
      />
    </>
  )
}
