import { CircleAlertIcon } from "lucide-react"

import { Markdown } from "@/components/markdown"
import { Button } from "@/components/ui/button"
import type { Message } from "@/features/chats/api"

import { graphTabId } from "../-utils/graph-tabs"
import { visibleParts } from "../-utils/reply-parts"
import { useReadingLinks } from "./reading-links"
import { ToolActivityRow } from "./tool-activity"
import { Thoughts } from "./thoughts"

interface MessageListProps {
  messages: Message[]
  /** A prompt that is being sent and has no message yet. */
  pendingPrompt?: string
  queue?: {
    id: string
    count: number
    disabled: boolean
    sendNow: () => void
  }
}

export function MessageList({
  messages,
  pendingPrompt,
  queue,
}: MessageListProps) {
  const generating = messages.some((message) => message.status === "generating")

  return (
    <ol
      role="log"
      aria-label="Messages"
      aria-busy={generating}
      className="mx-auto flex w-full max-w-3xl flex-col gap-8 px-4 pt-18 pb-6"
    >
      {messages.map((message) => (
        <li key={message.id}>
          {message.role === "user" ? (
            <UserMessage content={message.content} />
          ) : (
            <AssistantMessage message={message} />
          )}
          {queue?.id === message.id && (
            <div className="mt-1 flex items-center justify-end gap-1 text-xs text-muted-foreground">
              <span role="status">
                {queue.count === 1 ? "Queued" : `${queue.count} queued`}
                {!generating && " · Paused"}
              </span>
              <Button
                variant="ghost"
                size="xs"
                disabled={queue.disabled}
                onClick={queue.sendNow}
                className="text-foreground"
                title={
                  generating
                    ? "Interrupt this reply and send all queued messages"
                    : "Send all queued messages"
                }
              >
                Send now
              </Button>
            </div>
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
    <div className="ml-auto w-fit max-w-[85%] rounded-lg bg-muted px-4 py-2.5 text-[15px]/[22px] wrap-break-word whitespace-pre-wrap">
      {content}
    </div>
  )
}

/** Renders each reasoning segment, tool result and answer in generation order. */
function AssistantMessage({ message }: { message: Message }) {
  const { openCitation } = useReadingLinks()

  const generating = message.status === "generating"

  const parts = visibleParts(message)
  const last = parts.at(-1)
  const waiting =
    generating && (!last || (last.type === "tool" && last.status !== "running"))

  return (
    <div className="flex flex-col gap-2">
      {parts.map((part, index) => {
        switch (part.type) {
          case "reasoning": {
            return (
              <Thoughts
                key={index}
                reasoning={part.text}
                thinking={generating && part === last}
              />
            )
          }

          case "tool": {
            return (
              <ToolActivityRow
                key={index}
                {...part}
                graphTabId={graphTabId(message.id, part.id)}
              />
            )
          }

          case "text": {
            return (
              <Markdown
                key={index}
                markdown={part.text}
                onAppLink={openCitation}
              />
            )
          }
        }
      })}
      {waiting && <Thoughts reasoning="" thinking />}
      {message.status === "interrupted" && (
        <p className="text-sm text-muted-foreground">Interrupted</p>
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
