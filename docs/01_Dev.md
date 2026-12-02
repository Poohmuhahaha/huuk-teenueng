# Development

## Quick start

```sh
bun install
bun run dev        # Postgres + Rust API + Vite
bun run dev:local  # localhost only
bun run dev:mock   # frontend only, in-memory mock data
bun run dev:server # backend only
bun run test       # cargo test + vitest
bun run build      # release binary + frontend build
```

Manual frontend setup: `cd app && echo 'VITE_API_URL=http://localhost:8787' > .env.local && bun run dev`.

## Layout

```text
app/      Vue 3 + TanStack Query frontend
server/   Rust Axum API, migrations and integration tests
deploy/   Self-host and local Docker examples
ops/      Local development runner
docs/     Public architecture, API and product documentation
data/     Local runtime data (git-ignored)
```

## Public website

The Teenueng website and CMS live in the separate public repository
[`Teenueng-Studio/teenueng-site`](https://github.com/Teenueng-Studio/teenueng-site).
This repository only contains the Huuk application and API.

## Deployment

Self-host examples are in `deploy/`. Production operations, secrets, backups and
staging runbooks are maintained privately and are not part of the public repo.

## Maintenance

- Lockfiles: `app/bun.lock` and `server/Cargo.lock`.
- Update `server/openapi.yaml` and `app/src/api/` together when the contract changes.
- Never commit: `data/`, `backups/`, `.env*`, `node_modules/`, `target/`, `dist/`.
