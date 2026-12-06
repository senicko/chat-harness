# sse

## Development setup

Requires Docker Desktop with Model Runner and host TCP access enabled:

```sh
docker desktop enable model-runner --tcp 12434
```

Create the env file:

```sh
cp .env.example .env
```

Start the services. The first run pulls the model, which is about 15 GB:

```sh
docker compose up -d
```

Trust the Caddy local CA so HTTPS on `localhost` works without warnings. This is needed once per `caddy_data` volume.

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

Run the app and check it through Caddy:

```sh
cargo run
curl https://localhost/health
```

If curl does not use the system trust store, pass the certificate explicitly with `--cacert /tmp/root.crt`.
