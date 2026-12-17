import {
  CircleAlertIcon,
  Clock3Icon,
  FileSearchIcon,
  NetworkIcon,
  WrenchIcon,
} from "lucide-react"

import { Spinner } from "@/components/ui/spinner"
import type { ToolActivity } from "@/features/chats/api"
import { ENTITY_LOOKUP_TOOL } from "@/features/chats/tool-details"
import { EntityGraph } from "@/features/entity-graph/entity-graph"
import { formatIdentifier } from "@/lib/format-text"
import { cn } from "@/lib/utils"
import type { TabId } from "@/store/use-reading-store"

import { useReadingLinks } from "./reading-links"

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

function toolTitle(status: ToolActivity["status"], label: string) {
  switch (status) {
    case "running":
      return `Using ${label}…`
    case "interrupted":
      return `Interrupted ${label}`
    case "failed":
      return `Failed to use ${label}`
    case "completed":
      return `Used ${label}`
  }
}

interface ToolActivityRowProps extends ToolActivity {
  /** The document pane tab that shows the graph of an entity lookup. */
  graphTabId: TabId
}

/**
 * Shows the operation status and the plain-text result approved for display, followed by a graph
 * of the facts an entity lookup found.
 */
export function ToolActivityRow({
  name,
  status,
  result,
  entityFacts,
  graphTabId,
}: ToolActivityRowProps) {
  const { openCitation, openGraph } = useReadingLinks()

  const failed = status === "failed"
  const title = toolTitle(status, formatIdentifier(name))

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
        <EntityGraph
          entityFacts={entityFacts}
          onOpenSource={openCitation}
          onExpand={() => openGraph(graphTabId)}
        />
      )}
    </div>
  )
}
