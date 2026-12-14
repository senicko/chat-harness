import { useRef, type KeyboardEvent } from "react"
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
  /** Blocks submitting. */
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
  busy = false,
  disabled = false,
  placeholder = "Ask anything",
  autoFocus,
  className,
}: PromptInputProps) {
  const textareaRef = useRef<HTMLTextAreaElement>(null)
  const canSubmit = !busy && !disabled && value.trim() !== ""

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
        "flex items-end gap-2 rounded-[1.75rem] border bg-background p-2 pl-5 shadow-sm transition-[color,box-shadow] focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50",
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
        className="max-h-52 min-h-9 resize-none rounded-none border-0 bg-transparent px-0 py-1.5 text-[15px]/[22px] shadow-none focus-visible:ring-0 md:py-1.5 md:text-[15px]/[22px] dark:bg-transparent"
      />
      <Button
        type="submit"
        size="icon-lg"
        aria-label="Send"
        variant={busy ? "ghost" : "default"}
        disabled={!canSubmit}
        className={cn(
          "rounded-full",
          busy && "text-foreground disabled:opacity-100"
        )}
      >
        {busy ? <Spinner aria-label="Generating" /> : <ArrowUpIcon />}
      </Button>
    </form>
  )
}
