import { useState } from "react"

import type { Selection } from "@/features/inference/api"

import type { ModelChange } from "../-components/inference-picker"
import { needsServerConfirm } from "../-utils/server-switch"

interface ModelSwitchOptions {
  /** Every model the chat can switch to. */
  models: Selection[]
  /** The picked model. */
  selection?: Selection
  /** The saved model. */
  current: Selection
  changing: boolean
  /** Asks before an existing chat switches to another server. */
  existing?: boolean
  onChange: (change: ModelChange) => void
}

/**
 * Menu open state and model picks.
 * Ignores picks while a change is saving and holds a server switch in pendingChange until it is confirmed or dismissed.
 */
export function useModelSwitch({
  models,
  selection,
  current,
  changing,
  existing,
  onChange,
}: ModelSwitchOptions) {
  const [open, setOpen] = useState(false)
  const [pendingChange, setPendingChange] = useState<ModelChange>()

  function select(id: string | null) {
    const item = models.find((entry) => entry.revision === id)
    if (changing || !item || item.revision === selection?.revision) {
      return
    }

    const request = { item, expected: current.revision }

    if (needsServerConfirm(existing, item, current)) {
      setOpen(false)
      setPendingChange(request)
    } else {
      onChange(request)
    }
  }

  function confirm() {
    if (pendingChange) {
      onChange(pendingChange)

      setPendingChange(undefined)
    }
  }

  return {
    open,
    setOpen,
    pendingChange,
    select,
    confirm,
    dismiss: () => setPendingChange(undefined),
  }
}
