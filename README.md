# smtpilot — Multi-Tenant Outbound ESP & Anti-Spam Mail Platform

`smtpilot` is a production-oriented, Dockerized Outbound Email Service Provider (ESP) & IP Reputation Management platform built with **Rust** (`Axum`, `mail-builder`, `mail-parser`, `rsa`) and **Vite + React + TypeScript + Tailwind CSS** (bilingual **Persian RTL** / **English LTR**).

## Documentation & Engineering Standards

- **Agent Context:** [agent.md](file:///home/pourghadirihossein/Desktop/smtpilot/agent.md)
- **Strict Engineering Rules:** [GEMINI.md](file:///home/pourghadirihossein/Desktop/smtpilot/GEMINI.md)
- **Database Schema Docs:** [docs/database/](file:///home/pourghadirihossein/Desktop/smtpilot/docs/database/tables_reference.md)
- **Technical Architecture Docs:** [docs/technical/](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/architecture_and_solid.md)
- **Entity Decision History:** [docs/history/](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/README.md)

## Quick Start (Local Development)

### Backend (Rust)
The backend requires a PostgreSQL instance via `DATABASE_URL` (it automatically runs `backend/migrations/` on startup when `RUN_MIGRATIONS=true`).
```bash
# Start a local PostgreSQL container for development
docker run -d --name smtpilot-dev-pg \
  -e POSTGRES_USER=smtpilot -e POSTGRES_PASSWORD=smtpilot_secret_password -e POSTGRES_DB=smtpilot \
  -p 127.0.0.1:5432:5432 postgres:16-alpine

cd backend
cargo test --workspace
# Run integration tests against both InMemoryStore and PostgreSQL:
TEST_DATABASE_URL=postgres://smtpilot:smtpilot_secret_password@127.0.0.1:5432/smtpilot cargo test --workspace

DATABASE_URL=postgres://smtpilot:smtpilot_secret_password@127.0.0.1:5432/smtpilot \
  SEED_DEMO_DATA=true cargo run -p smtpilot-api
```
Backend listens on `http://localhost:8080`.

### Frontend (Vite + React)
```bash
cd frontend
npm install
npm run dev
```
Frontend listens on `http://localhost:5173` and proxies `/api` to `http://localhost:8080`.

## Ubuntu / Debian Installer (`scripts/install.sh`)

- **Full Installation** (installs Docker Engine, Compose plugin, UFW rules, builds & starts stack):
```bash
sudo bash scripts/install.sh --mode full
```

- **App-Only Installation** (for servers that already have Docker + Nginx, binds to `127.0.0.1:8088`):
```bash
sudo bash scripts/install.sh --mode app-only --port 8088
```
