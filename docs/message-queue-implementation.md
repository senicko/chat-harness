# Message queue implementation map

This map follows the [queue design](message-queue-plan.md) through the storage, application and UI code. The [queue guide](message-queue.md) describes the HTTP commands.

## Follow one batch through the system

Suppose A is generating, Q1 and Q2 arrive, the user clicks **Send now**, then Q3 arrives after B is created.

| Message in database order | Before click | After handoff | Input to B |
| --- | --- | --- | --- |
| Original user prompt | completed | completed | Yes |
| Assistant A | generating | interrupted | No |
| User Q1 | queued | completed | Yes |
| User Q2 | queued | completed | Yes |
| Assistant B | absent | generating | No |
| User Q3 | absent | queued | No |

If A finished naturally, its completed text also goes into B. If Q3 arrived before the handoff acquired the chat lock, it would join Q1 and Q2. **The transaction that creates B sets the boundary.** Neither the click time nor the first token of B determines the batch.

## Storage boundary

The [domain port](../server/src/domain/chat.rs) exposes three operations. The [Postgres adapter](../server/src/infrastructure/postgres/message_repository.rs) locks one chat row with `SELECT … FOR UPDATE` and uses the same transaction for all reads and writes in each operation.

| Operation | Decision |
| --- | --- |
| `submit` | Deduplicate the client request ID. Store a new prompt as queued. Return it if busy, otherwise admit the batch and create a reply. |
| `send_now` | Validate that the observed queued row and active reply still match. Return the target ID for interruption, start an idle queue or report a stale command. |
| `finish_and_advance` | Store the active reply’s parts, projections and final status. Depending on the outcome below, claim all waiting prompts and create one successor in the same transaction. |

The [migration](../server/migrations/20261214000200_queue_messages.sql) backfills positions in UUID order. New positions are allocated within the chat lock. A completed user row has been admitted to a turn. A queued row is visible but has yet to enter model input.

## Cancellation and handoff

[ChatService](../server/src/application/chat_service.rs) delegates generation to [GenerationCoordinator](../server/src/application/generation_coordinator.rs). The coordinator registers a signal before a candidate reply becomes visible. A reservation releases unused registrations. The signal is keyed by both chat and reply ID.

[TurnRunner](../server/src/application/turn_runner.rs) races stop notifications against provider startup, stream reads and the current tool future. [ReplyWriter](../server/src/application/reply_writer.rs) retains partial parts. The coordinator closes pending tool activities, stores the result, initializes any successor stream, then publishes the previous terminal event.

| Outcome | Stored status | Terminal event | Start waiting batch |
| --- | --- | --- | --- |
| Natural completion | completed | finished | Yes |
| Stop generating | interrupted | interrupted | No |
| Send now | interrupted | interrupted | Yes |
| Failure | failed | failed | No |

Postgres and [Redis](../server/src/infrastructure/redis/message_event_log.rs) commit separately. If a reader sees the next reply before its stream exists, the client retries attachment. If it misses a terminal event, polling during generation reconciles the transcript. A server restart fails abandoned replies and preserves waiting prompts. The process-local signal registry assumes a single API instance.

## Client

- [Conversation](../client/src/routes/_app/chats/$chatId/route.tsx) selects the generating assistant anywhere in history and follows its ID with [useReplyStream](../client/src/routes/_app/chats/$chatId/-hooks/use-reply-stream.ts).
- [PromptInput](../client/src/components/prompt-input.tsx) shows a non-submit stop button for an empty or whitespace-only draft when a stop callback is available. Enter only submits nonempty text.
- [useSendMessage](../client/src/routes/_app/chats/$chatId/-hooks/use-send-message.ts) sends each prompt with a stable request ID. [messageQueue](../client/src/routes/_app/chats/$chatId/-utils/message-queue.ts) suppresses the pending bubble once that ID appears in history.
- [MessageList](../client/src/routes/_app/chats/$chatId/-components/message-list.tsx) places a shared action below the last queued bubble. [useReplyAction](../client/src/routes/_app/chats/$chatId/-hooks/use-reply-action.ts) captures the target IDs for Stop and Send now, then refreshes history and the chat list.

## Regression checks

Run `pnpm test` with local Postgres available. The [repository tests](../server/tests/postgres.rs) cover races and restart recovery. [Runner tests](../server/tests/turn_runner.rs) stall model startup and stream reads. [Integration tests](../server/tests/tool_turn.rs) cover the paused queue, stale interruption, a blocked tool and natural completion. [Client tests](../client/tests/message-queue.test.mjs) cover stream selection and queue state.

For a manual check, start a long reply, type and clear a draft, then queue two messages. Click **Stop generating** and reload. The interrupted reply and both waiting messages should remain visible. Click **Send now** and confirm one new answer starts.
