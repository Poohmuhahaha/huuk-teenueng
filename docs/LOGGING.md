# Logging and retention — Huuk

This page covers where Huuk writes logs, how to inspect them safely, and how
long they are kept. Logs are operational data and may contain personal data
(client IPs, user agents, request paths, emails, workspace and content IDs).
Treat them as restricted.

## Where logs live

| Deployment | Component | Location / command |
|---|---|---|
| Docker Compose (`ops/docker-compose.yml`) | `api` | `docker compose ... logs api`; Docker `json-file` at `/var/lib/docker/containers/<id>/<id>-json.log` |
| Docker Compose (`ops/docker-compose.yml`) | `postgres` | `docker compose ... logs postgres`; same Docker `json-file` location |
| Docker Compose (`deploy/docker-compose.prod.yml`) | `api`, `postgres` | Same commands, using `-f deploy/docker-compose.prod.yml` |
| Docker Compose (both files) | Caddy access log | `/var/log/caddy/access.log` **inside the `caddy` container**, backed by the `caddy-logs` named volume mounted at `/var/log/caddy` |
| Docker Compose (both files) | Caddy process/error log | Caddy stdout/stderr: `docker compose ... logs caddy` |
| systemd install (Option A) | API + frontend | `journalctl -u content-planner` (unit `content-planner.service`); data in `/var/lib/content-planner/store.json` |
| systemd install | Host Caddy | `journalctl -u caddy`. The bundled `ops/deploy/Caddyfile.standalone` does not write an access-log file; add a `log` block to the host Caddyfile if file logs are required (then `/var/log/caddy/access.log`) |
| Cloudflare Tunnel | systemd connector | `journalctl -u cloudflared` |
| Cloudflare Tunnel | Docker connector | `docker compose --env-file deploy/.env.vm -f deploy/docker-compose.vm.yml logs cloudflared` (service `cloudflared`, project `huuk-vm`) |
| Cloudflare Tunnel | Manual `cloudflared tunnel run` | stdout/stderr of the process, or the file passed with `--logfile` (for example `/var/log/cloudflared.log`) |

Docker writes its container logs below its data root (`/var/lib/docker` by
default). Print the exact file for a service without exposing its environment:

```sh
docker inspect --format '{{.LogPath}}' \
  "$(docker compose -f ops/docker-compose.yml ps -q api)"
```

Find the host mountpoint of the Caddy volume (the project-name prefix depends
on how Compose was invoked):

```sh
docker volume ls | grep caddy-logs
docker volume inspect --format '{{.Mountpoint}}' <project>_caddy-logs
```

## Safe inspection commands

Run these from the repository root. They print a bounded number of lines and do
not dump container environments or secrets.

```sh
# API and PostgreSQL stdout/stderr (ops stack)
docker compose -f ops/docker-compose.yml --env-file ops/deploy/.env.production \
  logs --tail=200 api
docker compose -f ops/docker-compose.yml --env-file ops/deploy/.env.production \
  logs --tail=200 postgres

# Same for the deploy/prod stack (Compose also reads deploy/.env by default)
docker compose -f deploy/docker-compose.prod.yml logs --tail=200 api
docker compose -f deploy/docker-compose.prod.yml logs --tail=200 postgres

# Caddy access log (resolve the container id instead of guessing its name)
docker exec "$(docker compose -f ops/docker-compose.yml ps -q caddy)" \
  tail -n 200 /var/log/caddy/access.log

# Caddy process/error log
docker compose -f ops/docker-compose.yml logs --tail=200 caddy

# systemd install
journalctl -u content-planner -n 200 --no-pager
journalctl -u content-planner -f

# Cloudflare Tunnel (systemd)
journalctl -u cloudflared -n 200 --no-pager

# Cloudflare Tunnel (Docker profile)
docker compose --env-file deploy/.env.vm -f deploy/docker-compose.vm.yml \
  logs --tail=200 cloudflared
```

Follow logs with `-f` only while actively debugging, and stop when done. Do not
use `docker compose config` for diagnostics: it renders interpolated values,
including secrets from the env file. Do not paste raw logs into public issues or
chat; redact IPs, emails, account IDs and request identifiers first.

## Retention and rotation

- **Docker service logs:** both `ops/docker-compose.yml` and
  `deploy/docker-compose.prod.yml` use the `json-file` driver with
  `max-size: 50m` and `max-file: 5` for every service. That caps each container
  at roughly 250 MB. The VM compose topology
  (`deploy/docker-compose.vm.yml`) uses 20 MB × 5; check the compose file you
  deploy.
- **Caddy access log:** `roll_size 50mb` with `roll_keep 10`, so at most about
  500 MB of rotated files plus the active `access.log`. Rotation and retention
  happen inside Caddy; the `caddy-logs` volume keeps the files across container
  and host restarts.
- **Named volumes:** `docker compose down` keeps `caddy-logs`. `docker compose
  down -v` deletes it together with the database and API data volumes — do not
  use `-v` in production.
- **journald:** host policy controls retention (see `journalctl --disk-usage`
  and `/etc/systemd/journald.conf`). Set a `SystemMaxUse` limit appropriate for
  the host. Cloudflare Tunnel and host Caddy logs also live in journald.
- **Cloudflare:** Cloudflare's own analytics/Logpush retention is configured in
  the Cloudflare dashboard, not by Huuk.

## OAuth redaction is mandatory

OAuth callback URLs carry a single-use `code` and a CSRF `state` in the query
string:

- app sign-in: `/api/auth/oauth/{google|github}/callback?code=...&state=...`
- provider connections: `/api/oauth/{facebook|instagram|youtube|tiktok}/callback?code=...&state=...`

Both `ops/caddy/Caddyfile` and `deploy/Caddyfile` use a Caddy log `filter` that
deletes `code` and `state` from `request>uri` before the access log is written:

```caddyfile
format filter {
    wrap json
    fields {
        request>uri query {
            delete code
            delete state
        }
    }
}
```

Keep this filter in place. Never add raw query logging for OAuth routes, and
**do not enable Cloudflare Logpush (or any other full-URI log sink) unless the
same redaction is applied there**. A logged authorization code can be replayed
before it is exchanged, and a logged `state` weakens CSRF protection. The
redaction covers the Caddy access log only; review API/HTTP trace settings
before increasing verbosity, because request-URI tracing can capture the same
query values.

The Review Hub uses an `X-Review-Token` header instead of a URL token, so
Caddy/Cloudflare access logs cannot be replayed as review links. Do not add
header logging for public review endpoints.

## Access and backups

- Log access is limited to operators who already have access to the host or
  Docker daemon. Logs may contain PII; share extracts only on a need-to-know
  basis and redact identifiers.
- Provider OAuth access/refresh tokens are sealed by the API using a key derived
  from `ADMIN_TOKEN` and are not written to logs in plaintext. That does not
  make logs public: query strings (before redaction), emails, client IPs and
  content metadata still need protection.
- Docker log files and the `caddy-logs` volume are **not** part of the database
  backup. If logs must be retained off-host for incident review, copy them to an
  encrypted, access-controlled store and delete them according to the privacy
  policy and the retention limits above.
