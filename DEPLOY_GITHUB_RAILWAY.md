# OneRing — GitHub & Railway Deployment Guide

This archive contains the **complete OneRing monorepo** (`crates/` Rust Kernel + `apps/web` Desktop/Adaptive OS + `apps/miniapp` Mobile/Telegram Mini-App + `apps/admin` + `packages/` + `seed/` + `OMNI-MODEL-GENOME/`).

## 1. Publish to GitHub

```bash
unzip OneRing-final-source.zip -d OneRing
cd OneRing
git init
git add .
git commit -m "feat: OneRing unified Claude-style UI shell + free SSE chat + full kernel"
git branch -M main
git remote add origin https://github.com/<YOUR_USER>/<YOUR_REPO>.git
git push -u origin main
```

---

## 2. Deploy on Railway (Recommended 2-Service Setup)

### Service A — Rust Kernel (`crates/server`)
- Uses root `Dockerfile` + `railway.json` + `start-railway.sh` automatically.
- Attach a **Railway Volume** mounted at `/data`.
- Environment variables:
  - `KIAN_HOST=0.0.0.0`
  - `KIAN_PORT=8088`
  - `KIAN_DATABASE_URL=file:/data/kian.db`
  - `KIAN_ADMIN_KEY=<random-32-char-hex>`
  - `KIAN_CORS_ORIGIN=*` (or your web/miniapp Railway domains)
  - `KIAN_DEV_MODE=0` (set `1` only for testing without Telegram HMAC)
  - `KIAN_BOT_TOKEN=<your-bot-token>` (if using Telegram Mini-App auth)

### Service B — Web OS (`apps/web`)
- Build via `infra/docker/Dockerfile.web` (or Railpack/Nixpacks: `pnpm install --frozen-lockfile && pnpm --filter @kian/web build` → start `node apps/web/.next/standalone/apps/web/server.js`).
- Environment variables:
  - `KIAN_KERNEL_URL=http://<service-a-private-domain>:8088` (proxies `/api/v1/*` server-side with zero CORS issues!)
  - Optional AI key overrides for `/api/chat`: `OPENROUTER_API_KEY`, `OPENAI_API_KEY`, or `KIAN_AI_BASE_URL` + `KIAN_AI_API_KEY` + `KIAN_AI_MODEL`.
  - If no AI key is set, `/api/chat` automatically uses the built-in keyless free SSE cascade.

### Service C — Mobile Mini-App (`apps/miniapp`, optional)
- Build: `pnpm install --frozen-lockfile && pnpm --filter @kian/miniapp build`
- Start: `PORT=3001 HOSTNAME=0.0.0.0 node apps/miniapp/.next/standalone/apps/miniapp/server.js`
- Set `KIAN_KERNEL_URL=http://<service-a-private-domain>:8088`.
