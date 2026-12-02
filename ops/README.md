# Ops — local development

`ops/scripts/dev.sh` is the local development entry point for the Rust API, the
Vue frontend and an optional PostgreSQL container.

Production deployment, backup, restore and staging runbooks are kept in the
private `teenueng-cloud` repository. They are intentionally not part of this
public repository.

```sh
bun run dev        # Postgres + Rust API + Vite
bun run dev:local  # localhost only
bun run dev:mock   # frontend against in-memory mock data
bun run dev:server # Rust API only
```
