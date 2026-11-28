# smtpilot — Multi-Tenant Outbound ESP & Anti-Spam Mail Platform

`smtpilot` is a production-oriented, Dockerized Outbound Email Service Provider (ESP) & IP Reputation Management platform built with **Rust** (`Axum`, `mail-builder`, `mail-parser`, `rsa`) and **Vite + React + TypeScript + Tailwind CSS** (bilingual **Persian RTL** / **English LTR**).

## Documentation & Engineering Standards

- **Agent Context:** [agent.md](file:///home/pourghadirihossein/Desktop/smtpilot/agent.md)
- **Strict Engineering Rules:** [GEMINI.md](file:///home/pourghadirihossein/Desktop/smtpilot/GEMINI.md)
- **Database Schema Docs:** [docs/database/](file:///home/pourghadirihossein/Desktop/smtpilot/docs/database/tables_reference.md)
- **Technical Architecture Docs:** [docs/technical/](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/architecture_and_solid.md)
- **Local Dev & Migrations Guide:** [docs/technical/local_dev_and_migrations.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/local_dev_and_migrations.md)
- **Entity Decision History:** [docs/history/](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/README.md)

## Database Migrations & Seeding

`smtpilot-api` loads `.env` automatically and provides CLI subcommands (wrapped by `Makefile`):
```bash
make migrate             # Run pending migrations
make migrate-fresh       # Drop & recreate public schema, then run all migrations
make migrate-fresh-seed  # Reset schema, migrate, and seed demo data
make seed                # Seed demo data if tenants table is empty
```
> When `APP_ENV=production`, `migrate-fresh` requires `--force`: `cd backend && cargo run -p smtpilot-api -- migrate-fresh --force`.

## Quick Start (Local Development)

1. Start a local PostgreSQL container (defaults to port `5433` to avoid colliding with `5432`) and set `DATABASE_URL` in `.env`:
```bash
make dev-db
make migrate-fresh-seed
```
2. Run both backend (`:8080`) and frontend (`:5173`) together:
```bash
make dev
```
Open `http://localhost:5173` in your browser (`http://localhost:8080/api/v1/health` for the API).

### Manual / Separate Terminals
```bash
cd backend
cargo test --workspace
# Run integration tests against both InMemoryStore and PostgreSQL:
TEST_DATABASE_URL=postgres://smtpilot:smtpilot_secret_password@127.0.0.1:5433/smtpilot cargo test --workspace
cargo run -p smtpilot-api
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
