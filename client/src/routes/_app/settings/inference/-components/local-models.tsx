import { useState } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  ChevronLeftIcon,
  ChevronRightIcon,
  DownloadIcon,
  PauseIcon,
  PlayIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react"

import { ProgressRing } from "@/components/progress-ring"
import { SearchInput } from "@/components/search-input"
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { invalidateChanged } from "@/features/chats/changes"
import {
  installModel,
  pauseModel,
  setModelAvailable,
  uninstallModel,
  type LibraryItem,
} from "@/features/inference/api"
import { modelLabel } from "@/features/inference/models"
import { formatBytes } from "@/lib/format-bytes"
import { formatWholePercent, wholePercent } from "@/lib/format-percent"
import { paginate } from "@/lib/paginate"
import { cn } from "@/lib/utils"

import { ContextSize } from "./context-size"

const pageSize = 5

const DOWNLOAD_METHODS = {
  start: "installModel",
  pause: "pauseModel",
  cancel: "uninstallModel",
} as const

type Filter = "all" | "downloaded" | "missing"

const filters: { value: Filter; label: string }[] = [
  { value: "all", label: "All models" },
  { value: "downloaded", label: "Downloaded" },
  { value: "missing", label: "Not downloaded" },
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
    onSettled: () => invalidateChanged(client, "uninstallModel"),
  })

  const search = query.trim().toLowerCase()

  const matches = models.filter(
    (item) =>
      (filter === "all" ||
        (item.status.state === "ready") === (filter === "downloaded")) &&
      modelLabel(item).toLowerCase().includes(search)
  )

  const shown = paginate(matches, page, pageSize)

  return (
    <Section>
      <SectionHeader>
        <SectionTitle>On this Mac</SectionTitle>
        <SectionDescription>
          Models download once and run locally with llama.cpp. Switch on the
          ones the model picker should offer.
        </SectionDescription>
      </SectionHeader>
      <SectionContent>
        <ContextSize />
        <div className="flex gap-2">
          <SearchInput
            aria-label="Search models"
            placeholder="Search models"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value)
              setPage(1)
            }}
            className="flex-1"
          />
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
              Delete {removing && modelLabel(removing)}?
            </AlertDialogTitle>
            <AlertDialogDescription>
              This frees {formatBytes(removing?.size ?? 0)} on this Mac. Chats
              that use it can’t reply until you download it again.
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
              Delete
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

  const download = useMutation({
    mutationFn: (action: "start" | "pause" | "cancel") =>
      action === "start"
        ? installModel(model)
        : action === "pause"
          ? pauseModel(model)
          : uninstallModel(model),
    onSettled: (_data, _error, action) =>
      invalidateChanged(client, DOWNLOAD_METHODS[action]),
  })

  const offer = useMutation({
    mutationFn: (available: boolean) =>
      setModelAvailable(item.revision, available),
    onSettled: () => invalidateChanged(client, "setModelAvailable"),
  })

  const size = formatBytes(item.size ?? 0)

  const transferring =
    status.state === "downloading" || status.state === "paused"

  const percent = transferring ? wholePercent(status.received, status.total) : 0

  const failure = download.error?.message ?? offer.error?.message

  const description =
    status.state === "downloading"
      ? `Downloading ${formatWholePercent(status.received, status.total)} of ${size}`
      : status.state === "paused"
        ? `Paused at ${formatWholePercent(status.received, status.total)} of ${size}`
        : size

  return (
    <SectionItem>
      <SectionItemText>
        <SectionItemTitle>{modelLabel(item)}</SectionItemTitle>
        <SectionItemDescription className={cn(failure && "text-destructive")}>
          {failure ?? description}
        </SectionItemDescription>
      </SectionItemText>
      {status.state === "ready" ? (
        <>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={"Delete " + model}
            title="Delete"
            onClick={onUninstall}
          >
            <Trash2Icon />
          </Button>
          <Switch
            aria-label={"Offer " + model + " in the model picker"}
            title="Offer in the model picker"
            checked={item.available}
            disabled={offer.isPending}
            onCheckedChange={(available) => offer.mutate(available)}
          />
        </>
      ) : transferring ? (
        <div className="flex items-center gap-2">
          <ProgressRing
            value={percent}
            aria-label={"Download progress of " + model}
            className={cn(status.state === "paused" && "opacity-50")}
          />
          {status.state === "paused" ? (
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={"Resume downloading " + model}
              title="Resume download"
              disabled={download.isPending}
              onClick={() => download.mutate("start")}
            >
              <PlayIcon />
            </Button>
          ) : (
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={"Pause downloading " + model}
              title="Pause download"
              disabled={download.isPending}
              onClick={() => download.mutate("pause")}
            >
              <PauseIcon />
            </Button>
          )}
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label={"Cancel downloading " + model}
            title="Cancel download"
            disabled={download.isPending}
            onClick={() => download.mutate("cancel")}
          >
            <XIcon />
          </Button>
        </div>
      ) : (
        <Button
          size="sm"
          variant="outline"
          aria-label={"Download " + model}
          disabled={download.isPending}
          onClick={() => download.mutate("start")}
        >
          <DownloadIcon />
          Download
        </Button>
      )}
    </SectionItem>
  )
}
