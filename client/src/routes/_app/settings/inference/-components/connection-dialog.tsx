import { useIsMutating } from "@tanstack/react-query"

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import type { Connection, ConnectionProvider } from "@/features/inference/api"
import { inferenceKeys } from "@/features/inference/queries"

import { ConnectionForm } from "./connection-form"

interface ConnectionDialogProps {
  open: boolean
  editing?: Connection
  connected: ConnectionProvider[]
  onOpenChange: (open: boolean) => void
  /** Called with a newly connected provider, which the dialog then edits. */
  onConnected: (connection: Connection) => void
}

/** Connects a provider or edits a connection. Stays open while saving. */
export function ConnectionDialog({
  open,
  editing,
  connected,
  onOpenChange,
  onConnected,
}: ConnectionDialogProps) {
  const saving =
    useIsMutating({ mutationKey: inferenceKeys.saveConnection }) > 0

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
            {editing ? "Edit provider" : "Connect a provider"}
          </DialogTitle>
          <DialogDescription className="sr-only">
            Connect OpenAI, Claude or a server with a Chat Completions API, and
            choose the model IDs it offers.
          </DialogDescription>
        </DialogHeader>
        <ConnectionForm
          key={editing?.id ?? "new"}
          editing={editing}
          connected={connected}
          onDone={(added) => {
            if (added) {
              onConnected(added)
            } else {
              onOpenChange(false)
            }
          }}
        />
      </DialogContent>
    </Dialog>
  )
}
