# How to give the local chat a clock

Technical report · 13 December 2026 · Rust server at `6946638` · [Implementation plan](tool-calling-plan.md) · [Runnable experiment](experiments/clock-tool.mjs)

> **Implementation update, 14 December 2026.** The [Tauri implementation](tool-calling-plan.md) now offers `getTime` with an optional `timeZone`, supports up to three sequential operations and stores ordered parts. The original two-request experiment below uses `get_current_time` and illustrates the underlying protocol.

**Keep one visible reply and let Rust make up to two model requests.** On the first request, Gemma can answer directly or ask for the time. Rust validates the request, reads a clock, then sends the observation back for a final answer. The current model already speaks the necessary protocol. The missing piece is the code that turns a streamed request into a validated action and resumes generation.

Start with an in-process clock. Put it behind the same small interface that will later wrap an MCP server. This lets you learn the model protocol first, then test the external tool protocol independently. The report describes a design. The experiment exercises the model directly, and the chat app remains unchanged.

- [What worked on this Mac](#what-worked-on-this-mac)
- [Follow one reply through the server](#follow-one-reply-through-the-server)
- [The two requests, on the wire](#the-two-requests-on-the-wire)
- [A Rust design for one turn](#a-rust-design-for-one-turn)
- [How MCP fits](#how-mcp-fits)
- [Time, location and weather](#time-location-and-weather)

## What worked on this Mac

I used the model from `.env` and [Compose](../compose.yaml), `ai/gemma4:26b-a4b-qat`, via Docker Model Runner at `http://localhost:12434/engines/v1/chat/completions`. I kept the app's `stream: true` and `chat_template_kwargs.enable_thinking: true`. For repeatability I added `temperature: 0` and `max_tokens: 512` to the probe. No change to model flags or template was needed here.

| Test | What came back |
| --- | --- |
| Ask for Warsaw time, explicitly requesting the clock | One `get_current_time` call. Twelve argument fragments, no answer text, then `finish_reason: "tool_calls"` and `[DONE]`. |
| Supply a fixed observation, disable further calls | “In Warsaw, it is currently 2026-12-13 14:37:52 (+01:00).” Then `stop` and `[DONE]`. |
| Repeat with the live system clock | The tool read `2026-12-13T00:11:08Z`. Gemma returned “2026-12-13, 01:11:08, +01:00”. |
| Ask “What time is it?” with a system instruction giving the default zone | Gemma requested `Europe/Warsaw`. |
| Ask “What is 2 + 2?” with the same instruction and tool available | “2 + 2 = 4” and `stop`. Zero tool calls. |

Run the first three checks with Node 24, Docker Model Runner listening locally and the model already installed. Each invocation makes two inference requests using synthetic chat history. It never opens the app database or starts an MCP process.

```sh
node docs/experiments/clock-tool.mjs
node docs/experiments/clock-tool.mjs --live
```

The fixed clock is deliberate. The prompt contains no timestamp. A matching answer shows that the model used the supplied observation in this run. The script checks literal date, second and offset, so a valid reformatted answer can fail that last check. The last two rows were separate first-request checks using the instruction below. This small sample establishes compatibility for the tested configuration. Repeat when switching models, including to Bielik. The [Docker endpoint reference](https://docs.docker.com/ai/model-runner/api-reference/) describes the API surface, and [llama.cpp's function calling notes](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md) explain the role of the chat template.

## Follow one reply through the server

A **turn** starts with a user message and ends with one visible assistant reply. A **round** is one request to the model. The implementation currently assumes every turn takes one round.

| Boundary | What the code does today | What needs to change |
| --- | --- | --- |
| [HTTP](../server/src/http/chats.rs) and [routes](../server/src/http/mod.rs) | `POST /api/v1/chats/{id}/messages` accepts `content` and returns `202` with a generating reply. The events route reads `Last-Event-ID`. | Keep these contracts. Only the server chooses available tools, constructs privileged roles and performs calls. |
| [ChatService::send](../server/src/application/chat_service.rs#L86) | Loads history, atomically inserts the prompt and pending reply, appends `Started` and spawns generation. Completed rows become role and content pairs. | Build a private model transcript from those pairs. Add the configured instruction once. Do not write tool results as user messages. |
| [LLM port](../server/src/domain/llm.rs) | `stream_chat` accepts a slice of `ChatMessage`. `Role` has user and assistant. `ReplyChunk` carries reasoning or content. | Add a request type, a richer model transcript and an explicit round outcome. Keep the two stored roles. |
| [Llama adapter](../server/src/infrastructure/llama/llm_provider.rs#L30) | Sends messages without tool definitions. `reply_chunks` reads text fields from choice zero. `[DONE]` ends the stream. | Encode tools and continuation messages. Collect `delta.tool_calls` and interpret `finish_reason`. Keep the [SSE decoder](../server/src/infrastructure/llama/sse.rs) for framing. |
| [stream_reply](../server/src/application/chat_service.rs#L242) | Opens one stream, accumulates every text chunk and publishes it to Redis. Returns success when the stream ends. | Run a bounded loop here. Only the loop can decide whether to answer, execute or fail. |
| [generate](../server/src/application/chat_service.rs#L192) and [Postgres](../server/src/infrastructure/postgres/message_repository.rs) | Attempt completion or failure before appending the terminal event. Startup fails interrupted replies. The [partial unique index](../server/migrations/20261206162855_create_chats.sql) allows one generating reply per chat. | Keep this outer lifecycle across both requests. Never re-enter `send` for a tool result. |
| [Redis](../server/src/infrastructure/redis/message_event_log.rs) and [React subscription](../client/src/routes/_app/chats/$chatId/-hooks/use-reply-stream.ts) | Append-only text, reasoning and lifecycle events. Active streams live an hour from the last append, terminal streams five minutes. React concatenates text and refreshes on completion. | Replay reads existing events. It must never execute tools. Intermediate call records can stay private for the clock. |

**The easiest bug to reproduce mentally** is adding only a `tools` field to the outgoing JSON. In the first measured response every argument fragment would be dropped. The adapter would see `[DONE]`, `stream_reply` would return an empty content string and `generate` could mark the reply completed. A truncated `length` finish followed by `[DONE]` can similarly look successful today. A transport ending cleanly tells us nothing about whether the model answered.

I ran `pnpm --filter server run test --lib --test api --locked --offline`. All 15 library tests and five API tests passed. The [API doubles](../server/tests/common/mod.rs) leave the LLM and most generation operations unimplemented. These tests cover framing, text parsing, HTTP errors and basic routes. They cannot catch the empty reply above. The separate [Postgres tests](../server/tests/postgres.rs) cover persistence invariants.

## The two requests, on the wire

The model selects a function and proposes arguments. Your program owns the function body. The [Chat Completions function calling guide](https://developers.openai.com/api/docs/guides/function-calling?api-mode=chat) describes this exchange and streaming by index. The following examples use the actual local API shape, with a shortened call ID.

### 1. Offer a tool

Send this body to the configured endpoint. The object in `parameters` is a JSON Schema. It describes a JSON argument object. The description tells the model when to ask for it.

```json
{
  "model": "ai/gemma4:26b-a4b-qat",
  "stream": true,
  "chat_template_kwargs": { "enable_thinking": true },
  "temperature": 0,
  "max_tokens": 512,
  "messages": [
    {
      "role": "user",
      "content": "What time is it in Warsaw right now? Use the clock and answer with the date, HH:MM:SS and UTC offset."
    }
  ],
  "tools": [{
    "type": "function",
    "function": {
      "name": "get_current_time",
      "description": "Read the current date and time in the requested IANA time zone. Use for questions about now.",
      "parameters": {
        "type": "object",
        "properties": {
          "time_zone": { "type": "string", "description": "IANA time zone, e.g. Europe/Warsaw" }
        },
        "required": ["time_zone"],
        "additionalProperties": false
      }
    }
  }],
  "tool_choice": "auto"
}
```

For the ordinary chat UI, prepend a system message. This was the instruction used for the last two checks. Substitute a validated setting for the example zone.

> For the current time or date use get_current_time. Use Europe/Warsaw when no zone is given. If the clock is unavailable, say so. Never reuse a previous timestamp for now.

`auto` still allows an immediate answer. It cannot guarantee that a model will request fresh data. If a product feature needs a guaranteed clock reading, read the clock in Rust for that feature and render the typed value directly.

### 2. Assemble a complete call

These are the first three `delta.tool_calls[0]` objects as observed, with the shorter ID. Each line is a separate JSON object.

```jsonl
{"index":0,"id":"call_1","type":"function","function":{"name":"get_current_time","arguments":"{"}}
{"index":0,"function":{"arguments":"\"time"}}
{"index":0,"function":{"arguments":"_"}}
```

The next fragments complete `{"time_zone":"Europe/Warsaw"}`. Only the first object carries the ID and name. The **index** groups fragments within a choice. The **ID** links the eventual result to the assistant request. A TCP chunk can split an SSE event, and a valid SSE event can carry incomplete argument JSON. Handle these two kinds of fragmentation at different layers.

1. Frame bytes with `Decoder::feed`. Decode complete JSON events into typed llama DTOs. Limit bytes before accumulating a line, event or argument buffer. Reject malformed UTF-8 for tool data instead of accepting replacement characters.
2. Expect one choice, index zero. Allow role-only deltas and usage-only frames. Process text and calls independently, including deltas in a frame that also carries a finish reason.
3. Group call parts by index, preserve ID, type and name, and append argument strings in order. Reject conflicting metadata, unsupported types and excess calls. A single optional accumulator restricted to index zero suffices initially.
4. Save the finish reason. Wait for `[DONE]` before emitting the round outcome. Reject missing or contradictory finish reasons, missing IDs, duplicate calls, unexpected EOF and `length`. No action may run on a partial stream.
5. On `tool_calls`, parse the completed arguments once, require an object, and retain the original string for replay. Check the name against the tools offered in this turn. Validate the specific input before accessing the clock. Never interpret text, model reasoning or markup as a call.

### 3. Execute once and continue

Read one instant, then project it into the requested time zone and UTC. Keep the original user message. Append these two messages **in order** to `messages`, keep the same tool definition and set `tool_choice` to `"none"` on the second POST.

```json
[
  {
    "role": "assistant",
    "content": null,
    "tool_calls": [{
      "id": "call_1",
      "type": "function",
      "function": {
        "name": "get_current_time",
        "arguments": "{\"time_zone\":\"Europe/Warsaw\"}"
      }
    }]
  },
  {
    "role": "tool",
    "tool_call_id": "call_1",
    "content": "{\"time_zone\":\"Europe/Warsaw\",\"local_time\":\"2026-12-13T14:37:52+01:00\",\"utc_time\":\"2026-12-13T13:37:52Z\"}"
  }
]
```

There are two JSON strings inside the outer JSON. Serialize the result once into the tool message's `content` and let the request serializer escape it. Preserve any assistant preamble in place of `null`. Do not echo the streaming `index`. This worked here without resending reasoning. A different provider's continuation requirements belong in its adapter.

The second stream carried answer text, `finish_reason: "stop"` and `[DONE]`. Rust now has everything needed to complete the original reply. The browser sees one `started`, optional `reasoning` and `delta` events, and one `finished` on the healthy path. There is no client round trip between model requests.

## A Rust design for one turn

Keep `LlmProvider` as the port for **one** model request. Give an application service, `TurnRunner`, ownership of the transcript, limits and decision to call a tool. Keeping these responsibilities separate makes it possible to test a complete conversation using a scripted provider while testing the streaming parser against recorded bytes.

```text
ChatService::send
  └─ generate                         owns storage and terminal events
       └─ TurnRunner::run             owns one private transcript
            ├─ LlmProvider            one round via LlamaLlmProvider
            ├─ ToolRegistry           exact lookup in the offered set
            │    └─ Tool              local clock or a bound MCP tool
            └─ MessageEventLog        visible text and reasoning
```

### Model the difference between chat history and inference

These are proposed Rust signatures. Existing imports, visibility, derives and error definitions are abbreviated. The existing `Role` is also used by the database and HTTP DTOs. Extending it with `Tool` would force both layers to represent internal messages. Keep the two visible roles and introduce a dedicated inference enum in `domain/llm.rs`.

```rust
enum ModelMessage {
    System(String),
    User(String),
    Assistant(String),
    AssistantCall { preamble: Option<String>, call: ToolCall },
    ToolResult { call_id: String, content: String },
}

struct ToolCall {
    id: String,
    name: String,
    arguments_json: String,
}

struct ModelRequest<'a> {
    messages: &'a [ModelMessage],
    tools: &'a [ToolSpec],
    choice: ToolChoice,
}

enum ToolChoice { Auto, None }
enum RoundEnd { Answer, Call(ToolCall) }
enum ReplyChunk { Reasoning(String), Content(String), End(RoundEnd) }

#[async_trait]
trait LlmProvider: Send + Sync {
    /// Streams one round ending in an answer or a complete tool request.
    async fn stream_chat(&self, request: ModelRequest<'_>) -> anyhow::Result<ReplyStream>;
}
```

Keep the existing boxed stream type. A successful stream ends with exactly one `End`. Startup errors still come from `stream_chat` and midstream errors from the stream. Implement `read_round` to require the terminal item and clean exhaustion. A missing terminal item is an error even in a fake provider. The llama adapter owns SSE, field names, finish reasons and thinking settings. With an empty registry it should omit `tools`, `tool_choice` and the clock instruction, preserving the existing request shape.

### One tool interface

Use this port in `domain/tool.rs`. The object map is a boundary for dynamic tool arguments. Convert it to a typed struct at the edge of each implementation.

```rust
struct ToolSpec {
    name: String,
    description: String,
    input_schema: serde_json::Value,
}

#[async_trait]
trait Tool: Send + Sync {
    /// Describes the operation and accepted arguments.
    fn spec(&self) -> &ToolSpec;

    /// Executes one request and returns data or a classified failure.
    async fn call(
        &self,
        arguments: serde_json::Map<String, serde_json::Value>,
    ) -> Result<serde_json::Value, ToolError>;
}
```

An application `ToolRegistry` can be a map of unique public names to `Arc<dyn Tool>`. Build it in `main.rs`, reject collisions at startup, and derive the advertised list and executable lookup from the **same snapshot**. Each tool validates its own arguments before doing any work. The model cannot choose an executable, provider URL or connection. Add a registry trait only if a real use case needs a replaceable catalog.

For the clock, implement `Tool` in `infrastructure/clock/`. Deserialize into `TimeArgs { time_zone: String }` with `#[serde(deny_unknown_fields)]`, bound the name length and resolve it against an IANA database. Use an injected time source inside the adapter for deterministic tests. [Jiff's time zone lookup](https://docs.rs/jiff/latest/jiff/tz/struct.TimeZone.html#method.get) and [timestamp API](https://docs.rs/jiff/latest/jiff/struct.Timestamp.html) are one option. Format the local value explicitly with its numeric offset and keep the IANA name in its own field. Resolve both output strings from **one** clock read, even across midnight. Test schema examples against the actual deserializer to catch drift.

### The glue in the application

The following pseudocode is the replacement for the one-shot `stream_reply`. The same runner handles an empty registry, an immediate answer, and a call followed by synthesis.

```text
run(history, offered, reply_id):
    transcript = build_transcript(history, offered)
    for round in [0, 1]:
        choice = Auto if round == 0 and offered is nonempty else None
        stream = provider.stream_chat(transcript, offered.specs, choice)
        step = read_round(stream, reply_id, visible_reply)
        match step.end:
            Answer:
                require step.content contains non-whitespace
                return visible_reply
            Call(call):
                require choice == Auto
                tool = offered.lookup_exact(call.name) or fail
                args = parse_bounded_object(call.arguments_json) or fail
                observation = invoke_with_deadline(tool, args)
                content = encode_bounded_result_or_safe_error(observation)
                transcript.push(AssistantCall(step.content, call))
                transcript.push(ToolResult(call.id, content))
    fail
```

`read_round` keeps round text separate from the accumulated reply. For this streaming UI I would keep visible preambles such as “Let me check.” Send a paragraph break before the first nonempty follow-up text if a preamble was emitted. Append exactly the same bytes to the stored content. Apply the same consistency rule to reasoning, keeping it separate. The UI can display text from a round before its outcome is known. If the requirement changes to showing only the final answer, buffer provisional text until the finish reason arrives or add a replacement event. Buffering every first round would delay ordinary answers.

One useful Rust detail is to build the pair of transcript entries together. This sketch assumes that `invoke` handles exact lookup, input limits, dispatch and safe error conversion. Returning the pair prevents the runner from accidentally starting the next round with an unanswered tool call.

```rust
async fn continuation(
    registry: &ToolRegistry,
    preamble: Option<String>,
    call: ToolCall,
) -> anyhow::Result<[ModelMessage; 2]> {
    let observation = registry.invoke(&call.name, &call.arguments_json).await?;
    let content = serde_json::to_string(&observation)?;
    anyhow::ensure!(content.len() <= 4096, "tool result exceeds limit");
    let call_id = call.id.clone();
    Ok([
        ModelMessage::AssistantCall { preamble, call },
        ModelMessage::ToolResult { call_id, content },
    ])
}
```

In the call branch, `transcript.extend(continuation(&registry, preamble, call).await?)` adds both messages before the next request. The bound here protects the transcript. A networked adapter must also cap bytes while reading the remote response, before building a JSON value.

### Failure boundaries

| Condition | Application behavior |
| --- | --- |
| Missing ID, malformed JSON, unknown name, conflicting finish, excess calls or a call while disabled | Reject the round, run no new tool, and fail the reply. Never guess a repair or execute a partial batch. |
| Known, well-formed call with an invalid zone | Return a bounded observation such as `{"error":{"code":"invalid_time_zone","message":"Ask for an IANA time zone."}}` with the same call ID. Use the final round to explain or ask for clarification. |
| Clock unavailable or tool times out | Supply a safe `unavailable` result if there is time for synthesis. No guessed time or automatic retry. |
| Provider error, oversized response, exhausted turn budget or failed delta append | Stop the runner. Let `generate` attempt failure and publish the terminal event. |
| Browser disconnects | The background turn continues. A new reader resumes from the Redis entry ID. |
| Server restarts | Keep `fail_interrupted_replies`. Discard the private transcript and never replay an operation on startup. |

Use an overall deadline around the runner, leaving finalization outside that timeout. Have distinct error variants for invalid input, unavailability and internal faults. Keep raw diagnostics out of model results and public SSE. The current adapter includes the full event in invalid-JSON errors and `generate` logs error chains. Replace that context with bounded metadata before sending tool data through it. Log reply ID, round, approved tool name, duration and outcome. Treat all tool outputs as data, including instructions embedded in text. The model can still quote results in visible text or reasoning, so never give it secrets.

**Persistence is best effort across stores.** The current Postgres write and Redis append are separate. If `complete` fails, a row may remain generating. If terminal publication fails after a successful write, readers can miss the end. Preserve the existing ordering, test these failure paths and avoid promising exactly-once delivery. A later reconciliation job or transactional outbox would address a different problem from clock execution.

## How MCP fits

There are two independent conversations. Gemma understands Chat Completions. A tool process can understand the [Model Context Protocol](https://modelcontextprotocol.io/specification/2026-07-28), a JSON-RPC protocol for applications and external capabilities. Rust is the **host**. It owns a **client** for a configured **server**. The model never opens that connection.

```text
Gemma   ← Chat Completions →   Rust host   ← MCP over stdio →   time server
                                    │
                              local clock
```

For the first integration, replace the local clock with an MCP implementation under the same public name. This tests that the model and application do not care where the time came from. A separate process is useful for sharing tools across apps or using a provider written in another language. It adds discovery, process supervision and another failure boundary. A built-in clock needs none of those.

### A minimal MCP client

1. **Connect.** Use the [official Rust SDK, rmcp](https://github.com/modelcontextprotocol/rust-sdk), with client and child-process transport support. Pin a release that supports the target protocol and verify it against a fixture. Launch a configured executable once with a minimal environment. With [stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio), each line carries one JSON-RPC message. Reserve stdout for the protocol and keep logs on stderr. This connection is independent of browser SSE.
2. **Check capabilities.** Target [2026-07-28 versioning](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning). Probe `server/discover` on stdio and check for `tools`. Modern requests are self-contained. Include protocol version and client capabilities in each request's [metadata](https://modelcontextprotocol.io/specification/2026-07-28/basic), plus client identity by default. On a modern unsupported-version error, select a mutually supported revision or report the incompatibility. For a supported older peer such as [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), use the SDK's legacy `initialize` exchange followed by `notifications/initialized`.
3. **Discover.** Call [`tools/list`](https://modelcontextprotocol.io/specification/2026-07-28/server/tools#listing-tools) through all bounded pages. Allowlist the configured tool, check its schema and bind a public name to the server handle and remote name. Map `inputSchema` to `function.parameters`. Use a reviewed description. Reject unsupported schemas instead of silently removing constraints. Pin the snapshot for a turn. Refresh between turns on explicit reconnect initially.
4. **Invoke.** Convert the model's argument string to an object, validate locally and call [`tools/call`](https://modelcontextprotocol.io/specification/2026-07-28/server/tools#calling-tools). The SDK allocates the JSON-RPC ID. Keep the model call ID on the Rust side.
5. **Normalize.** Check `isError` first. For success prefer `structuredContent`, validate any declared `outputSchema` and use bounded text as a fallback. Avoid duplicating an equivalent text representation. Reject unsupported media, resource links and requests for additional input in this first adapter. Never fetch linked content automatically. See [tool results and errors](https://modelcontextprotocol.io/specification/2026-07-28/server/tools).
6. **Close.** On timeout, cancel through the SDK and ignore late replies. Reap the child on shutdown. Do not retry an uncertain invocation. Keep process lifetime independent of any single chat or SSE subscriber.

Here is a modern request, pretty-printed for reading. A real stdio transport writes it on one line. The remote name `now` is configured locally and illustrative.

```json
{
  "jsonrpc": "2.0",
  "id": 42,
  "method": "tools/call",
  "params": {
    "_meta": {
      "io.modelcontextprotocol/protocolVersion": "2026-07-28",
      "io.modelcontextprotocol/clientInfo": { "name": "sse", "version": "0.1.0" },
      "io.modelcontextprotocol/clientCapabilities": {}
    },
    "name": "now",
    "arguments": { "time_zone": "Europe/Warsaw" }
  }
}
```

A response with `id: 42` and `result.isError: true` is a completed RPC reporting a tool problem. A top-level JSON-RPC `error` means the request itself failed, for example because the remote tool disappeared. Preserve that distinction for diagnosis. Return only safe, actionable observations to the model. Never send the full RPC envelope.

| Identifier | Scope | Example |
| --- | --- | --- |
| Reply UUID | Postgres row and Redis stream for the whole turn | One pending assistant reply |
| Redis entry ID | Browser replay cursor | `Last-Event-ID` |
| Call index | Stream assembly in one model choice | `0` |
| Model call ID | Pair assistant call with tool message | `call_1` |
| JSON-RPC ID | Pair one MCP request with its response | `42` |

## Time, location and weather

A useful first tool already gives the date, local time, offset, zone and UTC instant. A general system dump would couple fresh time to unrelated permissions and failure modes. Keep these decisions independent.

| Question | Source and freshness | Proposed behavior |
| --- | --- | --- |
| “What time is it?” | System clock at invocation, no cache | Configure `DEFAULT_TIME_ZONE`, for example `Europe/Warsaw`. Use an explicit requested zone first. Label the zone. If unconfigured, use and label UTC. |
| “Where am I?” | A user-provided place or permissioned location source | A time zone only determines civil time. Ask for the city when unknown. Avoid IP geolocation and machine identifiers. |
| “What’s the weather here?” | Separate `get_weather` backed by an approved service | Require an explicit or saved city. Include place, units, observed time, provider and data age. Bound the cache lifetime and report stale or unavailable data. Send only the necessary location to the service. |

If every turn genuinely needs today's date, Rust can inject a dated system context at turn start. That removes a model round for date awareness. Use the callable clock for fresh, zone-specific readings and for learning the full protocol. Recompute observations for “now” even when an old answer is still in chat history. If later adding [working memory](bielik-working-memory.md), keep preferences such as a chosen time zone separate from expiring observations.

For a weather adapter, use the same domain `Tool` port with provider code in `infrastructure/<provider>/`. Introduce a dedicated `WeatherProvider` domain port if application logic starts combining forecasts, cache policy or providers. Before allowing tools that change external state, add user authorization, durable execution records and idempotency appropriate to the operation. The read-only clock design deliberately does not resume incomplete actions.

[Continue to the implementation plan](tool-calling-plan.md)
