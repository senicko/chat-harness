import { Minimize2Icon } from "lucide-react"

import { Button } from "@/components/ui/button"
import type { PdfOutlineItem } from "@/integrations/pdf"
import { cn } from "@/lib/utils"

interface PdfOutlineCardProps {
  items: PdfOutlineItem[]
  /** Page of the entry to highlight. */
  activePage?: number
  onSelect: (pageNumber: number) => void
  onClose: () => void
  className?: string
}

/** Floating table of contents of a PDF. */
export function PdfOutlineCard({
  items,
  activePage,
  onSelect,
  onClose,
  className,
}: PdfOutlineCardProps) {
  return (
    <section
      aria-label="Contents"
      className={cn(
        "flex w-72 flex-col overflow-hidden rounded-xl border bg-glass text-popover-foreground shadow-lg",
        className
      )}
    >
      <div className="flex shrink-0 items-center justify-between border-b bg-background py-1.5 pr-2 pl-4">
        <h2 className="text-xs font-medium text-muted-foreground">Contents</h2>
        <Button
          variant="ghost"
          size="icon-xs"
          aria-label="Hide contents"
          title="Hide contents"
          onClick={onClose}
        >
          <Minimize2Icon />
        </Button>
      </div>
      <div className="min-h-0 overflow-y-auto px-2 pt-1">
        <OutlineList
          items={items}
          depth={0}
          current={currentRows(items, activePage)}
          onSelect={onSelect}
        />
      </div>
    </section>
  )
}

/** Where an entry on the active page sits in its run of consecutive active rows. */
interface CurrentRow {
  afterCurrent: boolean
  beforeCurrent: boolean
}

/** The entries on the active page, in reading order, with whether the rows around them are active too. */
function currentRows(items: PdfOutlineItem[], activePage?: number) {
  const rows: PdfOutlineItem[] = []

  const visit = (entries: PdfOutlineItem[]) => {
    for (const entry of entries) {
      rows.push(entry)
      visit(entry.items)
    }
  }

  visit(items)

  const isCurrent = (row?: PdfOutlineItem) =>
    row !== undefined &&
    activePage !== undefined &&
    row.pageNumber === activePage

  const current = new Map<PdfOutlineItem, CurrentRow>()

  rows.forEach((row, index) => {
    if (isCurrent(row)) {
      current.set(row, {
        afterCurrent: isCurrent(rows[index - 1]),
        beforeCurrent: isCurrent(rows[index + 1]),
      })
    }
  })

  return current
}

interface OutlineListProps {
  items: PdfOutlineItem[]
  depth: number
  current: Map<PdfOutlineItem, CurrentRow>
  onSelect: (pageNumber: number) => void
}

function OutlineList({ items, depth, current, onSelect }: OutlineListProps) {
  return (
    <ul className="flex flex-col">
      {items.map((item, index) => {
        const { pageNumber } = item
        const row = current.get(item)

        return (
          <li key={index}>
            <button
              type="button"
              disabled={pageNumber === undefined}
              aria-current={row ? "location" : undefined}
              onClick={() => {
                if (pageNumber !== undefined) {
                  onSelect(pageNumber)
                }
              }}
              style={{ paddingLeft: `${0.5 + depth * 0.875}rem` }}
              className={cn(
                "mt-0.5 flex w-full items-baseline gap-2 rounded-md py-1.5 pr-2 text-left text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/50 disabled:text-muted-foreground",
                row
                  ? "selected"
                  : "hover:bg-muted disabled:hover:bg-transparent",
                depth > 0 && "text-[13px]",
                row?.afterCurrent &&
                  "relative rounded-t-none before:absolute before:inset-x-0 before:bottom-full before:h-0.5 before:bg-inherit",
                row?.beforeCurrent && "rounded-b-none"
              )}
            >
              <span className="min-w-0 flex-1">{item.title}</span>
              {pageNumber !== undefined && (
                <span className="shrink-0 text-xs text-muted-foreground tabular-nums">
                  {pageNumber}
                </span>
              )}
            </button>
            {item.items.length > 0 && (
              <OutlineList
                items={item.items}
                depth={depth + 1}
                current={current}
                onSelect={onSelect}
              />
            )}
          </li>
        )
      })}
    </ul>
  )
}
