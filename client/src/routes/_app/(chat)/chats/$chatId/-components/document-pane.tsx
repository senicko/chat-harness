import { useId, useState, type KeyboardEvent } from "react"
import { FileTextIcon, NetworkIcon, XIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { attachmentLabel, type Attachment } from "@/features/attachments/api"
import type { ChatId } from "@/features/chats/api"
import { GraphView } from "@/features/entity-graph/graph-view"
import { PdfViewer } from "@/features/pdf/pdf-viewer"
import { DesktopFileError } from "@/integrations/desktop"
import { cn } from "@/lib/utils"
import {
  selectPageRequest,
  useReadingStore,
  type TabId,
} from "@/store/use-reading-store"

import { useDocumentFile } from "../-hooks/use-document-file"
import { useRememberReadingPosition } from "../-hooks/use-reading-position"
import type { PaneTab } from "../-utils/open-documents"
import { useReadingLinks } from "./reading-links"

interface DocumentPaneProps {
  chatId: ChatId
  tabs: PaneTab[]
  active: PaneTab
  onActivate: (id: TabId) => void
  onClose: (id: TabId) => void
  onRelink: (id: TabId) => void
  className?: string
}

const TAB_KEYS = new Set(["ArrowLeft", "ArrowRight", "Home", "End"])

/** Index of the tab a key moves to, wrapping around at both ends. */
function nextTabIndex(key: string, index: number, count: number) {
  switch (key) {
    case "ArrowLeft":
      return (index - 1 + count) % count
    case "ArrowRight":
      return (index + 1) % count
    case "Home":
      return 0
    default:
      return count - 1
  }
}

/**
 * Tabs of open documents and graphs above the active one. Arrow keys, Home and End move between
 * tabs. A tab stays loaded behind the others once shown, so switching back keeps its place.
 */
export function DocumentPane({
  chatId,
  tabs,
  active,
  onActivate,
  onClose,
  onRelink,
  className,
}: DocumentPaneProps) {
  const idPrefix = useId()
  const [shown, setShown] = useState<TabId[]>([active.id])
  const { openCitation } = useReadingLinks()

  if (!shown.includes(active.id)) {
    setShown([...shown, active.id])
  }

  const tabId = (id: TabId) => `${idPrefix}-tab-${id}`
  const panelId = `${idPrefix}-panel`

  const moveBetweenTabs = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!TAB_KEYS.has(event.key) || tabs.length === 0) {
      return
    }

    event.preventDefault()

    const index = tabs.findIndex((tab) => tab.id === active.id)
    const next = tabs[nextTabIndex(event.key, index, tabs.length)]

    onActivate(next.id)
    document.getElementById(tabId(next.id))?.focus()
  }

  return (
    <section
      aria-label="Documents"
      className={cn("flex min-h-0 min-w-0 flex-col", className)}
    >
      <div
        role="tablist"
        aria-label="Open documents"
        onKeyDown={moveBetweenTabs}
        // Its own compositing layer keeps the bottom border above the drawn
        // pages, whose layers WebKit may round a pixel into the bar.
        className="relative z-10 flex shrink-0 transform-gpu items-center gap-1 overflow-x-auto border-b bg-background p-2"
      >
        {tabs.map((tab) => (
          <DocumentTab
            key={tab.id}
            tab={tab}
            id={tabId(tab.id)}
            panelId={panelId}
            selected={tab.id === active.id}
            onSelect={() => onActivate(tab.id)}
            onClose={() => onClose(tab.id)}
          />
        ))}
      </div>
      <div
        role="tabpanel"
        id={panelId}
        aria-labelledby={tabId(active.id)}
        className="relative min-h-0 flex-1"
      >
        {tabs
          .filter((tab) => shown.includes(tab.id))
          .map((tab) => {
            const selected = tab.id === active.id

            return (
              <div
                key={tab.id}
                inert={!selected}
                className={cn(
                  "absolute inset-0 flex flex-col",
                  !selected && "invisible"
                )}
              >
                {tab.kind === "graph" ? (
                  <GraphView
                    entityFacts={tab.entityFacts}
                    onOpenSource={openCitation}
                    className="flex-1"
                  />
                ) : (
                  <OpenDocument
                    chatId={chatId}
                    attachment={tab.attachment}
                    selected={selected}
                    onRelink={() => onRelink(tab.id)}
                  />
                )}
              </div>
            )
          })}
      </div>
    </section>
  )
}

interface DocumentTabProps {
  tab: PaneTab
  id: string
  /** ID of the panel that shows the active document. */
  panelId: string
  selected: boolean
  onSelect: () => void
  onClose: () => void
}

function DocumentTab({
  tab,
  id,
  panelId,
  selected,
  onSelect,
  onClose,
}: DocumentTabProps) {
  const label =
    tab.kind === "graph" ? tab.title : attachmentLabel(tab.attachment)
  const Icon = tab.kind === "graph" ? NetworkIcon : FileTextIcon

  return (
    <div
      className={cn(
        "group flex max-w-52 min-w-0 shrink-0 items-center rounded-md text-[13px]",
        selected
          ? "selected"
          : "text-muted-foreground hover:bg-muted hover:text-foreground"
      )}
    >
      <button
        type="button"
        role="tab"
        id={id}
        aria-selected={selected}
        aria-controls={panelId}
        tabIndex={selected ? 0 : -1}
        title={tab.kind === "graph" ? tab.title : tab.attachment.name}
        onClick={onSelect}
        className="flex min-w-0 items-center gap-1.5 rounded-md py-1 pr-1 pl-2.5 outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
      >
        <Icon className="size-3.5 shrink-0" />
        <span className="truncate">{label}</span>
      </button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={`Close ${label}`}
        onClick={onClose}
        className={cn(
          "mr-1 opacity-0 group-hover:opacity-100 focus-visible:opacity-100",
          "hover:bg-foreground/10 dark:hover:bg-foreground/10",
          selected && "opacity-100"
        )}
      >
        <XIcon />
      </Button>
    </div>
  )
}

interface OpenDocumentProps {
  chatId: ChatId
  attachment: Attachment
  /** Whether its tab is the one shown. */
  selected: boolean
  onRelink: () => void
}

function OpenDocument({
  chatId,
  attachment,
  selected,
  onRelink,
}: OpenDocumentProps) {
  const pageRequest = useReadingStore(selectPageRequest(chatId, attachment.id))
  const pageRequestShown = useReadingStore((state) => state.pageRequestShown)
  const file = useDocumentFile(chatId, attachment)
  const rememberPosition = useRememberReadingPosition(chatId, attachment)

  const missing =
    !attachment.available ||
    (file.error instanceof DesktopFileError && file.error.code === "notFound")

  if (file.data) {
    return (
      <PdfViewer
        file={file.data}
        goTo={pageRequest}
        onGoToShown={() =>
          pageRequest && pageRequestShown(chatId, pageRequest.request)
        }
        active={selected}
        initialPosition={attachment.readingPosition ?? undefined}
        onPositionChange={rememberPosition}
        className="flex-1"
      />
    )
  }

  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-3 bg-muted p-6 text-center text-sm text-muted-foreground">
      {missing ? (
        <>
          <p>
            {attachment.name} was moved or deleted.
            <br />
            Choose where it is now to keep reading.
          </p>
          <Button variant="outline" size="sm" onClick={onRelink}>
            Relink
          </Button>
        </>
      ) : file.isError ? (
        <p role="alert">{file.error.message || "Could not read the file."}</p>
      ) : (
        <div className="flex items-center gap-2">
          <Spinner aria-hidden />
          Reading {attachment.name}
        </div>
      )}
    </div>
  )
}
