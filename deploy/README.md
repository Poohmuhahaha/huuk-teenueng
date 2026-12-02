# Deploy

Production deployment assets for Huuk. The public website is maintained in the separate `teenueng-site` repository.

| File | Purpose |
| --- | --- |
| `docker-compose.vm.yml` | Self-hosted Huuk stack: PostgreSQL, Rust API, Caddy/edge and Cloudflare Tunnel |
| `docker-compose.prod.yml` | Containerized production stack |
| `docker-compose.dev.yml` | Local PostgreSQL development database |
| `Dockerfile.app` | Huuk application image |
| `Caddyfile*` | Edge proxy examples |
| `init-env.sh` | Creates a local deployment env file |
| `.env.vm.example` | Environment template; copy to `.env.vm` and never commit it |

## Production

```bash
cp deploy/.env.vm.example deploy/.env.vm
# edit deploy/.env.vm
docker compose --env-file deploy/.env.vm -f deploy/docker-compose.vm.yml up -d --build
```

The server is designed to run behind Cloudflare Tunnel; application and database ports stay off the public internet.

## Security

`deploy/.env.vm` contains secrets and is gitignored. Back it up securely, rotate credentials if it is exposed, and never add it to git.
