# Engineering backlog

## Code restructuring

- [ ] Review the boundaries between chat lifecycle, model rounds and tool execution before adding more tools. Keep provider protocols in adapters and dependency wiring in main.
- [ ] Review duplication between the streamed timeline, stored parts and legacy content fields. Define a compatibility path for older conversations before removing any representation.
- [ ] Apply the same grouping, braces and hover documentation conventions to older code as it is refactored. Verify that refactoring preserves event replay, tool ordering and message history.
