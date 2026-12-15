import {
  CircleAlertIcon,
  Clock3Icon,
  FileSearchIcon,
  NetworkIcon,
  WrenchIcon,
} from "lucide-react"

import { Spinner } from "@/components/ui/spinner"
import type { ToolActivity } from "@/features/chats/api"
import { formatIdentifier } from "@/lib/format-text"
import { cn } from "@/lib/utils"

import { ENTITY_LOOKUP_TOOL, parseEntityFacts } from "../-utils/entity-facts"
import { EntityGraph } from "./entity-graph"

const ICON_CLASS = "mt-0.5 size-3.5 shrink-0"

/** The icon of a tool, or of its status while it runs or after it failed. */
function ToolIcon({ name, status }: Pick<ToolActivity, "name" | "status">) {
  if (status === "running") {
    return <Spinner aria-hidden className={ICON_CLASS} />
  }

  if (status === "failed") {
    return <CircleAlertIcon aria-hidden className={ICON_CLASS} />
  }

  switch (name) {
    case "getTime":
      return <Clock3Icon aria-hidden className={ICON_CLASS} />
    case "searchDocuments":
      return <FileSearchIcon aria-hidden className={ICON_CLASS} />
    case ENTITY_LOOKUP_TOOL:
      return <NetworkIcon aria-hidden className={ICON_CLASS} />
    default:
      return <WrenchIcon aria-hidden className={ICON_CLASS} />
  }
}

interface ToolActivityRowProps extends ToolActivity {
  /** Receives citation links from tool results. */
  onAppLink?: (url: string) => void
}

/**
 * Shows the operation status and the plain-text result approved for display, followed by a graph
 * of the facts an entity lookup found.
 */
export function ToolActivityRow({
  name,
  status,
  result,
  details,
  onAppLink,
}: ToolActivityRowProps) {
  const label = formatIdentifier(name)
  const entityFacts =
    name === ENTITY_LOOKUP_TOOL && status === "completed"
      ? parseEntityFacts(details)
      : undefined

  const failed = status === "failed"
  const running = status === "running"

  const title = running
    ? `Using ${label}…`
    : status === "interrupted"
      ? `Interrupted ${label}`
      : failed
        ? `Failed to use ${label}`
        : `Used ${label}`

  return (
    <div>
      <div
        className={cn(
          "flex items-start gap-1.5 text-xs/[18px] text-muted-foreground",
          failed && "text-destructive"
        )}
      >
        <ToolIcon name={name} status={status} />
        <div className="min-w-0">
          {title}
          {result && (
            <p className="mt-0.5 wrap-anywhere whitespace-pre-wrap tabular-nums">
              {result}
            </p>
          )}
        </div>
      </div>
      {entityFacts && entityFacts.facts.length > 0 && (
        <EntityGraph data={entityFacts} onOpenSource={onAppLink} />
      )}
    </div>
  )
}
