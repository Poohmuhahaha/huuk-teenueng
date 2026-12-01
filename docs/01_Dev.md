# Dev — content-planner-huuk

## Quick start (Bun เท่านั้น)
```sh
bun dev            # = bash ops/scripts/dev.sh → Postgres + Rust API + Vite
                   #   ถ้า port 8787/5173 ถูกใช้ จะเลือก port ว่างถัดไปให้ และ Vite proxy /api ไป backend
bun run dev:local  # เหมือน bun dev แต่ localhost only
bun dev:mock       # frontend อย่างเดียว (mock ในหน่วยความจำ, ไม่ต้องมี Rust)
bun dev:server     # backend อย่างเดียว
bun run test       # cargo test + vitest
bun run build      # binary release + vue-tsc -b && vite build
bun run site:dev   # Astro + EmDash site (http://localhost:4321/huuk)
bun run site:build # build the site for Cloudflare
bun run site:deploy# build + wrangler deploy (www.teenueng.com/huuk)
```
Manual: `cd server && cargo run` แล้ว `cd app && echo 'VITE_API_URL=http://localhost:8787' > .env.local && bun run dev`

## โครง (หลังย้าย app/server)
```
content-planner-huuk/
├── app/        # Vue 3 + TanStack Query (api/index.ts สลับ mock/http อัตโนมัติ)
│   ├── src/app/{App.vue,main.ts,router/index.ts,style.css}
│   ├── src/pages/*.vue (20 หน้า)  src/components/{ui,layout,overlays,tables,editor,live}
│   └── src/core/{theme,queries,auth,session,oauth,screens}.ts  src/mock/{api,db}.ts
├── server/     # Rust Axum: main.rs lib.rs handlers.rs store.rs model.rs oauth.rs live.rs ads.rs
├── site/       # Astro + EmDash landing/docs (Cloudflare Workers + D1 + R2)
├── desktop/    # Tauri desktop shell (src/, icons/, Cargo.toml, tauri.conf.json)
├── ops/        # docker-compose.yml, nginx/, deploy/, scripts/{dev,deploy,install,backup,restore,smoke}.sh
├── docs/       # 00_STATUS..06_Business + DEPLOYMENT.md + 07_Plan.* + prompts/
├── Makefile  package.json (orchestrator)
└── data/ (live JSON, git-ignored)
```

## Site (landing + docs)
- `bun run site:dev` → `http://localhost:4321/huuk` / admin `/_emdash/admin`
- Deploy: `bun run site:deploy` → `www.teenueng.com/huuk*` + `www.teenueng.com/_emdash*`
- เก็บ `site/.env` (`EMDASH_ENCRYPTION_KEY`) ไว้นอก git และสำรองไว้
- Setup ครั้งแรกให้ทำบน production domain และเลือก “Include sample content”

## Deploy
- ไม่ใช้ Docker: `sudo ops/scripts/install.sh` → `http://localhost:8787` (config `/etc/content-planner.env`)
- Docker: `ops/scripts/deploy.sh init | up [--tls] | smoke | backup | verify-backup | restore | rotate-admin-token | update` (ดู `docs/DEPLOYMENT.md`)

## Maintenance
- Lock เดียว: `app/bun.lock` + `server/Cargo.lock` — ห้ามเอา `package-lock.json` กลับมา (CI ใช้ `bun install --frozen-lockfile`)
- เปลี่ยน contract → อัปเดต `server/openapi.yaml` + `app/src/api/` พร้อมกัน
- อย่าคอมมิต: `data/content-planner.json`, `backups/`, `.env*`, `node_modules/`, `target/`, `dist/`
