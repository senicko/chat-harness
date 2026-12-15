# Queuing follow-ups and interrupting replies

The engine migrates SQLite automatically on startup. The database holds waiting prompts. Cancellation signals and replay events live in the engine process. Startup marks abandoned generations failed and leaves waiting prompts available to resume.

See the [design decisions](message-queue-plan.md) and [implementation map](message-queue-implementation.md) for the concurrency model and code paths.

## Following a batch

1. While A is generating, submit Q1 and Q2. Both appear in the transcript as queued user messages. A keeps its original input even if it makes another tool call.
2. Wait for A or click **Send now** under the stack. The click targets A by ID and includes the last observed queued ID. A late click cannot stop B.
3. [SQLite](../engine/src/infrastructure/persistence/sqlite/messages.rs) stores A's outcome, admits all queued prompts and inserts one generating assistant B in a single transaction. New submissions use the same connection. A prompt accepted after B starts waits for the following turn.
4. The [coordinator](../engine/src/application/chat/generation_coordinator.rs) opens B's stream and closes A's stream. B sees completed rows preceding it. If interrupted, A's partial answer stays visible and is excluded from B's input. B starts with fresh tool state.
5. **Stop generating** interrupts A and pauses any waiting messages. Typing in the composer switches the button to **Send**. Clearing the draft restores **Stop generating**. On a generation failure, waiting messages also stay queued. **Send now** while idle or another submission starts the waiting batch. Resubscribing only reads events.

## IPC commands

Each [command](../engine/src/transport/ipc/protocol.rs) below takes a `chatId`.

- `sendMessage` takes `content`, `clientRequestId` and the model `revision`. It returns the generating assistant or the queued prompt. Reusing the request ID returns the stored prompt. Changing the content on retry yields a conflict.
- `stopReply` takes the observed `replyId` and pauses the queue. A repeated request or a stale ID returns `stale`. The first accepted interruption determines whether to advance the queue.
- `sendNow` takes `queuedId`, `revision` and `expectedReplyId`. Supply the observed assistant ID for interruption or null to resume an idle queue. A stale response means the target changed.
- `subscribe` takes a `replyId`, a `subscriptionId` and an optional `after` cursor. On a terminal event, refresh history to discover the next reply.

## Adding a read-only tool

[TurnRunner](../engine/src/application/chat/turn_runner.rs) races a stop signal against provider startup, stream reads and the future returned by [Tool::execute](../engine/src/domain/chat/tool.rs). For a browsing tool, await the HTTP request and body directly inside that future. Dropping the future ends the local wait. A detached task or remote operation may continue independently. Use explicit cancellation and cleanup for work owned outside the future, such as a browser process.

Cancellation cannot undo a remote write. Before adding a tool with side effects, define how to determine whether the write happened, how to avoid duplicate writes and how to report an uncertain result. The current interruption path assumes read-only tools.

The [integration tests](../engine/tests/tool_turn.rs) include a blocked lookup with a drop guard and a separate natural completion case.
