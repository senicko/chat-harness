import { useState, type ReactNode } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  CheckIcon,
  ChevronDownIcon,
  ChevronRightIcon,
  SearchIcon,
} from "lucide-react"

import { SearchInput } from "@/components/search-input"
import {
  Section,
  SectionContent,
  SectionDescription,
  SectionHeader,
  SectionTitle,
} from "@/components/section"
import { FieldError } from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import { pinModel, type LibraryItem } from "@/features/inference/api"
import {
  groupBySource,
  pickable,
  pickerShortList,
  searchModels,
  sourceLabel,
} from "@/features/inference/models"
import { inferenceKeys } from "@/features/inference/queries"
import { cn } from "@/lib/utils"

import { useShiftIntoView } from "../-hooks/use-shift-into-view"

interface Pin {
  revision: string
  pinned: boolean
}

/** Chooses which models the picker lists before More models, next to a preview of the picker. */
export function PickerModels({ models }: { models: LibraryItem[] }) {
  const client = useQueryClient()

  const pin = useMutation({
    mutationFn: ({ revision, pinned }: Pin) => pinModel(revision, pinned),
    onMutate: async ({ revision, pinned }: Pin) => {
      await client.cancelQueries({ queryKey: inferenceKeys.models })

      client.setQueryData<LibraryItem[]>(inferenceKeys.models, (library) =>
        library?.map((item) =>
          item.revision === revision ? { ...item, pinned } : item
        )
      )
    },
    onSettled: () => invalidateChanged(client, "pinModel"),
  })

  const ready = pickable(models)

  return (
    <Section>
      <SectionHeader>
        <SectionTitle>Model picker</SectionTitle>
        <SectionDescription>
          Check the models the picker lists first. The rest stay under More
          models.
        </SectionDescription>
      </SectionHeader>
      <SectionContent className="@container">
        {ready.length === 0 ? (
          <SectionDescription>
            Download a model or connect a provider to choose models here.
          </SectionDescription>
        ) : (
          <div className="grid items-start gap-6 @xl:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
            <ModelChecklist
              models={ready}
              onToggle={(item) =>
                pin.mutate({ revision: item.revision, pinned: !item.pinned })
              }
            />
            <PickerPreview models={ready} className="hidden @xl:flex" />
          </div>
        )}
        <FieldError>{pin.error?.message}</FieldError>
      </SectionContent>
    </Section>
  )
}

interface ModelChecklistProps {
  models: LibraryItem[]
  onToggle: (item: LibraryItem) => void
}

/** Models grouped by where they run, checked when pinned, with a search above long lists. */
function ModelChecklist({ models, onToggle }: ModelChecklistProps) {
  const [query, setQuery] = useState("")

  const groups = groupBySource(searchModels(models, query))

  return (
    <div className="flex max-h-96 min-w-0 flex-col gap-2 @xl:h-96">
      {models.length > 8 && (
        <SearchInput
          aria-label="Search models"
          placeholder="Search models"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      )}
      <div
        role="group"
        aria-label="Models the picker lists first"
        className="list-scroller edge-fade flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto"
      >
        {groups.map(({ label, items }) => (
          <div key={label} className="flex flex-col">
            <div className="flex min-h-8 items-center px-2 text-xs text-muted-foreground">
              <span className="truncate">{label}</span>
            </div>
            {items.map((item) => (
              <button
                key={item.revision}
                type="button"
                role="checkbox"
                aria-checked={item.pinned}
                title={item.model}
                onClick={() => onToggle(item)}
                className="flex min-h-8 items-center gap-2 rounded-md px-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50"
              >
                <span className="min-w-0 flex-1 truncate">{item.model}</span>
                <CheckIcon
                  className={cn("size-4 shrink-0", !item.pinned && "invisible")}
                />
              </button>
            ))}
          </div>
        ))}
        {groups.length === 0 && (
          <div className="px-2 py-4 text-sm text-muted-foreground">
            No matching models
          </div>
        )}
      </div>
    </div>
  )
}

interface PickerPreviewProps {
  models: LibraryItem[]
  className?: string
}

