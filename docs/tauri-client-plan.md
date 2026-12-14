# Tauri desktop client plan

Replace the native SwiftUI Mac client in `macos/` with a Tauri v2 desktop app built on the existing React client in `client/`. The web client keeps working in the browser; the desktop app is the same code in a native window.

## Decisions

- **Layout:** Tauri lives in `client/src-tauri/` (standard Tauri layout). The React code in `client/src/` is shared by the browser and the desktop app.
- **Dev:** `build.devUrl` is `https://localhost` (Caddy), so the app is same origin with the API in development, exactly like the browser. Caddy's local CA is already trusted in the System keychain. No `beforeDevCommand`; `pnpm dev` already runs Vite.
- **Packaged builds:** the frontend is served by Tauri, not Caddy, so:
  - API calls use an absolute base from `VITE_API_URL` (default `https://localhost`). Relative `/api` stays when the variable is empty, so the browser build is unchanged. Add it to `.env.example`.
  - The server adds a CORS layer in `server/src/http/` allowing the Tauri origin (confirm the exact origin, expected `tauri://localhost` on macOS, by running a packaged build). The allowed origins come from `.env` (`CORS_ALLOWED_ORIGINS`), read through the server's existing `Config::from_env`. The reply stream uses `EventSource`, so it needs CORS too.
  - Routing uses hash history when running inside Tauri (`isTauri()` from `@tauri-apps/api/core`) and browser history otherwise, unless a packaged build shows deep links already fall back to `index.html`.
- **Prefetching:** rely on TanStack Query and the router. No custom prefetch of recent chats.
- **Accent colour:** use the system accent only if plain CSS (`AccentColor`) gives the user's colour in WKWebView. If it needs any workaround, keep the theme's primary colour.
- **`macos/`:** leave it untouched. Deleting it is a separate decision.

## Steps

### 1. Tauri shell

- Add `@tauri-apps/cli` and `@tauri-apps/api` to `client`, and `client/src-tauri/` with `tauri.conf.json`, `Cargo.toml`, `src/main.rs`, capabilities and default icons.
- Scripts: `tauri` in `client/package.json`, `dev:desktop` and `build:desktop` at the root.
- Window: title "Chat", default 1040×760, minimum 560×420, `titleBarStyle: "Overlay"`, `hiddenTitle: true`, traffic lights positioned to sit in the sidebar header. Leave room for the traffic lights in the sidebar header and page header.
- Window size and position restored with the official window-state plugin.
- Optional if it works cleanly: transparent window with the `sidebar` window effect behind a transparent sidebar background. Skip if it fights the layout.
- Done when `pnpm dev` plus `pnpm --filter client tauri dev` opens the current client in a native window and chats work.

### 2. Markdown in WebKit (do this early, it is the riskiest step)

The client renders replies with `react-native-enriched-markdown` through `react-native-web`. Check in the Tauri window (WKWebView):

- rendering of paragraphs, lists, tables, code blocks, headings, inline and display maths, while streaming and when finished;
- text selection inside table cells and inside code blocks, not only whole blocks;
- clicking a table shows no action buttons;
- dark mode can be styled.

If any of these fail and cannot be fixed through the library's props, replace `components/markdown.tsx` with `react-markdown` + `remark-gfm` + `remark-math` + `rehype-katex` and a syntax highlighter (Shiki or highlight.js) with an Xcode-like light and dark theme. Keep the `Markdown` component's interface so callers do not change. Whichever library is used, inline `$...$` maths must render; if it does not, convert inline dollar maths to `\(...\)` before rendering, leaving code spans, fenced code, escapes and `$$...$$` alone.

### 3. Packaged build support

`VITE_API_URL`, the server CORS layer with `CORS_ALLOWED_ORIGINS`, hash history inside Tauri. Done when `pnpm build:desktop` produces an app that lists chats, opens one, sends a prompt and streams the reply.

### 4. UX carried over from the Mac app

**Appearance**
- Follow the system light and dark mode (shadcn dark tokens, switched by `prefers-color-scheme`). Update the AGENTS.md line that says the app is light only.
- System font (`-apple-system, system-ui, sans-serif`) instead of Geist, at these sizes (font size / line height in px): reply text 15/23, prompt and welcome text 15/22, tables 13/18, Thoughts and code blocks 12/18, code block header 11/15, h1 22/28, h2 19/26, h3 to h6 17/24. Inline code 2px smaller than reply text.
- Selected chat in the sidebar filled with the accent (or primary) colour with white text.
- Markdown: grey table header fill, Xcode-like code theme in light and dark.

**Sidebar and window**
- New Chat sits in the sidebar header and is hidden when the sidebar is collapsed (check what the shadcn sidebar already does).
- New Chat in a native File menu with ⌘N (Tauri menu API), and the same shortcut handled in the browser if it does not clash with the browser.
- New Chat and the chat list are disabled while a prompt is being sent.
- If the chat list fails to load, show the error with a Retry button in the sidebar instead of failing the whole layout.

**Switching chats**
- A draft per chat, including the new chat page, kept in memory while the app runs. Switching away and back restores the text. Sending clears that chat's draft; a failed send puts the text back.
- No flash or spinner when switching: cached chats appear at once (tune `staleTime` so cached data shows while it refetches in the background), uncached chats keep the previous chat on screen until loaded, and a "Loading messages" state appears only after 400ms (router `pendingMs`).

**Transcript and composer**
- A round "Jump to latest" button above the composer when the user has scrolled up into the history. Clicking it scrolls to the bottom (smooth unless reduced motion).
- The prompt field is focused when switching chats and after sending.
- Errors appear next to the composer with a Reload button. Sending is blocked while a chat's history failed to load.
- Thoughts: the whole label toggles it (already true), no open or close animation (including the chevron), a little padding to the left of the spinner, smaller grey text.

## Verification

- `pnpm lint`, `pnpm typecheck`, `pnpm test` at the root, and `cargo build` in `client/src-tauri`.
- Run the desktop app against the local stack and check each UX item above, in light and dark mode.
- Run a packaged build once and confirm it works without the Vite dev server.
