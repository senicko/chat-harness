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
import {
  Select,
  SelectTrigger,
  SelectValue,
  SelectContent,
} from "@/components/ui/select"
import { modelLabel, type Selection } from "@/features/chats/inference"

import { ModelOptions } from "./model-options"
import type { useInference } from "../-hooks/use-inference"

interface Props {
  inference: ReturnType<typeof useInference>
  disabled: boolean
  existing?: boolean
  queued?: number
}

export function InferencePicker({
  inference,
  disabled,
  existing,
  queued,
}: Props) {
  const { selection, current, ready, change } = inference

  const [confirm, setConfirm] = useState<{
    item: Selection
    expected: string
  }>()

  if (!current) {
    return null
  }

  function select(id: string | null) {
    const item = ready.find((entry) => entry.revision === id)
    if (!item || !current || item.revision === selection?.revision) {
      return
    }

    const request = { item, expected: current.revision }

    if (existing && item.endpoint && item.endpoint !== current.endpoint) {
      setConfirm(request)
    } else {
      change.mutate(request)
    }
  }

  return (
    <div className="flex min-h-7 justify-end px-1">
      {ready.length === 0 ? (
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
          disabled={disabled || change.isPending}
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
          <SelectContent
            align="end"
            side="top"
            alignItemWithTrigger={false}
            className="w-max max-w-[min(22rem,85vw)] min-w-48"
          >
            <ModelOptions models={ready} />
          </SelectContent>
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
              {confirm && new URL(confirm.item.endpoint).host}.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                if (confirm) {
                  change.mutate(confirm)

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