/** A working copy of the chat model picker that changes nothing outside itself. */
function PickerPreview({ models, className }: PickerPreviewProps) {
  const [chosen, setChosen] = useState<string>()
  const [open, setOpen] = useState(true)
  const [more, setMore] = useState(false)
  const [query, setQuery] = useState("")
  const submenu = useShiftIntoView(more)

  const pinned = models.filter((item) => item.pinned)
  const current =
    models.find((item) => item.revision === chosen) ?? pinned[0] ?? models[0]
  const shortList = pickerShortList(pinned, current)
  const groups = groupBySource(searchModels(models, query))

  function choose(item: LibraryItem) {
    setChosen(item.revision)
    setOpen(false)
    setMore(false)
    setQuery("")
  }

  function toggle() {
    setOpen(!open)
    setMore(false)
    setQuery("")
  }

  return (
    <div
      role="region"
      aria-label="Model picker preview"
      className={cn(
        "h-96 min-w-0 flex-col justify-end gap-2 rounded-lg bg-muted/50 p-3 text-xs",
        className
      )}
    >
      {open && (
        <div
          className="relative flex items-end"
          onPointerLeave={(event) => {
            const typing =
              document.activeElement instanceof HTMLInputElement &&
              event.currentTarget.contains(document.activeElement)

            if (!typing) {
              setMore(false)
            }
          }}
        >
          <PreviewPanel className="w-max max-w-full">
            <PreviewLabel>Model</PreviewLabel>
            <div className="flex max-h-48 flex-col overflow-y-auto">
              {shortList.map((item) => (
                <PreviewItem
                  key={item.revision}
                  item={item}
                  checked={item === current}
                  showSource
                  onClick={() => choose(item)}
                  onPointerEnter={() => setMore(false)}
                />
              ))}
            </div>
            <div className="-mx-1 my-1 h-px bg-border" />
            <button
              type="button"
              aria-expanded={more}
              onClick={() => setMore(true)}
              onPointerEnter={() => setMore(true)}
              className={cn(
                "flex items-center gap-1.5 rounded-md px-2 py-1 text-left outline-none hover:bg-accent focus-visible:bg-accent",
                more && "bg-accent text-accent-foreground"
              )}
            >
              More models
              <ChevronRightIcon className="ml-auto size-3" />
            </button>
            <div className="-mx-1 my-1 h-px bg-border" />
            <PreviewLabel>Reasoning</PreviewLabel>
            <div className="px-2 py-1">Auto</div>
          </PreviewPanel>
          {more && (
            <div
              ref={submenu}
              className="absolute bottom-0 left-full z-10 w-max max-w-[min(28rem,85vw)] pl-1"
            >
              <PreviewPanel className="p-0">
                <SearchField
                  value={query}
                  onChange={setQuery}
                  className="border-b px-2.5 *:data-[slot=search]:h-7 *:data-[slot=search]:text-xs"
                />
                <div className="flex h-56 flex-col overflow-y-auto p-1">
                  {groups.map(({ label, items }) => (
                    <div key={label} className="flex flex-col">
                      <PreviewLabel>{label}</PreviewLabel>
                      {items.map((item) => (
                        <PreviewItem
                          key={item.revision}
                          item={item}
                          checked={item === current}
                          onClick={() => choose(item)}
                        />
                      ))}
                    </div>
                  ))}
                  {groups.length === 0 && (
                    <div className="px-2 py-4 text-center text-muted-foreground">
                      No matching models
                    </div>
                  )}
                </div>
              </PreviewPanel>
            </div>
          )}
        </div>
      )}
      <button
        type="button"
        aria-expanded={open}
        onClick={toggle}
        className="flex max-w-full items-center gap-1 self-start rounded-md px-2 py-1 outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50"
      >
        <span className="min-w-0 truncate">{current.model}</span>
        <span className="text-muted-foreground">Auto</span>
        <ChevronDownIcon className="size-3 shrink-0 text-muted-foreground" />
      </button>
    </div>
  )
}

interface SearchFieldProps {
  value: string
  onChange: (value: string) => void
  className?: string
}

function SearchField({ value, onChange, className }: SearchFieldProps) {
  return (
    <label className={cn("flex items-center gap-1.5", className)}>
      <SearchIcon className="size-3.5 shrink-0 text-muted-foreground" />
      <input
        data-slot="search"
        type="search"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        placeholder="Search models"
        aria-label="Search models"
        className="h-8 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
      />
    </label>
  )
}

function PreviewPanel({
  className,
  children,
}: {
  className?: string
  children: ReactNode
}) {
  return (
    <div
      className={cn(
        "flex flex-col rounded-lg bg-popover p-1 text-popover-foreground shadow-md ring-1 ring-foreground/10",
        className
      )}
    >
      {children}
    </div>
  )
}

function PreviewLabel({ children }: { children: ReactNode }) {
  return (
    <div className="truncate px-2 py-1 text-muted-foreground">{children}</div>
  )
}

interface PreviewItemProps {
  item: LibraryItem
  checked: boolean
  showSource?: boolean
  onClick: () => void
  onPointerEnter?: () => void
}

function PreviewItem({
  item,
  checked,
  showSource,
  onClick,
  onPointerEnter,
}: PreviewItemProps) {
  return (
    <button
      type="button"
      title={item.model}
      onClick={onClick}
      onPointerEnter={onPointerEnter}
      className="flex items-center gap-1.5 rounded-md px-2 py-1 text-left outline-none hover:bg-accent focus-visible:bg-accent"
    >
      <span className="min-w-0 flex-1 truncate">{item.model}</span>
      {showSource && (
        <span className="max-w-32 shrink-0 truncate text-muted-foreground">
          {sourceLabel(item)}
        </span>
      )}
      <CheckIcon className={cn("size-3 shrink-0", !checked && "invisible")} />
    </button>
  )
}
