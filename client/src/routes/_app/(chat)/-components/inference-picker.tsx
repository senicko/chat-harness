import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { ChevronDownIcon, Settings2Icon } from "lucide-react"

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
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { invalidateChanged } from "@/features/chats/changes"
import {
  setThinking,
  type Selection,
  type Thinking,
} from "@/features/inference/api"
import { modelLabel, sourceLabel } from "@/features/inference/models"
import {
  inferenceKeys,
  thinkingQueryOptions,
} from "@/features/inference/queries"

const LEVELS: { value: Thinking; label: string }[] = [
  { value: "auto", label: "Auto" },
  { value: "off", label: "Off" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
]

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

/** Model and reasoning picker under the composer, or a link to set up models when none are available. */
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
  const client = useQueryClient()
  const thinking = useQuery(thinkingQueryOptions())
  const [open, setOpen] = useState(false)
  const [confirm, setConfirm] = useState<ModelChange>()

  const changeThinking = useMutation({
    mutationFn: setThinking,
    onMutate: (next) => client.setQueryData(inferenceKeys.thinking, next),
    onSettled: () => invalidateChanged(client, "setThinking"),
  })

  const level = LEVELS.find((item) => item.value === thinking.data)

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
      setOpen(false)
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
        <DropdownMenu open={open} onOpenChange={setOpen}>
          <DropdownMenuTrigger
            disabled={disabled}
            render={
              <Button
                size="sm"
                variant="ghost"
                aria-label="Model and reasoning"
                title={selection && (selection.endpoint || "On this Mac")}
                className="max-w-full gap-1.5 px-2 text-[13px] font-normal"
              />
            }
          >
            <span className="min-w-0 truncate">
              {selection ? modelLabel(selection) : "Choose model"}
            </span>
            {level && (
              <span className="shrink-0 text-muted-foreground">
                {level.label}
              </span>
            )}
            <ChevronDownIcon className="text-muted-foreground" />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            align="end"
            side="top"
            className="w-max max-w-[min(22rem,85vw)] min-w-48"
          >
            <DropdownMenuGroup>
              <DropdownMenuLabel>Model</DropdownMenuLabel>
              <DropdownMenuRadioGroup
                value={selection?.revision ?? ""}
                onValueChange={select}
                disabled={changing}
              >
                {models.map((item) => (
                  <DropdownMenuRadioItem
                    key={item.revision}
                    value={item.revision}
                    title={item.endpoint || item.model}
                  >
                    <span className="min-w-0 truncate">{modelLabel(item)}</span>
                    {item.endpoint && (
                      <span className="ml-auto max-w-[50%] shrink-0 truncate text-xs text-muted-foreground">
                        {sourceLabel(item)}
                      </span>
                    )}
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
            {level && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  <DropdownMenuLabel>Reasoning</DropdownMenuLabel>
                  <DropdownMenuRadioGroup
                    value={level.value}
                    onValueChange={(value: Thinking) => {
                      if (value !== level.value) {
                        changeThinking.mutate(value)
                      }
                    }}
                  >
                    {LEVELS.map((item) => (
                      <DropdownMenuRadioItem
                        key={item.value}
                        value={item.value}
                      >
                        {item.label}
                      </DropdownMenuRadioItem>
                    ))}
                  </DropdownMenuRadioGroup>
                </DropdownMenuGroup>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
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
