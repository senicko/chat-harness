import { useState } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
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
import { Button } from "@/components/ui/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { invalidateChanged } from "@/features/chats/changes"
import {
  installModel,
  pauseModel,
  uninstallModel,
  type LibraryItem,
} from "@/features/inference/api"
import { formatBytes } from "@/lib/format-bytes"
import { formatWholePercent, wholePercent } from "@/lib/format-percent"
import { cn } from "@/lib/utils"

import {
  MODELS_PER_PAGE,
  useModelFilter,
  type ModelFilter,
} from "../-hooks/use-model-filter"
import { ContextSize } from "./context-size"
import { LocalModelsPager } from "./local-models-pager"
import { UninstallModelDialog } from "./uninstall-model-dialog"

const DOWNLOAD_METHODS = {
  start: "installModel",
  pause: "pauseModel",
  cancel: "uninstallModel",
} as const

const DOWNLOAD_ACTIONS = {
  start: installModel,
  pause: pauseModel,
  cancel: uninstallModel,
} as const

const filters: { value: ModelFilter; label: string }[] = [
  { value: "all", label: "All models" },
  { value: "downloaded", label: "Downloaded" },
  { value: "missing", label: "Not downloaded" },
]

/** Searchable, filterable and paged list of the models that run on this Mac. */
export function LocalModels({ models }: { models: LibraryItem[] }) {
  const [removing, setRemoving] = useState<LibraryItem>()
  const { query, setQuery, filter, setFilter, setPage, matches, shown } =
    useModelFilter(models)

  return (
    <Section>
      <SectionHeader>
        <SectionTitle>Local models</SectionTitle>
        <SectionDescription>
          Models download once and run on this Mac with llama.cpp.
        </SectionDescription>
      </SectionHeader>
      <SectionContent>
        <div className="flex gap-2">
          <SearchInput
            aria-label="Search models"
            placeholder="Search models"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            className="flex-1"
          />
          <Select
            value={filter}
            onValueChange={(value: ModelFilter | null) => {
              if (value) {
                setFilter(value)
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
        <LocalModelsPager
          shown={shown}
          total={matches.length}
          pageSize={MODELS_PER_PAGE}
          onPageChange={setPage}
        />
        <UninstallModelDialog
          removing={removing}
          onClose={() => setRemoving(undefined)}
        />
        <ContextSize />
      </SectionContent>
    </Section>
  )
}

function downloadDescription(status: LibraryItem["status"], size: string) {
  if (status.state === "downloading") {
    return `Downloading ${formatWholePercent(status.received, status.total)} of ${size}`
  }

  if (status.state === "paused") {
    return `Paused at ${formatWholePercent(status.received, status.total)} of ${size}`
  }

  return size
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
    mutationFn: (action: keyof typeof DOWNLOAD_ACTIONS) =>
      DOWNLOAD_ACTIONS[action](model),
    onSettled: (_data, _error, action) =>
      invalidateChanged(client, DOWNLOAD_METHODS[action]),
  })

  const size = formatBytes(item.size ?? 0)

  const transferring =
    status.state === "downloading" || status.state === "paused"

  const percent = transferring ? wholePercent(status.received, status.total) : 0

  const failure = download.error?.message

  const description = downloadDescription(status, size)

  return (
    <SectionItem>
      <SectionItemText>
        <SectionItemTitle>{item.model}</SectionItemTitle>
        <SectionItemDescription className={cn(failure && "text-destructive")}>
          {failure ?? description}
        </SectionItemDescription>
      </SectionItemText>
      {status.state === "ready" ? (
        <Button
          size="icon-sm"
          variant="ghost"
          aria-label={"Delete " + model}
          title="Delete"
          onClick={onUninstall}
        >
          <Trash2Icon />
        </Button>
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
