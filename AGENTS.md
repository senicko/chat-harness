# AGENTS.md

## Configuration

Configuration comes from `.env`. Copy `.env.example` and keep the two in sync when you add variables.

## Architecture

The project follows onion architecture (ports and adapters).

| Layer          | Path                             | Responsibility                                                    |
| -------------- | -------------------------------- | ----------------------------------------------------------------- |
| Domain         | `src/domain/`                    | Core types and port traits such as `LlmProvider` and `MessageEventLog` |
| Application    | `src/application/`               | Use cases that orchestrate domain ports                           |
| Infrastructure | `src/infrastructure/<provider>/` | Adapters that implement domain ports for a specific provider      |
| HTTP           | `src/http/`                      | axum routes and handlers that call application services           |

Rules:

- Every external service (database, cache, LLM, HTTP API, etc.) MUST be accessed through a trait defined in `src/domain/`, with the provider-specific implementation in `src/infrastructure/<provider>/`.
- Dependencies point inward. `domain` MUST NOT import from any other layer. `application` depends only on `domain`. `infrastructure` and `http` MUST NOT depend on each other.
- Application code depends on port traits, never on concrete adapters. Wiring of concrete types happens in `src/main.rs`.

## Code comments

Comments are documentation, not narration.

- Write a comment only when the code is non-obvious or implements part of a specification.
- Keep comments short. Remove step-by-step or tutorial-style explanations.
- Do not use semicolons, em dashes, en dashes, or backticks in comments.
- Do not reference other parts of the codebase (for example "done this way because xyz.rs uses it like so").
- Do not make claims about performance or cost (for example "this is cheap to clone").
- Do not justify or defend a design decision in a comment. Reasoning about why a choice was made belongs in the commit message or the conversation, not in the code.
- Do not restate what the code already says, such as derives, types, or signatures.
- Re-read this section before writing comments. It changes during development.
