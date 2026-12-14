# Queuing follow-ups and interrupting replies

Run `pnpm db:migrate` before starting the updated API. Use one API process. The queue lives in Postgres, while cancellation signals belong to that process. Startup marks abandoned generations failed and leaves waiting prompts available to resume.

See the [design decisions](message-queue-plan.md) and [implementation map](message-queue-implementation.md) for the concurrency model and code paths.

## Following a batch

1. While A is generating, submit Q1 and Q2. Both appear in the transcript as queued user messages. A keeps its original input even if it makes another tool call.
2. Wait for A or click **Send now** under the stack. The click targets A by ID and includes the last observed queued ID. A late click cannot stop B.
3. [Postgres](../server/src/infrastructure/postgres/message_repository.rs) locks the chat row, stores A's outcome, admits all queued prompts and inserts one generating assistant B in a single transaction. New submissions use the same lock. A prompt accepted after B starts waits for the following turn.
4. The [coordinator](../server/src/application/generation_coordinator.rs) opens B's stream and closes A's stream. B sees completed rows preceding it. If interrupted, A's partial answer stays visible and is excluded from B's input. B starts with fresh tool state.
5. **Stop generating** interrupts A and pauses any waiting messages. Typing in the composer switches the button to **Send**. Clearing the draft restores **Stop generating**. On a generation failure, waiting messages also stay queued. **Send now** while idle or another submission starts the waiting batch. Reconnecting to SSE only reads events.

## API

Under `/api/v1/chats/{chatId}`, post `content` and an optional UUID `clientRequestId` to `/messages`. A 202 response contains the generating assistant or the queued user message. Reusing an ID in the same chat returns the stored user message with 200 or a 409 if the content changed.

Post to `/messages/{replyId}/stop` to stop only the observed reply and keep the queue paused. A repeated request or a stale ID returns 200 with action `stale`. The first accepted interruption determines whether to advance the queue.

Post `expectedReplyId` to `/messages/{queuedId}/send-now`. Supply the observed assistant ID for interruption or null to resume an idle queue. A 202 acknowledges the request. A 200 with action `stale` means the target has changed. Follow the actual outcome through `finished`, `interrupted` or `failed` and refresh history to discover the next reply.

## Adding a read-only tool

[TurnRunner](../server/src/application/turn_runner.rs) races a stop signal against provider startup, stream reads and the future returned by [Tool::execute](../server/src/domain/tool.rs). For a browsing tool, await the HTTP request and body directly inside that future. Dropping the future ends the local wait. A detached task or remote operation may continue independently. Use explicit cancellation and cleanup for work owned outside the future, such as a browser process.

Cancellation cannot undo a remote write. Before adding a tool with side effects, define how to determine whether the write happened, how to avoid duplicate writes and how to report an uncertain result. The current interruption path assumes read-only tools.

The [integration tests](../server/tests/tool_turn.rs) include a blocked lookup with a drop guard and a separate natural completion case.
