import { SelectItem } from "@/components/ui/select"
import {
  modelLabel,
  sourceLabel,
  type Selection,
} from "@/features/chats/inference"

export function ModelOptions({ models }: { models: Selection[] }) {
  return models.map((item) => (
    <SelectItem
      key={item.revision}
      value={item.revision}
      title={item.endpoint || item.model}
    >
      <span className="min-w-0 truncate">{modelLabel(item)}</span>
      {item.endpoint && (
        <span className="max-w-[50%] shrink-0 truncate text-xs text-muted-foreground">
          {sourceLabel(item)}
        </span>
      )}
    </SelectItem>
  ))
}
