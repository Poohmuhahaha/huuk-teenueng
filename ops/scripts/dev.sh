#!/usr/bin/env bash
# One command to run the whole local stack.
#
#   npm run dev                     → Postgres + Rust API (:8787) + Vue (:5173), LAN-accessible
#   npm run dev:local               → same stack, localhost only
#   npm run dev:mock                → Vue only, in-memory mock data (no backend), LAN-accessible
#   npm run app                     → Vue only, mock data, localhost
#
# Direct flags:
#   --mock    frontend only, in-memory mock (no backend)
#   --server  backend only
#   --db      start deploy/docker-compose.dev.yml postgres, run migrations, wire DATABASE_URL
#   --host    bind the API + Vite to 0.0.0.0 and use the LAN IP for VITE_API_URL/CORS
#
# Ctrl+C stops the API and Vite. The dev Postgres container keeps running (the
# data volume is reused on the next run).
set -euo pipefail
set -m  # job control: each background job becomes its own process group

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PORT="${PORT:-8787}"
VITE_PORT="${VITE_PORT:-5173}"
HEALTH="http://localhost:${PORT}/api/health"
MODE="all"
WITH_DB=0
LAN=0

for arg in "$@"; do
  case "$arg" in
    --mock) MODE="mock" ;;
    --server) MODE="server" ;;
    --app) MODE="mock" ;;
    --db) WITH_DB=1 ;;
    --host) LAN=1 ;;
    -h|--help)
      sed -n '2,18p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "unknown option: $arg (use --mock | --server | --db | --host)" >&2; exit 1 ;;
  esac
done

# Primary LAN address (the interface that would reach the internet), with a
# hostname -I fallback for hosts without `ip route`.
LAN_IP="$(ip route get 1.1.1.1 2>/dev/null | awk '{for (i = 1; i <= NF; i++) if ($i == "src") { print $(i + 1); exit }}')"
LAN_IP="${LAN_IP:-$(hostname -I 2>/dev/null | awk '{print $1}')}"
LAN_IP="${LAN_IP:-localhost}"

SRV_PID=""
APP_PID=""
# Kills a background job's whole process group (vite is a grandchild of bun, so a
# plain kill of $! would leave it running).
kill_tree() {
  local pid="$1"
  [[ -z "$pid" ]] && return 0
  kill -- -"$pid" 2>/dev/null || kill "$pid" 2>/dev/null || true
  for _ in $(seq 1 10); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.2
  done
  kill -9 -- -"$pid" 2>/dev/null || kill -9 "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
}
cleanup() {
  kill_tree "$APP_PID"
  kill_tree "$SRV_PID"
}
trap cleanup EXIT INT TERM HUP

# ---- local database (optional) ----
if [[ "$WITH_DB" == "1" && "$MODE" != "mock" ]]; then
  if [[ -n "${DATABASE_URL:-}" ]]; then
    echo "✔ database : using DATABASE_URL from the environment"
  elif command -v docker >/dev/null 2>&1; then
    DB_USER="${POSTGRES_USER:-huuk}"
    DB_PASSWORD="${POSTGRES_PASSWORD:-huuk_dev_password}"
    DB_NAME="${POSTGRES_DB:-huuk_db}"
    DB_PORT="${POSTGRES_PORT:-5432}"
    export DATABASE_URL="postgres://${DB_USER}:${DB_PASSWORD}@127.0.0.1:${DB_PORT}/${DB_NAME}"
    echo "▶ database : starting local postgres…"
    if docker compose -f "$ROOT/deploy/docker-compose.dev.yml" up -d postgres >/dev/null 2>&1; then
      ready=0
      for _ in $(seq 1 30); do
        if docker compose -f "$ROOT/deploy/docker-compose.dev.yml" exec -T postgres \
          pg_isready -U "$DB_USER" -d "$DB_NAME" >/dev/null 2>&1; then
          ready=1
          break
        fi
        sleep 1
      done
      if [[ "$ready" == "1" ]]; then
        echo "✔ database : postgres on 127.0.0.1:${DB_PORT}/${DB_NAME}"
      else
        echo "✖ database : postgres did not become ready; continuing with the JSON snapshot" >&2
        unset DATABASE_URL
      fi
    else
      echo "✖ database : could not start postgres; continuing with the JSON snapshot" >&2
      unset DATABASE_URL
    fi
  else
    echo "! database : docker not found; continuing with the JSON snapshot" >&2
  fi
