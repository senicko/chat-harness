import { Select, SelectTrigger, SelectValue } from "@/components/ui/select"
import type { Selection } from "@/features/inference/api"
import { ModelSelectContent } from "@/features/inference/model-select-content"
import { modelLabel } from "@/features/inference/models"

interface ModelSelectProps {
  id: string
  models: Selection[]
  current?: Selection
  disabled: boolean
  onChange: (revision: string) => void
}

/** Settings select that picks one of the given models. */
export function ModelSelect({
  id,
  models,
  current,
  disabled,
  onChange,
}: ModelSelectProps) {
  return (
    <Select
      disabled={disabled}
      value={current?.revision ?? null}
      onValueChange={(revision) => {
        if (revision) {
          onChange(revision)
        }
      }}
    >
      <SelectTrigger id={id} className="max-w-[60%] min-w-0">
        <SelectValue className="min-w-0">
          <span className="truncate">
            {current ? modelLabel(current) : "Choose model"}
          </span>
        </SelectValue>
      </SelectTrigger>
      <ModelSelectContent models={models} />
    </Select>
  )
}
