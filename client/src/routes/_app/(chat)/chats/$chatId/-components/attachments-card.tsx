import {
  EllipsisIcon,
  FileTextIcon,
  FolderOpenIcon,
  LinkIcon,
  Minimize2Icon,
  SparklesIcon,
  XIcon,
} from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip"
import {
  attachmentLabel,
  canEmbed,
  type Attachment,
  type AttachmentId,
} from "@/features/attachments/api"
import { cn } from "@/lib/utils"
import { formatWholePercent } from "@/lib/format-percent"

import { indexStatus, type IndexStatus } from "../-utils/index-status"

interface AttachmentsCardProps {
  attachments: Attachment[]
  activeId?: AttachmentId
  error: Error | null
  busy: boolean
  collapsed: boolean
  onCollapsedChange: (collapsed: boolean) => void
  onOpen: (id: AttachmentId) => void
  onRelink: (id: AttachmentId) => void
  onDetach: (id: AttachmentId) => void
  onEmbed: (id: AttachmentId) => void
  onReveal: (id: AttachmentId) => void
  className?: string
}

/** Floating list of the PDFs attached to a chat that collapses to a small linked button. */
export function AttachmentsCard({
  attachments,
  activeId,
  error,
  busy,
  collapsed,
  onCollapsedChange,
  onOpen,
  onRelink,
  onDetach,
  onEmbed,
  onReveal,
  className,
}: AttachmentsCardProps) {
  if (collapsed) {
    return (
      <Button
        variant="outline"
        size="sm"
        aria-label="Show attached documents"
        title="Show attached documents"
        onClick={() => onCollapsedChange(false)}
        className={cn(
          "bg-glass font-normal text-muted-foreground shadow-md hover:text-foreground dark:bg-glass",
          className
        )}
      >
        <LinkIcon />
        <span className="tabular-nums">{attachments.length}</span>
      </Button>
    )
  }

  return (
    <section
      aria-label="Attached documents"
      className={cn(
        "flex w-72 flex-col gap-1 rounded-xl border bg-glass p-2 text-popover-foreground shadow-lg",
        className
      )}
    >
      <div className="flex items-center justify-between pl-2">
        <h2 className="text-xs font-medium text-muted-foreground">Documents</h2>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label="Hide attached documents"
          title="Hide attached documents"
          onClick={() => onCollapsedChange(true)}
        >
          <Minimize2Icon />
        </Button>
      </div>
      {attachments.length > 0 && (
        <ul className="flex max-h-80 flex-col gap-1 overflow-y-auto">
          {attachments.map((attachment) => (
            <AttachmentRow
              key={attachment.id}
              attachment={attachment}
              active={attachment.id === activeId}
              busy={busy}
              onOpen={() => onOpen(attachment.id)}
              onRelink={() => onRelink(attachment.id)}
              onDetach={() => onDetach(attachment.id)}
              onEmbed={() => onEmbed(attachment.id)}
              onReveal={() => onReveal(attachment.id)}
            />
          ))}
        </ul>
      )}
      {error && (
        <p role="alert" className="px-2 pb-1 text-xs text-destructive">
          {error.message}
        </p>
      )}
    </section>
  )
}

interface AttachmentRowProps {
  attachment: Attachment
  active: boolean
  busy: boolean
  onOpen: () => void
  onRelink: () => void
  onDetach: () => void
  onEmbed: () => void
  onReveal: () => void
}

function AttachmentRow({
  attachment,
  active,
  busy,
  onOpen,
  onRelink,
  onDetach,
  onEmbed,
  onReveal,
}: AttachmentRowProps) {
  const { name, title, path, available, index } = attachment
  const label = attachmentLabel(attachment)
  const embedded = index.state === "ready"
  const status = indexStatus(index)

  return (
    <li
      className={cn(
        "group flex items-center gap-1 rounded-md pr-1",
        active ? "selected" : "hover:bg-muted"
      )}
    >
      {available ? (
        <Tooltip disabled={!title}>
          <TooltipTrigger
            render={
              <button
                type="button"
                onClick={onOpen}
                className="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
              />
            }
          >
            <FileTextIcon className="size-4 shrink-0 text-muted-foreground" />
            <span className="flex min-w-0 flex-col">
              <span className="truncate">{label}</span>
              {status && (
                <IndexStatusLine
                  {...status}
                  failed={status.failed && !index.searchable}
                />
              )}
            </span>
            {embedded && (
              <span
                role="img"
                aria-label="Embedded for search"
                title="Embedded for search"
                className="ml-auto shrink-0 text-muted-foreground"
              >
                <SparklesIcon className="size-3" />
              </span>
            )}
          </TooltipTrigger>
          <TooltipContent
            side="left"
            sideOffset={12}
            className="max-w-80 break-all"
          >
            {name}
          </TooltipContent>
        </Tooltip>
      ) : (
        <div
          title={`Not found at ${path}`}
          className="flex min-w-0 flex-1 items-center gap-2 px-2 py-1.5 text-sm text-muted-foreground"
        >
          <FileTextIcon className="size-4 shrink-0" />
          <span className="truncate">{label}</span>
          <span className="shrink-0 text-xs">Offline</span>
        </div>
      )}
      {!available && (
        <Button variant="outline" size="xs" disabled={busy} onClick={onRelink}>
          Relink
        </Button>
      )}
      <DropdownMenu>
        <DropdownMenuTrigger
          render={
            <Button
              variant="ghost"
              size="icon-xs"
              aria-label={`Actions for ${label}`}
              title="More"
              className="opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 data-popup-open:opacity-100"
            />
          }
        >
          <EllipsisIcon />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-auto">
          <DropdownMenuItem disabled={!available} onClick={onReveal}>
            <FolderOpenIcon />
            Open in Finder
          </DropdownMenuItem>
          {canEmbed(attachment) && (
            <DropdownMenuItem disabled={busy} onClick={onEmbed}>
              <SparklesIcon />
              Embed
            </DropdownMenuItem>
          )}
          <DropdownMenuItem disabled={busy} onClick={onDetach}>
            <XIcon />
            Detach
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </li>
  )
}

function IndexStatusLine({ label, progress, failed }: IndexStatus) {
  return (
    <span
      title={label}
      className={cn(
        "truncate text-xs text-muted-foreground tabular-nums",
        failed && "text-destructive"
      )}
    >
      {label}
      {progress && ` ${formatWholePercent(progress.done, progress.total)}`}
    </span>
  )
}
