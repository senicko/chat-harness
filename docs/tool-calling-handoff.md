# Original implementation handoff

The original clock work is complete. See the [clock design](tool-calling-plan.md) for the approved behavior and the [engine layout](../AGENTS.md#engine-architecture) for the current boundaries.

- [Model requests](../engine/src/domain/inference/llm.rs) and [tool definitions](../engine/src/domain/chat/tool.rs) live in the domain. The [Chat Completions adapter](../engine/src/infrastructure/inference/chat_completions/) parses provider responses.
- [TurnRunner](../engine/src/application/chat/turn_runner.rs) owns the bounded tool loop. [ReplyWriter](../engine/src/application/chat/reply_writer.rs) records public activity. Keep raw tool calls and observations private to the turn.
- The [clock](../engine/src/tools/clock.rs) uses an injectable instant and the system time zone. Register new tools in [main.rs](../engine/src/main.rs).
- Run `pnpm test` to check the scripted rounds, persistence and interruption cases. The [experiment](experiments/clock-tool.mjs) exercises Docker Model Runner separately.
