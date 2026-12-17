import { useState, type ReactNode } from "react"

import { FloatingToolbar } from "@/components/floating-toolbar"

interface PdfToolbarProps {
  className?: string
  children: ReactNode
}

/** Floating bar for the view controls of a PDF. */
export function PdfToolbar({ className, children }: PdfToolbarProps) {
  return (
    <FloatingToolbar label="Document view" className={className}>
      {children}
    </FloatingToolbar>
  )
}

interface PageFieldProps {
  page: number
  pageCount: number
  onGoToPage: (pageNumber: number) => void
}

/** The page being read, which takes a page number to go to. */
export function PageField({ page, pageCount, onGoToPage }: PageFieldProps) {
  const [draft, setDraft] = useState<string>()

  return (
    <span className="flex shrink-0 items-center gap-1 pr-2 pl-1 text-xs whitespace-nowrap text-muted-foreground tabular-nums">
      <input
        aria-label={`Page, of ${pageCount}`}
        title="Go to page"
        inputMode="numeric"
        enterKeyHint="go"
        value={draft ?? String(page)}
        onFocus={(event) => {
          setDraft(String(page))

          event.currentTarget.select()
        }}
        onChange={(event) => setDraft(event.target.value.replace(/\D/g, ""))}
        onBlur={() => setDraft(undefined)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            const target = Number(draft)

            if (target >= 1) {
              onGoToPage(Math.min(target, pageCount))
            }

            event.currentTarget.blur()
          } else if (event.key === "Escape") {
            event.currentTarget.blur()
          }
        }}
        style={{ width: `${String(pageCount).length + 1.5}ch` }}
        className="h-6 rounded-md bg-transparent text-center text-foreground outline-none hover:bg-muted focus:bg-background focus:ring-2 focus:ring-ring/50"
      />
      / {pageCount}
    </span>
  )
}
