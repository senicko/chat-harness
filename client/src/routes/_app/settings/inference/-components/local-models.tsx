import { useState } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  ChevronLeftIcon,
  ChevronRightIcon,
  DownloadIcon,
  SearchIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react"

import { ProgressRing } from "@/components/progress-ring"
import {
  Section,
  SectionContent,
  SectionDescription,
  SectionHeader,
  SectionItem,
  SectionItemDescription,
  SectionItemText,
  SectionItemTitle,
  SectionTitle,
} from "@/components/section"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { FieldError } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  cancelInstall,
  installModel,
  libraryOptions,
  modelLabel,
  uninstallModel,
  type LibraryItem,
} from "@/features/chats/inference"
import { formatBytes } from "@/lib/format-bytes"
import { paginate } from "@/lib/paginate"
import { cn } from "@/lib/utils"
import { wholePercent } from "@/lib/whole-percent"

const pageSize = 5

type Filter = "all" | "installed" | "available"

const filters: { value: Filter; label: string }[] = [
  { value: "all", label: "All models" },
  { value: "installed", label: "Installed" },
  { value: "available", label: "Not installed" },
]

/** Searchable, filterable and paged list of the models that run on this Mac. */
export function LocalModels({ models }: { models: LibraryItem[] }) {
  const client = useQueryClient()

  const [query, setQuery] = useState("")
  const [filter, setFilter] = useState<Filter>("all")
  const [page, setPage] = useState(1)
  const [removing, setRemoving] = useState<LibraryItem>()

  const uninstall = useMutation({
    mutationFn: uninstallModel,
    onSettled: () => client.invalidateQueries({ queryKey: ["chats"] }),
  })

  const search = query.trim().toLowerCase()

  const matches = models.filter(
    (item) =>
      (filter === "all" ||
        (item.status.state === "ready") === (filter === "installed")) &&
      modelLabel(item).toLowerCase().includes(search)
  )

  const shown = paginate(matches, page, pageSize)

  return (
    <Section>
      <SectionHeader>
        <SectionTitle>On this Mac</SectionTitle>
        <SectionDescription>
          Models download once and run locally with llama.cpp.
        </SectionDescription>
      </SectionHeader>
      <SectionContent>
        <div className="flex gap-2">
          <div className="relative flex-1">
            <SearchIcon className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input
              type="search"
              aria-label="Search models"
              placeholder="Search models"
              value={query}
              onChange={(event) => {
                setQuery(event.target.value)
                setPage(1)
              }}
              className="pl-7"
            />
          </div>
          <Select
            value={filter}
            onValueChange={(value: Filter | null) => {
              if (value) {
                setFilter(value)
                setPage(1)
              }
            }}
          >
            <SelectTrigger aria-label="Filter models" className="w-36">
              <SelectValue>
                {filters.find((item) => item.value === filter)?.label}
              </SelectValue>
            </SelectTrigger>
            <SelectContent align="end" alignItemWithTrigger={false}>
              {filters.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        {shown.items.length === 0 ? (
          <p className="text-sm text-muted-foreground">No models match.</p>
        ) : (
          shown.items.map((item) => (
            <LocalModel
              key={item.revision}
              item={item}
              onUninstall={() => setRemoving(item)}
            />
          ))
        )}
        {shown.pages > 1 &&
          Array.from({ length: pageSize - shown.items.length }, (_, index) => (
            <SectionItem key={index} aria-hidden className="invisible">
              <SectionItemText>
                <SectionItemTitle>&nbsp;</SectionItemTitle>
                <SectionItemDescription>&nbsp;</SectionItemDescription>
              </SectionItemText>
            </SectionItem>
          ))}
        {shown.pages > 1 && (
          <div className="flex items-center justify-between gap-3">
            <span className="text-xs text-muted-foreground">
              {shown.first}–{shown.last} of {matches.length}
            </span>
            <div className="flex gap-1">
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label="Previous page"
                disabled={shown.page === 1}
                onClick={() => setPage(shown.page - 1)}
              >
                <ChevronLeftIcon />
              </Button>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label="Next page"
                disabled={shown.page === shown.pages}
                onClick={() => setPage(shown.page + 1)}
              >
                <ChevronRightIcon />
              </Button>
            </div>
          </div>
        )}
        <FieldError>{uninstall.error?.message}</FieldError>
      </SectionContent>
      <AlertDialog
        open={!!removing}
        onOpenChange={(open) => {
          if (!open) {
            setRemoving(undefined)
          }
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              Uninstall {removing && modelLabel(removing)}?
            </AlertDialogTitle>
            <AlertDialogDescription>
              This frees {formatBytes(removing?.size ?? 0)} on this Mac. Chats
              that use it can’t reply until you install it again.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => {
                if (removing) {
                  uninstall.mutate(removing.model)
                }

                setRemoving(undefined)
              }}
            >
              Uninstall
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Section>
  )
}

function LocalModel({
  item,
  onUninstall,
}: {
  item: LibraryItem
  onUninstall: () => void
}) {
  const client = useQueryClient()

  const { status, model } = item

  const action = useMutation({
    mutationFn: (cancel: boolean) =>
      cancel ? cancelInstall(model) : installModel(model),
    onSettled: () =>
      client.invalidateQueries({ queryKey: libraryOptions.queryKey }),
  })

  const size = formatBytes(item.size ?? 0)

  const percent =
    status.state === "downloading"
      ? wholePercent(status.received, status.total)
      : 0

  const failure =
    status.state === "failed"
      ? "The model could not be downloaded or verified."
      : action.error?.message

  const description =
    status.state === "downloading" ? `Downloading ${percent}% of ${size}` : size

  return (
    <SectionItem>
      <SectionItemText>
        <SectionItemTitle>{modelLabel(item)}</SectionItemTitle>
        <SectionItemDescription className={cn(failure && "text-destructive")}>
          {failure ?? description}
        </SectionItemDescription>
      </SectionItemText>
      {status.state === "ready" ? (
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={"Uninstall " + model}
          title="Uninstall"
          onClick={onUninstall}
        >
          <Trash2Icon />
        </Button>
      ) : status.state === "downloading" ? (
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={"Cancel " + model}
          title="Cancel download"
          className="relative"
          disabled={action.isPending}
          onClick={() => action.mutate(true)}
        >
          <ProgressRing value={percent} aria-hidden className="size-6" />
          <XIcon className="absolute size-3" />
        </Button>
      ) : (
        <Button
          size="sm"
          variant="outline"
          aria-label={"Install " + model}
          disabled={action.isPending}
          onClick={() => action.mutate(false)}
        >
          <DownloadIcon />
          {status.state === "failed" ? "Retry" : "Install"}
        </Button>
      )}
    </SectionItem>
  )
}
