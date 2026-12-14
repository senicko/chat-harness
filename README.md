# Chat

A macOS chat app for local and remote models. Tauri launches one Rust engine for all windows. Requests and streamed replies travel over private pipes. The engine starts without a listening port, certificates, Docker or a project environment file.

| Path                       | Purpose                                                         |
| -------------------------- | --------------------------------------------------------------- |
| [client/](client/)         | React UI and Tauri shell                                        |
| [engine/](engine/)         | Rust chat engine, IPC, persistence and inference                |
| [migrations/](migrations/) | SQLite migrations embedded in the engine and applied on startup |

## Models

Open **Settings** from the sidebar or press **⌘,**, then choose **Inference**. Under **On this Mac**, search or filter the catalog and install a model. It offers [Qwen](https://huggingface.co/Qwen) 2.5 to 3.8 from 0.5B to 35B A3B, [Gemma 4](https://huggingface.co/google) E2B to 31B, [Bielik](https://huggingface.co/speakleash) v3.0 from 1.5B to 11B and [SmolLM2 1.7B Instruct](https://huggingface.co/HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF), from 491 MB to 21.2 GB. A model needs free memory beyond its file size, so files above about 10 GB need a Mac with 32 GB or more. Reasoning is turned off for Qwen 3.5 and later and for Gemma 4. The app shows download progress and verifies the SHA-256 digest before installation. Local chat then works offline. Uninstall a model with its trash button to free the space. The bundled `llama-completion` CLI supports text chat with an 8,192-token context shared by history and the answer. Local models do not call tools.

To use another server, choose **Add endpoint** in the same section. Saved endpoints can be edited later. Opening the picker never contacts a server.

Choose the default under **New chats**. The picker below the prompt lists installed models and saved endpoints. Changing it affects only the current chat. Stop generation before switching. When changing servers, the app asks before the next send can share completed history and waiting messages. Hiding an endpoint removes it from the library while keeping existing chats connected.

| Provider                | Requirements                                                                                                                                                                                       |
| ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| On this Mac             | One model download. No Docker or certificate setup.                                                                                                                                                |
| Docker Model Runner     | DMR with host TCP enabled and the chosen model available. The preset uses `ai/gemma4:26b-a4b-qat`.                                                                                                 |
| Custom Chat Completions | Full streaming Chat Completions URL and model ID. Use HTTPS for remote endpoints. HTTP works on loopback. The server must accept tool definitions and stream compatible deltas and finish reasons. |

The desktop client stores optional bearer keys in macOS Keychain. Changing endpoints clears the key selection. The app keeps its own SQLite history and model files in `~/Library/Application Support/dev.engine.chat/`. The app leaves external inference servers under your control.

Use Command-N for a new chat, Shift-Command-N for a new window and Command-W to close the focused window.

## Running from source

Install Node.js 24, pnpm, Rust, Xcode Command Line Tools and CMake. From the repository root run `pnpm install`, then `pnpm dev`. The first desktop build downloads the pinned [llama.cpp source](https://github.com/ggml-org/llama.cpp/releases/tag/v1.1.1), verifies its SHA-256 digest and builds the standalone `llama-completion` executable with CMake. Subsequent builds reuse it from `engine/target/llama-cli/`. To build only the Rust engine, run `cargo build --manifest-path engine/Cargo.toml`.

The dev command stages both executables, starts a dedicated Vite instance on `127.0.0.1:5174` and launches Tauri. Restart this command after changes to the engine or migrations.

Use `pnpm build` to build `client/src-tauri/target/release/bundle/macos/Chat.app`. The aliases `pnpm dev:desktop` and `pnpm build:desktop` also work. Users of the packaged app need no separate CLI installation.

See the [desktop sidecar plan](docs/desktop-sidecar-plan.md) for the transports and storage boundaries.

## Checks

Run `pnpm test`, `pnpm lint` and `pnpm typecheck` at the root. Tests use isolated SQLite databases. Tests of outbound inference use temporary loopback endpoints.

After staging the binaries with either desktop command, run `cargo test --manifest-path client/src-tauri/Cargo.toml` for the Tauri bridge. On macOS, `cargo test --manifest-path engine/Cargo.toml --lib -- --ignored` runs the optional Keychain check. It creates and removes a synthetic credential.
