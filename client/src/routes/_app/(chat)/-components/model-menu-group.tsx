import {
  DropdownMenuEmpty,
  DropdownMenuFilter,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuList,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSearch,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "@/components/ui/dropdown-menu"
import type { Selection } from "@/features/inference/api"
import {
  groupBySource,
  searchText,
  sourceLabel,
} from "@/features/inference/models"

interface ModelMenuGroupProps {
  /** The picked model, undefined when it can no longer be picked. */
  selection?: Selection
  /** Models listed before More models. */
  shortList: Selection[]
  /** Every model, listed under More models with a search. */
  models: Selection[]
  /** Called with the revision of the chosen model. */
  onSelect: (revision: string | null) => void
}

/** Menu group that picks a model from a short list or from every model under More models. */
export function ModelMenuGroup({
  selection,
  shortList,
  models,
  onSelect,
}: ModelMenuGroupProps) {
  return (
    <DropdownMenuGroup>
      <DropdownMenuLabel>Model</DropdownMenuLabel>
      <DropdownMenuRadioGroup
        value={selection?.revision ?? ""}
        onValueChange={onSelect}
        className="max-h-72 overflow-y-auto"
      >
        {shortList.map((item) => (
          <ModelItem key={item.revision} item={item} />
        ))}
      </DropdownMenuRadioGroup>
      <DropdownMenuSeparator />
      <DropdownMenuFilter autoHighlight>
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>More models</DropdownMenuSubTrigger>
          <DropdownMenuSubContent className="flex w-max max-w-[min(28rem,85vw)] min-w-56 flex-col p-0">
            <DropdownMenuSearch
              autoFocus
              aria-label="Search models"
              placeholder="Search models"
            />
            <DropdownMenuList className="max-h-72">
              <DropdownMenuRadioGroup
                value={selection?.revision ?? ""}
                onValueChange={onSelect}
              >
                {groupBySource(models).map(({ label, items }) => (
                  <DropdownMenuGroup key={label}>
                    <DropdownMenuLabel>{label}</DropdownMenuLabel>
                    {items.map((item) => (
                      <ModelItem key={item.revision} item={item} hideSource />
                    ))}
                  </DropdownMenuGroup>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuList>
            <DropdownMenuEmpty>No matching models</DropdownMenuEmpty>
          </DropdownMenuSubContent>
        </DropdownMenuSub>
      </DropdownMenuFilter>
    </DropdownMenuGroup>
  )
}

interface ModelItemProps {
  item: Selection
  /** Leaves out where the model runs, for lists grouped by it. */
  hideSource?: boolean
}

/** A model to pick, labeled with where it runs. */
function ModelItem({ item, hideSource }: ModelItemProps) {
  return (
    <DropdownMenuRadioItem
      value={item.revision}
      label={searchText(item)}
      title={item.endpoint || item.model}
    >
      <span className="min-w-0 truncate">{item.model}</span>
      {!hideSource && (
        <span className="ml-auto max-w-40 shrink-0 truncate text-xs text-muted-foreground">
          {sourceLabel(item)}
        </span>
      )}
    </DropdownMenuRadioItem>
  )
}
