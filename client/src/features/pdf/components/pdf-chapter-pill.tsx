import { cn } from "@/lib/utils"

interface PdfChapterPillProps {
  title: string
  className?: string
}

/** Floating label with the title of the chapter being read. */
export function PdfChapterPill({ title, className }: PdfChapterPillProps) {
  return (
    <div
      role="status"
      title={title}
      className={cn(
        "truncate rounded-lg border bg-glass px-3 py-1 text-xs font-medium text-foreground shadow-sm",
        className
      )}
    >
      {title}
    </div>
  )
}
