import { CircleAlertIcon } from "lucide-react"

import { Markdown } from "@/components/markdown"
import type { Message } from "@/features/chats/api"

import { visibleParts } from "../-utils/reply-parts"
import { ToolActivityRow } from "./tool-activity"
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
      className="mx-auto flex w-full max-w-3xl flex-col gap-8 px-4 pt-18 pb-40"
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
    <div className="ml-auto w-fit max-w-[85%] rounded-3xl bg-muted px-4 py-2.5 text-[15px]/[22px] wrap-break-word whitespace-pre-wrap">
      {content}
    </div>
  )
}

/** Renders each reasoning segment, tool result and answer in generation order. */
function AssistantMessage({ message }: { message: Message }) {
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
            return <ToolActivityRow key={index} {...part} />
          }
          case "text": {
            return <Markdown key={index} markdown={part.text} />
          }
        }
      })}
      {waiting && <Thoughts reasoning="" thinking />}
      {message.status === "failed" && (
        <p className="flex items-center gap-2 text-sm text-destructive">
          <CircleAlertIcon className="size-4" />
          The reply could not be generated.
        </p>
      )}
    </div>
  )
}
