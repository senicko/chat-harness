import type { Ref } from "react"
import { ChevronDownIcon, ChevronUpIcon, XIcon } from "lucide-react"

import { SearchInput } from "@/components/search-input"
import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"

interface PdfSearchBarProps {
  query: string
  onQueryChange: (query: string) => void
  /** Number of matches in the document. */
  count: number
  /** Index of the shown match, undefined when there is none. */
  position?: number
  /** True while the matches of the typed query are not known yet. */
  pending: boolean
  /** Shows the next match, or the previous one for -1. */
  onStep: (delta: 1 | -1) => void
  onClose: () => void
  inputRef?: Ref<HTMLInputElement>
  className?: string
}

/** Floating field that finds text in a PDF and steps through the matches. */
export function PdfSearchBar({
  query,
  onQueryChange,
  count,
  position,
  pending,
  onStep,
  onClose,
  inputRef,
  className,
}: PdfSearchBarProps) {
  const status = pending
    ? "Searching"
    : !query.trim()
      ? ""
      : position === undefined
        ? "No results"
        : `${position + 1} / ${count}`

  return (
    <div
      role="search"
      aria-label="Find in document"
      className={cn(
        "flex w-80 items-center gap-0.5 rounded-xl border bg-glass p-1 text-popover-foreground shadow-lg",
        className
      )}
    >
      <SearchInput
        ref={inputRef}
        aria-label="Find in document"
        placeholder="Find in document"
        autoFocus
        value={query}
        onChange={(event) => onQueryChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault()

            if (count > 0) {
              onStep(event.shiftKey ? -1 : 1)
            }
          } else if (event.key === "Escape") {
            event.preventDefault()

            onClose()
          } else if (
            (event.metaKey || event.ctrlKey) &&
            event.key.toLowerCase() === "g" &&
            count > 0
          ) {
            event.preventDefault()

            onStep(event.shiftKey ? -1 : 1)
          } else if (
            (event.metaKey || event.ctrlKey) &&
            event.key.toLowerCase() === "f"
          ) {
            event.preventDefault()

            event.currentTarget.select()
          }
        }}
        className="min-w-0 flex-1"
        inputClassName="h-7 border-transparent bg-transparent shadow-none focus-visible:border-transparent focus-visible:ring-0 dark:bg-transparent"
      />
      <span
        aria-live="polite"
        className="shrink-0 px-1 text-xs whitespace-nowrap text-muted-foreground tabular-nums"
      >
        {status}
      </span>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Previous match"
        title="Previous match (⇧↩)"
        disabled={count === 0}
        onClick={() => onStep(-1)}
      >
        <ChevronUpIcon />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Next match"
        title="Next match (↩)"
        disabled={count === 0}
        onClick={() => onStep(1)}
      >
        <ChevronDownIcon />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="Close search"
        title="Close search (Esc)"
        onClick={onClose}
      >
        <XIcon />
      </Button>
    </div>
  )
}
