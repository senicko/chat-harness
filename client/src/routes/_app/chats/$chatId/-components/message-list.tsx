import { CircleAlertIcon } from "lucide-react"

import { Markdown } from "@/components/markdown"
import type { Message } from "@/features/chats/api"

import { Thoughts } from "./thoughts"

interface MessageListProps {
  messages: Message[]
  /** A prompt that is being sent and has no message yet. */
  pendingPrompt?: string
}

export function MessageList({ messages, pendingPrompt }: MessageListProps) {
  const generating = messages.some((message) => message.status === "generating")

  return (
    <ol
      role="log"
      aria-label="Messages"
      aria-busy={generating}
      className="mx-auto flex w-full max-w-3xl flex-col gap-8 px-4 pt-6 pb-16"
    >
      {messages.map((message) => (
        <li key={message.id}>
          {message.role === "user" ? (
            <UserMessage content={message.content} />
          ) : (
            <AssistantMessage message={message} />
          )}
        </li>
      ))}
      {pendingPrompt !== undefined && (
        <li>
          <UserMessage content={pendingPrompt} />
        </li>
      )}
    </ol>
  )
}

function UserMessage({ content }: { content: string }) {
  return (
    <div className="ml-auto w-fit max-w-[85%] rounded-3xl bg-muted px-4 py-2.5 wrap-break-word whitespace-pre-wrap">
      {content}
    </div>
  )
}

function AssistantMessage({ message }: { message: Message }) {
  const generating = message.status === "generating"
  const thinking = generating && message.content === ""

  return (
    <div className="flex flex-col gap-2">
      {(thinking || message.reasoning !== "") && (
        <Thoughts reasoning={message.reasoning} thinking={thinking} />
      )}
      {message.content !== "" && <Markdown markdown={message.content} />}
      {generating && !thinking && (
        <span
          aria-hidden
          className="size-3 animate-pulse rounded-full bg-foreground"
        />
      )}
      {message.status === "failed" && (
        <p className="flex items-center gap-2 text-sm text-destructive">
          <CircleAlertIcon className="size-4" />
          The reply could not be generated.
        </p>
      )}
    </div>
  )
}
