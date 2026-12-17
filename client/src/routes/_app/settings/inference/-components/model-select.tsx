import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import type { Selection } from "@/features/inference/api"
import { groupBySource } from "@/features/inference/models"

interface ModelSelectProps {
  id: string
  models: Selection[]
  current?: Selection
  disabled: boolean
  onChange: (revision: string) => void
}

/** Settings select that picks one of the given models, listed by where they run. */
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
            {current ? current.model : "Choose model"}
          </span>
        </SelectValue>
      </SelectTrigger>
      <SelectContent
        align="end"
        alignItemWithTrigger={false}
        className="max-h-80 w-max max-w-[min(22rem,85vw)] min-w-48"
      >
        {groupBySource(models).map(({ label, items }) => (
          <SelectGroup key={label}>
            <SelectLabel>{label}</SelectLabel>
            {items.map((item) => (
              <SelectItem
                key={item.revision}
                value={item.revision}
                title={item.endpoint || item.model}
              >
                <span className="min-w-0 truncate">{item.model}</span>
              </SelectItem>
            ))}
          </SelectGroup>
        ))}
      </SelectContent>
    </Select>
  )
}
