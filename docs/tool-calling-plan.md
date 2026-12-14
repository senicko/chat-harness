# A clock in the Tauri chat

Approved design · 14 December 2026 · [Implementation handoff](tool-calling-handoff.md) · [Earlier model experiment](tool-calling.md)

One send produces one assistant reply. Gemma discovers `getTime` from its function definition. A successful call inserts **Used get time** between the actual reasoning segments. The same order must survive reconnection and loading a completed conversation.

## Responsibilities

| Owner | Change | Proof |
| --- | --- | --- |
| Implementation agent | Define the tool and model ports. Encode definitions, parse streamed calls and continue with correlated results. | Fragmented SSE fixtures and outgoing request tests |
| Implementation agent | Build a bounded sequential turn runner, a registry and an injectable local clock. Wire in main. | Fake clock and provider tests, ordinary answers and failure paths |
| Coordinator | Keep chat lifecycle in ChatService. Accumulate ordered parts, persist them with the answer and publish tool events through Redis and axum. | Repository round trip, SSE replay and legacy messages |
| Coordinator | Render ordered reasoning, tool status and Markdown in the shared React client. | Live and reloaded Tauri conversation |
| Coordinator | Review the combined changes and check the full system. | Workspace checks, actual local model and desktop smoke test |

## Contracts

1. **Discovery** uses an immutable registry. Each approved operation supplies a public name, description and JSON input schema. Only offered names can execute. A future MCP adapter can implement this port. Keep MCP transport, weather and side effects out of the clock release.
2. **Inference** uses one provider stream per round. Wait for a complete validated call and a clean stream end before dispatch. Preserve the assistant request and matching tool response in the turn's private transcript. Bound rounds, input, result size and execution time. The only configured tool is read-only.
3. **Presentation** uses an ordered list of parts. Coalesce adjacent text of the same kind. A tool event carries an ID, a name, a status and an optional public result. Update the same row on completion or failure. Keep the existing content and reasoning fields for compatibility and use them as a fallback for older messages. Never expose the private protocol transcript.
4. **Lifecycle** keeps a single pending database row and one event stream. A reconnect only reads events. Complete storage before sending the terminal event. Keep the existing interrupted-reply recovery. Apply the additive JSONB migration before running the new server.

## Adding another tool

Implement [Tool](../server/src/domain/tool.rs) in an infrastructure adapter. Supply its public definition and validate inputs inside the adapter. Inject its dependencies and register it in [main.rs](../server/src/main.rs). The [runner](../server/src/application/turn_runner.rs) uses the same registry for discovery and dispatch. The UI derives a label from the name and uses a wrench for unrecognized tools.

The clock accepts `{}` or an IANA zone such as `{"timeZone":"Asia/Tokyo"}`. Set `DEFAULT_TIME_ZONE` in the root environment for unqualified questions. The local default is `Europe/Warsaw`. One read returns `localTime`, `utcTime` and `timeZone`. A tool may opt into showing a plain-text result via `ToolOutput.display`. The client shows the clock reading under the activity row between reasoning sections. The model separately receives `ToolOutput.observation`. Model-generated text or reasoning may repeat the observation, so only return data appropriate for the user.

The first release accepts one call per model response and up to three calls per turn. The runner caps input and output at 4 KiB each, tool execution at five seconds and a whole turn at 180 seconds. After a tool error or the call limit it requests a final answer with tools disabled. Add a scripted success and failure test for each new operation. Roles and raw protocol envelopes stay internal. Write operations will need their own authorization and recovery policy.

## Acceptance

- Ask for the current time without naming the tool. Check one successful row, a fresh time in the configured zone and the response after tool execution. Ask for a different zone and verify daylight saving rules.
- With reasoning on both sides, render separate collapsible sections with the tool row in between. With no reasoning in a round, omit the empty section once the round finishes.
- An ordinary prompt produces no tool row. A failed operation must never say “Used”. Corrupt or incomplete calls cannot execute.
- Check stored history after reopening and replay with Last-Event-ID. Run pnpm test, lint, typecheck and the client build. Verify the app through Tauri against the local Gemma endpoint.
