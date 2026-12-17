import { ChevronLeftIcon, ChevronRightIcon } from "lucide-react"

import {
  SectionItem,
  SectionItemDescription,
  SectionItemText,
  SectionItemTitle,
} from "@/components/section"
import { Button } from "@/components/ui/button"
import type { LibraryItem } from "@/features/inference/api"
import type { paginate } from "@/lib/paginate"

interface LocalModelsPagerProps {
  shown: ReturnType<typeof paginate<LibraryItem>>
  /** The number of models across all pages. */
  total: number
  pageSize: number
  onPageChange: (page: number) => void
}

/**
 * Pads a short last page to the full page height and moves between pages. Renders nothing when
 * every model fits on one page.
 */
export function LocalModelsPager({
  shown,
  total,
  pageSize,
  onPageChange,
}: LocalModelsPagerProps) {
  if (shown.pages <= 1) {
    return null
  }

  return (
    <>
      {Array.from({ length: pageSize - shown.items.length }, (_, index) => (
        <SectionItem key={index} aria-hidden className="invisible">
          <SectionItemText>
            <SectionItemTitle>&nbsp;</SectionItemTitle>
            <SectionItemDescription>&nbsp;</SectionItemDescription>
          </SectionItemText>
        </SectionItem>
      ))}
      <div className="flex items-center justify-between gap-3">
        <span className="text-xs text-muted-foreground">
          {shown.first}–{shown.last} of {total}
        </span>
        <div className="flex gap-1">
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label="Previous page"
            disabled={shown.page === 1}
            onClick={() => onPageChange(shown.page - 1)}
          >
            <ChevronLeftIcon />
          </Button>
          <Button
            size="icon-sm"
            variant="ghost"
            aria-label="Next page"
            disabled={shown.page === shown.pages}
            onClick={() => onPageChange(shown.page + 1)}
          >
            <ChevronRightIcon />
          </Button>
        </div>
      </div>
    </>
  )
}
