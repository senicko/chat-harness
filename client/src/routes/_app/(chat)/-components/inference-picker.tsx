import { useState } from "react"
import { Link } from "@tanstack/react-router"
import { Settings2Icon } from "lucide-react"

import {
  AlertDialog,
  AlertDialogContent,
  AlertDialogTitle,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogCancel,
  AlertDialogAction,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Select, SelectTrigger, SelectValue } from "@/components/ui/select"
import type { Selection } from "@/features/inference/api"
import { ModelSelectContent } from "@/features/inference/model-select-content"
import { modelLabel, sourceLabel } from "@/features/inference/models"

interface ModelChange {
  item: Selection
  /** Revision of the model being replaced. */
  expected: string
}

export interface InferencePickerProps {
  /** The picked model, undefined when it can no longer be picked. */
  selection?: Selection
  /** The saved model. Nothing renders until it is known. */
  current?: Selection
  /** Models offered in the picker. */
  models: Selection[]
  onChange: (change: ModelChange) => void
  changing: boolean
  disabled: boolean
  /** Asks before an existing chat switches to another server. */
  existing?: boolean
  /** Paused messages of the chat, mentioned when switching servers. */
  queued?: number
}

/** Model picker under the composer, or a link to set up models when none are available. */
export function InferencePicker({
  selection,
  current,
  models,
  onChange,
  changing,
  disabled,
  existing,
  queued,
}: InferencePickerProps) {
  const [confirm, setConfirm] = useState<ModelChange>()

  if (!current) {
    return null
  }

  function select(id: string | null) {
    const item = models.find((entry) => entry.revision === id)
    if (!item || !current || item.revision === selection?.revision) {
      return
    }

    const request = { item, expected: current.revision }

    if (existing && item.endpoint && item.endpoint !== current.endpoint) {
      setConfirm(request)
    } else {
      onChange(request)
    }
  }

  return (
    <div className="flex min-h-7 justify-end">
      {models.length === 0 ? (
        <Button
          size="sm"
          variant="ghost"
          className="font-normal text-muted-foreground"
          nativeButton={false}
          render={<Link to="/settings/inference" />}
        >
          <Settings2Icon />
          Set up models
        </Button>
      ) : (
        <Select
          value={selection?.revision ?? null}
          onValueChange={select}
          disabled={disabled || changing}
        >
          <SelectTrigger
            aria-label="Model"
            size="sm"
            title={selection && (selection.endpoint || "On this Mac")}
            className="max-w-full gap-1 border-0 bg-transparent px-2 text-[13px] font-normal text-muted-foreground shadow-none hover:bg-muted hover:text-foreground dark:bg-transparent dark:hover:bg-muted"
          >
            <SelectValue className="min-w-0">
              <span className="truncate">
                {selection ? modelLabel(selection) : "Choose model"}
              </span>
            </SelectValue>
          </SelectTrigger>
          <ModelSelectContent models={models} side="top" />
        </Select>
      )}
      <AlertDialog
        open={!!confirm}
        onOpenChange={(open) => {
          if (!open) {
            setConfirm(undefined)
          }
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              Switch to {confirm && modelLabel(confirm.item)}?
            </AlertDialogTitle>
            <AlertDialogDescription>
              Your next message will send this chat’s completed history
              {queued ? " and paused messages" : ""} to{" "}
              {confirm && sourceLabel(confirm.item)}.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                if (confirm) {
                  onChange(confirm)

                  setConfirm(undefined)
                }
              }}
            >
              Switch model
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
