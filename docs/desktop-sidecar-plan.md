# Desktop sidecar and per-chat inference

The desktop build offers local installation, inference endpoints and the default for new chats in **Settings** (⌘,). The picker below the prompt lists only installed models and configured endpoints. See [running from source](../README.md#running-from-source) for the current commands.

The packaged macOS app starts one Rust sidecar for all its windows. Chats, queued prompts and settings live on the Mac. Each chat can use a different inference endpoint and model. Opening the app and reading history work offline, even when the selected provider is unavailable.

The engine communicates with Tauri over private pipes. It needs no certificate or local network service.

## What the user sees

1. On first launch, **Set up models** opens Settings. Install a local model or use **Add endpoint** for **Docker Model Runner** or **Custom Chat Completions**. Enter the full inference URL and model ID, and optionally supply a key. **Test and add** verifies a sample reply without sending any conversation history.
2. The DMR preset fills in `http://localhost:12434/engines/v1/chat/completions` and the project's current model, `ai/gemma4:26b-a4b-qat`. A custom endpoint might be `https://inference.example.org/v1/chat/completions`. Preserve the path the user entered. The URL points to the model API, never to the chat server.
3. Keep the selection with the draft until the first send. Create the chat with a copy of the selection before submitting its first prompt. Changing the default later leaves existing chats alone.
4. In an existing chat, show the saved destination and model. Allow edits while idle. Before switching destinations, show the new host and explain that the next send includes completed conversation history. Include any paused queued messages in that warning. Selecting a model sends no chat data and starts no work.
5. If the provider is unavailable, show the failure and a way to edit settings. Preserve the transcript and waiting prompts. Never silently retry on another provider.

For local inference the Rust sidecar starts the bundled `llama-server` in router mode at launch and stops it on exit. It listens on a Unix socket in the app data directory, downloads models from Hugging Face into that directory, loads a model on its first request and serves chat completions and embeddings. Prompts stay out of process arguments and temporary files.

## Engine boundaries

```text
React → Tauri commands and channels → engine --transport stdio <data-directory>
                                        └── transport/ipc
                                             ├── ChatService → GenerationCoordinator → TurnRunner
                                             └── InferenceService → local CLI or remote provider
```

[main.rs](../engine/src/main.rs) wires the application services and their adapters. Tauri supplies the app data directory. The engine holds a file lock for its lifetime and recovers interrupted replies before reporting readiness.

| Module | Responsibility |
| --- | --- |
| [Domain](../engine/src/domain/) | Chat types, repository contracts, model providers, tools and the reply event log |
| [Application](../engine/src/application/) | Chat lifecycle, [queue rules](message-queue-plan.md), inference selection, generation and tool execution |
| [Transport](../engine/src/transport/) | IPC requests, subscriptions, response types and errors |
| [Persistence](../engine/src/infrastructure/persistence/sqlite/) | SQLite connections, transactions, row conversion and model profiles |
| [Inference](../engine/src/infrastructure/inference/) | CLI, catalog, Chat Completions and Keychain |
| [Events](../engine/src/infrastructure/events/) | In-memory replay shared by all windows |
| [Tools](../engine/src/tools/) | Implementations of the tool port |

To add another transport, create a sibling of `transport/ipc/` and call the same application services. Protocol framing and error mapping belong to each transport. A second database can implement the repository traits in its own persistence module. Neither change requires generic SQL in the application.

## Sidecar protocol and lifetime

Bundle the engine with Tauri [externalBin](https://v2.tauri.app/develop/sidecar/). Have the desktop scripts build and stage the executable for the target triple before dev and packaging. Launch it only from Rust in `client/src-tauri/src/sidecar.rs`. Give the webview typed commands and [channels](https://v2.tauri.app/develop/calling-rust/#channels). Keep process spawning, paths and raw pipe access private to Rust.

Use UTF-8 JSON, one object per line. Reserve stdout for protocol messages and direct tracing to stderr with sensitive fields redacted. Start with a versioned ready message after migrations and recovery. Reject a version mismatch or startup timeout with an actionable error.

### Example subscription with shortened IDs

```jsonl
{"type":"ready","version":1}
{"type":"request","id":"r1","method":"subscribe","params":{"chatId":"c1","replyId":"m1","subscriptionId":"s1","after":null}}
{"type":"result","id":"r1","value":{}}
{"type":"event","subscriptionId":"s1","entryId":"1","event":"started","data":{}}
{"type":"event","subscriptionId":"s1","entryId":"2","event":"delta","data":{"text":"Hello"}}
{"type":"event","subscriptionId":"s1","entryId":"3","event":"finished","data":{}}
```

### Request and stream rules

- Expose `listChats`, `createChat`, `listMessages`, `sendMessage`, `stopReply` and `sendNow`. Add `subscribe`, `unsubscribe` and desktop settings operations. Return a result or a typed error with the request ID. Keep the durable `clientRequestId` for prompt deduplication separate from the pipe request ID.
- Use one reader and one serialized writer per process. Dispatch requests concurrently so a long stream cannot block Stop. Bound frame sizes and queues. Reject oversized requests explicitly and close lagging subscriptions with a recoverable error. Never drop deltas silently.
- Acknowledge a subscription before delivering events. Forward the existing started, reasoning, delta, tool and terminal events in order. Preserve opaque entry IDs. Resume after the last applied entry, or replay from the beginning with a fresh accumulator. On expiry or sidecar restart, refetch saved history.
- Unsubscribing or closing a window releases only its subscriptions. Only an explicit Stop or Send now interrupts a running turn during normal use. On app quit, request shutdown, wait briefly and reap the child. Exit on parent pipe EOF as well.
- On unexpected exit, reject pending calls, close channels and offer restart. Ensure one sidecar owns the store before running `fail_interrupted_replies`. Keep waiting messages paused. Refresh all windows after recovery. Never blindly replay a mutation with an unknown outcome.

## Desktop persistence

The SQLite adapter implements `ChatRepository`, `MessageRepository` and `InferenceStore`. SQLx embeds the [workspace migrations](../migrations/) and runs them before readiness. Append new migrations without editing applied files. The single connection serializes queue transactions. Unique indexes enforce one active reply per chat and deduplicate requests.

Implement `MessageEventLog` in `infrastructure/events/memory.rs` with ordered entries per reply, replay after a cursor and live notification. Test the handoff from replay to live delivery with concurrent appends. Expire terminal logs and bound memory. SQLite remains authoritative for saved history. A crash can lose uncommitted deltas, and recovery marks unfinished replies failed.

## Selecting inference for a turn

Resolve the model at the start of each turn.

1. Store the desktop selection and a revision with the chat. Persist the new-chat default separately. Use `getInference` and `chooseModel` with an optional chat ID. Manage the library with `listModels`, `installModel`, `uninstallModel`, `setModelAvailable`, `addEndpoint` and `hideModel`. The makeDefault flag on a new endpoint updates the default in the same transaction. Return only non-secret fields and whether a key is configured.
2. Check the expected revision on settings edits, new submissions and Send now in the same transaction that reads the chat's queue state. Reject edits while generating. On a stale selection, refresh the window and preserve the draft. Resolve duplicate prompt IDs before treating a retry as new work.
3. Pass the chat ID into `TurnRunner::run`. Resolve the selection there once through `LlmProviderResolver`, within the existing deadline and cancellation boundary. Use that provider for every round of the reply. Keep the tool registry shared. A resolution failure follows the existing failed-turn path and pauses the queue.

Keep DMR's llama-specific thinking options in its adapter. For custom Chat Completions, share compatible request encoding and stream parsing, omit llama-specific fields and test tool calls and finish reasons. Add a dedicated adapter for a different protocol. Do not promise compatibility based on the URL alone.

### Endpoint and credential handling

Allow HTTP for loopback inference and require verified HTTPS for remote endpoints. Reject embedded credentials, query strings and fragments. Disable redirects. Store keys in macOS Keychain through a domain port. Bind a key to its destination, clear the key selection when the destination changes and keep old references valid for chats that still use them. Never put keys in SQLite, URLs, query caches, logs or command-line arguments.

Private pipes remove the desktop chat listener. They do not isolate an external DMR listener or provide macOS App Sandbox enforcement. Remote inference still sends model input to the chosen host.

## React integration

[ChatApi](../client/src/features/chats/api.ts) defines requests and reply subscriptions. The [desktop adapter](../client/src/features/chats/desktop-api.ts) forwards them through the [Tauri bridge](../client/src/integrations/sidecar/). Route hooks reconstruct the timeline, invalidate queries and handle queue controls.

[Inference queries](../client/src/features/inference/queries.ts) key selections by chat ID. New chats use the draft selection. Once a chat is created, a failed first send restores its draft in that chat. Settings and saved model changes propagate to other windows.

## Verification

Run the [workspace and bridge checks](../README.md#checks). The [IPC tests](../engine/tests/desktop.rs) launch the engine over real pipes and exercise per-chat endpoints, model changes, replay and restart recovery. The [repository tests](../engine/tests/sqlite.rs) cover queue transactions. The [tool tests](../engine/tests/tool_turn.rs) cover ordering, cancellation and natural completion.
