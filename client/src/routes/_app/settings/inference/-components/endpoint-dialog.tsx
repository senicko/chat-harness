import { useIsMutating } from "@tanstack/react-query"

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import type { Selection } from "@/features/inference/api"
import { inferenceKeys } from "@/features/inference/queries"

import { EndpointForm } from "./endpoint-form"

interface EndpointDialogProps {
  open: boolean
  editing?: Selection
  onOpenChange: (open: boolean) => void
}

/** Adds or edits a Chat Completions endpoint. Stays open while saving. */
export function EndpointDialog({
  open,
  editing,
  onOpenChange,
}: EndpointDialogProps) {
  const saving = useIsMutating({ mutationKey: inferenceKeys.saveEndpoint }) > 0

  return (
    <Dialog
      open={open}
      onOpenChange={(value) => {
        if (!saving) {
          onOpenChange(value)
        }
      }}
    >
      <DialogContent
        showCloseButton={!saving}
        className="max-h-[calc(100svh-2rem)] max-w-[29rem] gap-5 overflow-y-auto p-6 sm:max-w-[29rem] [&_[data-slot=dialog-close]]:top-6 [&_[data-slot=dialog-close]]:right-5"
      >
        <DialogHeader>
          <DialogTitle className="text-lg">
            {editing ? "Edit endpoint" : "Add endpoint"}
          </DialogTitle>
          <DialogDescription className="sr-only">
            Connect a Chat Completions inference server.
          </DialogDescription>
        </DialogHeader>
        <EndpointForm
          key={editing?.revision ?? "new"}
          editing={editing}
          onDone={() => onOpenChange(false)}
        />
      </DialogContent>
    </Dialog>
  )
}