fi

# ---- backend ----
if [[ "$MODE" != "mock" ]]; then
  if curl -sf "$HEALTH" >/dev/null 2>&1; then
    echo "✔ backend  : already running on :${PORT} (reusing)"
    if [[ "$LAN" == "1" ]]; then
      echo "  note     : a reused backend keeps its old CORS list; restart it if LAN calls fail" >&2
    fi
  else
    echo "▶ backend  : building… (first run takes a minute)"
    cargo build --manifest-path "$ROOT/server/Cargo.toml" --quiet
    if [[ -n "${DATABASE_URL:-}" ]]; then
      echo "▶ backend  : migrating database…"
      DATABASE_URL="$DATABASE_URL" "$ROOT/server/target/debug/content-planner-server" \
        --run-migrations-only >/dev/null
    fi

    BIND="${BIND_ADDR:-127.0.0.1}"
    if [[ "$LAN" == "1" ]]; then
      BIND="0.0.0.0"
      export CORS_ORIGINS="http://localhost:${VITE_PORT},http://127.0.0.1:${VITE_PORT},http://${LAN_IP}:${VITE_PORT}"
      export FRONTEND_URL="http://${LAN_IP}:${VITE_PORT}"
    fi
    # Demo seed: known accounts + open registration. Secure cookies are off
    # because development is plain HTTP (including LAN IPs on a phone).
    if [[ -n "${DATABASE_URL:-}" ]]; then
      DATABASE_URL="$DATABASE_URL" PORT="$PORT" BIND_ADDR="$BIND" DEMO_MODE=1 COOKIE_SECURE=0 \
        "$ROOT/server/target/debug/content-planner-server" &
    else
      PORT="$PORT" BIND_ADDR="$BIND" DEMO_MODE=1 COOKIE_SECURE=0 \
        "$ROOT/server/target/debug/content-planner-server" &
    fi
    SRV_PID=$!

    for _ in $(seq 1 60); do
      if curl -sf "$HEALTH" >/dev/null 2>&1; then break; fi
      sleep 0.25
    done
    if ! curl -sf "$HEALTH" >/dev/null 2>&1; then
      echo "✖ backend  : failed to start on :${PORT}" >&2
      exit 1
    fi
    echo "✔ backend  : http://localhost:${PORT}"
    if [[ "$LAN" == "1" ]]; then
      echo "✔ backend  : http://${LAN_IP}:${PORT} (LAN)"
    fi
  fi
fi

if [[ "$MODE" == "server" ]]; then
  echo "… backend only — Ctrl+C to stop"
  wait "$SRV_PID"
  exit 0
fi

# ---- frontend ----
if [[ "$MODE" == "mock" ]]; then
  unset VITE_API_URL || true
  echo "▶ frontend : mock data (no backend)"
else
  if [[ "$LAN" == "1" ]]; then
    export VITE_API_URL="http://${LAN_IP}:${PORT}"
  else
    export VITE_API_URL="http://localhost:${PORT}"
  fi
  echo "▶ frontend : connected to backend (VITE_API_URL=${VITE_API_URL})"
fi
echo "▶ frontend : http://localhost:${VITE_PORT}"
if [[ "$LAN" == "1" ]]; then
  echo "▶ frontend : http://${LAN_IP}:${VITE_PORT} (LAN — open this on your phone)"
fi

command -v bun >/dev/null 2>&1 || { echo "bun is required (https://bun.sh)"; exit 1; }
if [[ "$LAN" == "1" ]]; then
  ( cd "$ROOT/app" && exec bun run dev -- --host --port "$VITE_PORT" ) &
else
  ( cd "$ROOT/app" && exec bun run dev -- --port "$VITE_PORT" ) &
fi
APP_PID=$!
wait "$APP_PID"
