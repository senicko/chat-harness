import type { KeyboardEvent } from "react"
import { ArrowUpIcon } from "lucide-react"

import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { Textarea } from "@/components/ui/textarea"
import { cn } from "@/lib/utils"

interface PromptInputProps {
  value: string
  onValueChange: (value: string) => void
  onSubmit: () => void
  /** Blocks submitting and shows a spinner in place of the send button icon. */
  busy?: boolean
  placeholder?: string
  autoFocus?: boolean
  className?: string
}

/** Pill shaped prompt field. Enter submits and Shift+Enter inserts a line break. */
export function PromptInput({
  value,
  onValueChange,
  onSubmit,
  busy = false,
  placeholder = "Ask anything",
  autoFocus,
  className,
}: PromptInputProps) {
  const canSubmit = !busy && value.trim() !== ""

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
        }
      }}
      className={cn(
        "flex items-end gap-2 rounded-[1.75rem] border bg-background p-2 pl-5 shadow-sm transition-[color,box-shadow] focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50",
        className
      )}
    >
      <Textarea
        aria-label="Message"
        value={value}
        onChange={(event) => onValueChange(event.target.value)}
        onKeyDown={onKeyDown}
        placeholder={placeholder}
        autoFocus={autoFocus}
        rows={1}
        className="max-h-52 min-h-9 resize-none rounded-none border-0 bg-transparent px-0 py-1.5 shadow-none focus-visible:ring-0 md:py-2"
      />
      <Button
        type="submit"
        size="icon-lg"
        aria-label="Send"
        disabled={!canSubmit}
        className="rounded-full"
      >
        {busy ? <Spinner aria-label="Generating" /> : <ArrowUpIcon />}
      </Button>
    </form>
  )
}
