# AGENTS.md

## Repository layout

This is a pnpm workspace with two packages.

| Path | Package |
| --- | --- |
| `engine/` | Rust chat engine with private IPC |
| `client/` | Tauri desktop app built with React, Vite, TanStack Router and shadcn/ui |

Use `pnpm dev` for Tauri development and `pnpm build` for the packaged app. Both stage the Rust engine, llama.cpp `llama-server` and the sqlite-vector extension as sidecar binaries, with their licenses. Root scripts `pnpm test`, `pnpm lint`, `pnpm typecheck` and `pnpm format` run across the workspace.

## Dependencies

- Always use the newest stable release when adding or updating a dependency. Check the registry, update the lockfile and verify the resolved version. Report any compatibility blocker.
- Run `pnpm licenses:generate` after adding, removing or updating a dependency so `LICENSE.txt` lists the third party licenses the app ships.

## Configuration

Desktop settings live in the app data directory and credentials in macOS Keychain. SQLite migrations live in the workspace-level `migrations/` directory and run automatically on startup.

## Engine architecture

The engine follows onion architecture (ports and adapters). Paths below are relative to `engine/`.

| Layer | Path | Responsibility |
| --- | --- | --- |
| Domain | `src/domain/` | Core types and port traits, grouped by feature. `domain/chat/` holds chats, messages, reply events and the tool port. `domain/inference/` holds model selection and the language model port. `domain/knowledge/` holds attached documents, the lexical graph of document chunks, the subject graph of extracted entities and facts, and index progress |
| Application | `src/application/` | Use cases in the same feature folders as the domain. `application/chat/` runs chats, the reply queue and tool turns. `application/inference/` selects models. `application/knowledge/` attaches, chunks, embeds and extracts documents and runs hybrid document search |
| Transport | `src/transport/ipc/` | Private JSON lines, with response types in `transport/wire.rs` |
| Persistence | `src/infrastructure/persistence/sqlite/` | SQLx repositories for chats, messages, model profiles, attached documents and both knowledge graphs, with FTS5 keyword search and sqlite-vector similarity search |
| Files | `src/infrastructure/files/` | Local document hashing, availability checks and PDF text extraction |
| Inference | `src/infrastructure/inference/` | `llama-server` for local model downloads, chat and embeddings, Chat Completions and Responses API adapters for external endpoints, and credentials |
| Events | `src/infrastructure/events/` | In-memory reply replay log |
| Tools | `src/tools/` | Implementations of the domain tool port. A tool may hide itself or add system prompt instructions per chat |

Rules:

- `domain/` and `application/` share the same feature folders. A folder's `mod.rs` holds the feature's core types or service, and its other files hold the rest.
- Every external service (database, cache, LLM, HTTP API, etc.) MUST be accessed through a trait defined in `src/domain/`, with its implementation grouped by responsibility under `src/infrastructure/`.
- Dependencies point inward. `domain` MUST NOT import from any other layer. `application` depends only on `domain`. Transport, infrastructure and tools MUST NOT depend on each other.
- Application code depends on port traits, never on concrete adapters. Wiring of concrete types happens in `src/main.rs`. Additional transports should call the same application services.

## Client architecture

Paths below are relative to `client/src/`.

| Path            | Responsibility                                                                                       |
| --------------- | ---------------------------------------------------------------------------------------------------- |
| `components/`   | shadcn/ui primitives in `components/ui/` and generic building blocks such as `prompt-input.tsx`       |
| `features/`     | Engine API clients and queries such as `features/chats/`, and self-contained UI features such as `features/pdf/` |
| `hooks/`        | Feature agnostic hooks                                                                               |
| `integrations/` | Third party services. Each one gets an interface and an implementation of it                         |
| `lib/`          | Small feature agnostic utilities such as `cn`                                    |
| `routes/`       | TanStack Router file routes                                                                          |
| `store/`        | zustand stores for client state that no single feature owns                                          |

Rules:

- A route that needs its own components, hooks or utilities keeps them next to it in `-components/`, `-hooks/` and `-utils/`. The `-` prefix makes TanStack Router ignore them. Code that a single route uses stays there. Move it up to `features/`, `hooks/` or `components/` only once several parts of the app share it. A self-contained UI feature is the exception and always lives in `features/`.
- A self-contained UI feature such as the PDF reader or the entity graph gets its own folder, `features/<name>/`. Its entry components sit at the folder root and its internals in `components/`, `hooks/`, `utils/` and, when it needs one, `store/`. Other code renders an entry component and supplies its data through props. A feature does not import from `routes/` or from the app level `store/`.
- Put feature-agnostic formatting and display calculations in `client/src/lib/`, even when they have only one caller. Components and hooks call these utilities for unit conversion, display percentages, and text formatting. Keep feature-specific display rules with their feature.
- Routes are folders with a `route.tsx`. Pathless layouts start with `_`, for example `routes/_app/` holds the sidebar layout.
- `src/routeTree.gen.ts` is generated by the router plugin. Do not edit it by hand.
- zustand stores live in `features/<name>/store/` when one feature owns the state and in `store/` otherwise, one store per file, even when a single route uses them. A store exports its hook and its selectors, and exposes named actions that each perform one complete state transition.
- Engine state goes through TanStack Query. Query keys and `queryOptions` live with the feature. Use `queryClient.query` for imperative reads. Set `staleTime: "static"` on route loader calls that should reuse cached data and fetch only when the cache is empty.
- Add shadcn components with `pnpm dlx shadcn@latest add <name>` from `client/`. The project uses the Base UI flavor, so compose with the `render` prop instead of `asChild`.
- Use the theme tokens (`bg-muted`, `text-muted-foreground`, `var(--foreground)`) instead of raw colors. The palette is shadcn stone and the app follows the system light or dark mode through `prefers-color-scheme`, so use `dark:` variants or tokens instead of a `.dark` class.
- The React Compiler memoizes components and hooks. Do not add `useMemo` or `useCallback` unless a stable identity is required, for example a callback ref.

## Code style

- Separate logical blocks with one blank line, even when a block is a single statement. Consecutive variable declarations that describe or compute the same thing can stay together. A declaration and an immediately following `if` that checks it can also stay together.
- Consecutive React hooks with simple arguments can share a block. This includes empty argument lists, values, short option objects, and calls such as `useQuery(messagesQueryOptions(chatId))`. Give hooks with multiline configuration or callback bodies their own blocks.
- Inside a function or callback, give setup, guards, state updates, side effects, and returns their own blocks when they perform distinct operations.
- Always use curly braces for control flow, including single-line conditions and loop bodies.

## Code comments

- Use Rust doc comments and JSDoc for technical documentation that appears on hover. Describe the caller-visible behavior, constraints, results or failure cases where relevant.
- Do not narrate implementation steps or label sections of a function with comments. Use blank lines to group statements.
- Write a comment only when the code is non-obvious or implements part of a specification.
- Keep comments short. Remove step-by-step or tutorial-style explanations.
- Do not use semicolons, em dashes, en dashes, or backticks in comments.
- Do not reference other parts of the codebase (for example "done this way because xyz.rs uses it like so").
- Do not make claims about performance or cost (for example "this is cheap to clone").
- Do not justify or defend a design decision in a comment. Reasoning about why a choice was made belongs in the commit message or the conversation, not in the code.
- Do not restate what the code already says, such as derives, types, or signatures.
- Every trait method has a short doc comment that tells the caller what it does.
- Re-read this section before writing comments. It changes during development.
