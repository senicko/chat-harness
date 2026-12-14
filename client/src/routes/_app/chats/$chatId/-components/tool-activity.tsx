import { CircleAlertIcon, Clock3Icon, WrenchIcon } from "lucide-react"

import { Spinner } from "@/components/ui/spinner"
import type { ToolActivity } from "@/features/chats/api"
import { cn } from "@/lib/utils"

/** Shows the operation status and the plain-text result approved for display. */
export function ToolActivityRow({ name, status, result }: ToolActivity) {
  const label = name
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/[_-]/g, " ")
    .toLowerCase()

  const failed = status === "failed"
  const running = status === "running"

  const Icon = running
    ? Spinner
    : failed
      ? CircleAlertIcon
      : name === "getTime"
        ? Clock3Icon
        : WrenchIcon

  const title = running
    ? `Using ${label}…`
    : status === "interrupted"
      ? `Interrupted ${label}`
      : failed
        ? `Failed to use ${label}`
        : `Used ${label}`

  return (
    <div
      role="status"
      className={cn(
        "flex items-start gap-1.5 text-xs/[18px] text-muted-foreground",
        failed && "text-destructive"
      )}
    >
      <Icon aria-hidden className="mt-0.5 size-3.5 shrink-0" />
      <div className="min-w-0">
        {title}
        {result && (
          <p className="mt-0.5 wrap-anywhere whitespace-pre-wrap tabular-nums">
            {result}
          </p>
        )}
      </div>
    </div>
  )
}
