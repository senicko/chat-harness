Simple chat harness for local running models with chat management and multi-client chat streaming backed by Redis Streams.

The repository is a pnpm workspace:

- `server/` is the Rust API.
- `client/` is the React chat app.

The macOS app uses the same React client inside a Tauri shell in `client/src-tauri/`.

### Development setup

Requires Node.js 24, pnpm, Rust, and Docker Desktop with Model Runner and host TCP access enabled:

```sh
docker desktop enable model-runner --tcp 12434
```

Install [sqlx-cli](https://crates.io/crates/sqlx-cli) for database migrations:

```sh
cargo install sqlx-cli --no-default-features --features postgres,rustls
```

Create the env file and install the client dependencies:

```sh
cp .env.example .env
pnpm install
```

Trust the Caddy local CA so HTTPS on `localhost` works without warnings. This is needed once per `caddy_data` volume, after `pnpm services:up` has started Caddy.

macOS:

```sh
docker compose cp caddy:/data/caddy/pki/authorities/local/root.crt /tmp/root.crt \
  && sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain /tmp/root.crt
```

Linux:

```sh
docker compose cp caddy:/data/caddy/pki/authorities/local/root.crt /tmp/root.crt \
  && sudo cp /tmp/root.crt /usr/local/share/ca-certificates/caddy-root.crt \
  && sudo update-ca-certificates
```

Firefox and some Chrome setups use their own trust store and need `root.crt` imported manually in the browser certificate settings.

Start the whole stack. This starts the compose services (the first run pulls the model), applies migrations, and runs the server and the client:

```sh
pnpm dev
```

Open https://localhost. Caddy routes `/api` to the server and everything else to the Vite dev server.

### macOS desktop client

With `pnpm dev` running and the local CA trusted, run `pnpm dev:desktop` in another terminal. The desktop app and browser share chat history.

Run `pnpm build:desktop` to build `client/src-tauri/target/release/bundle/macos/Chat.app`. The packaged app uses the local API at `https://localhost` by default. Keep the services and API running.

Use Command-N for a new chat, Shift-Command-N for a new window and Command-W to close the focused window.

### Tests

Repository tests need Postgres from compose. Each test runs against its own throwaway database created through `DATABASE_URL`:

```sh
docker compose up -d postgres
pnpm test
```
