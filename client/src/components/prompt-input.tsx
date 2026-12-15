import { useRef, type KeyboardEvent } from "react"
import { ArrowUpIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Textarea } from "@/components/ui/textarea"
import { cn } from "@/lib/utils"

interface PromptInputProps {
  value: string
  onValueChange: (value: string) => void
  onSubmit: () => void
  /** Shows a stop button while the draft is empty. */
  onStop?: () => void
  disabled?: boolean
  placeholder?: string
  autoFocus?: boolean
  className?: string
}

/** Pill shaped prompt field. Enter submits, Shift+Enter inserts a line break and the field keeps focus after submitting. */
export function PromptInput({
  value,
  onValueChange,
  onSubmit,
  onStop,
  disabled = false,
  placeholder = "Ask anything",
  autoFocus,
  className,
}: PromptInputProps) {
  const textareaRef = useRef<HTMLTextAreaElement>(null)

  const empty = value.trim() === ""
  const canSubmit = !disabled && !empty

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (
      event.key === "Enter" &&
      !event.shiftKey &&
      !event.nativeEvent.isComposing
    ) {
      event.preventDefault()

      event.currentTarget.form?.requestSubmit()
    }
  }

  return (
    <form
      aria-label="Send a message"
      onSubmit={(event) => {
        event.preventDefault()

        if (canSubmit) {
          onSubmit()

          textareaRef.current?.focus()
        }
      }}
      className={cn(
        "flex items-end gap-2 rounded-2xl border bg-background p-1.5 pl-4 shadow-sm transition-[color,box-shadow] focus-within:border-ring/60 focus-within:ring-2 focus-within:ring-ring/10",
        className
      )}
    >
      <Textarea
        ref={textareaRef}
        aria-label="Message"
        value={value}
        onChange={(event) => onValueChange(event.target.value)}
        onKeyDown={onKeyDown}
        placeholder={placeholder}
        autoFocus={autoFocus}
        rows={1}
        className="max-h-52 min-h-8 resize-none rounded-none border-0 bg-transparent px-0 py-1 text-[15px]/[22px] shadow-none focus-visible:ring-0 md:py-1 md:text-[15px]/[22px] dark:bg-transparent"
      />
      {onStop && empty ? (
        <Button
          key="stop"
          type="button"
          size="icon"
          aria-label="Stop generating"
          title="Stop generating"
          className="rounded-full bg-secondary text-foreground hover:bg-muted dark:bg-primary dark:text-background dark:hover:bg-primary/80"
          disabled={disabled}
          onClick={() => {
            onStop()

            textareaRef.current?.focus()
          }}
        >
          <span aria-hidden className="size-2.5 rounded-xs bg-current" />
        </Button>
      ) : (
        <Button
          key="send"
          type="submit"
          size="icon"
          aria-label="Send"
          className="mb-px rounded-full disabled:bg-transparent disabled:text-muted-foreground"
          disabled={!canSubmit}
        >
          <ArrowUpIcon />
        </Button>
      )}
    </form>
  )
}
