import { Link } from "@tanstack/react-router"
import { ChevronDownIcon, Settings2Icon } from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import type { Selection } from "@/features/inference/api"
import { pickerShortList } from "@/features/inference/models"

import { useModelSwitch } from "../-hooks/use-model-switch"
import { useThinking } from "../-hooks/use-thinking"
import { ModelMenuGroup } from "./model-menu-group"
import { ReasoningMenuGroup } from "./reasoning-menu-group"
import { SwitchServerDialog } from "./switch-server-dialog"

export interface ModelChange {
  item: Selection
  /** Revision of the model being replaced. */
  expected: string
}

export interface InferencePickerProps {
  /** The picked model, undefined when it can no longer be picked. */
  selection?: Selection
  /** The saved model. Nothing renders until it is known. */
  current?: Selection
  /** Every model the chat can switch to, listed under More models. */
  models: Selection[]
  /** Models listed before More models. */
  pinned: Selection[]
  onChange: (change: ModelChange) => void
  changing: boolean
  disabled: boolean
  /** Asks before an existing chat switches to another server. */
  existing?: boolean
  /** Paused messages of the chat, mentioned when switching servers. */
  queued?: number
}

/** Model and reasoning picker under the composer, or a link to set up models when none are available. */
export function InferencePicker({ current, ...props }: InferencePickerProps) {
  if (!current) {
    return null
  }

  return <ModelPicker current={current} {...props} />
}

function ModelPicker({
  selection,
  current,
  models,
  pinned,
  onChange,
  changing,
  disabled,
  existing,
  queued,
}: InferencePickerProps & { current: Selection }) {
  const thinking = useThinking()
  const { open, setOpen, pendingChange, select, confirm, dismiss } =
    useModelSwitch({ models, selection, current, changing, existing, onChange })

  const shortList = pickerShortList(pinned, selection)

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
              {selection ? selection.model : "Choose model"}
            </span>
            {thinking.level && (
              <span className="shrink-0 text-muted-foreground">
                {thinking.level.label}
              </span>
            )}
            <ChevronDownIcon className="text-muted-foreground" />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            align="end"
            side="top"
            className="w-max max-w-[min(28rem,85vw)] min-w-48"
          >
            <ModelMenuGroup
              selection={selection}
              shortList={shortList}
              models={models}
              onSelect={select}
            />
            {(thinking.level || thinking.error) && (
              <>
                <DropdownMenuSeparator />
                <ReasoningMenuGroup
                  value={thinking.level?.value}
                  levels={thinking.levels}
                  onChange={thinking.change}
                  error={thinking.error}
                />
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      )}
      <SwitchServerDialog
        item={pendingChange?.item}
        queued={queued}
        onConfirm={confirm}
        onDismiss={dismiss}
      />
    </div>
  )
}
