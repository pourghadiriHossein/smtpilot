# smtpilot — Multi-Tenant Outbound ESP & Anti-Spam Mail Platform

`smtpilot` is a production-oriented, Dockerized Outbound Email Service Provider (ESP) & IP Reputation Management platform built with **Rust** (`Axum`, `mail-builder`, `mail-parser`, `rsa`) and **Vite + React + TypeScript + Tailwind CSS** (bilingual **Persian RTL** / **English LTR**).

---

## Production Installation (Raw Ubuntu / Debian VPS)

`smtpilot` uses a **Coolify-style single-command installation**. You do not need to manually install Nginx or run Certbot on the host.

### 1. External Prerequisites (VPS Provider & DNS)
1. **Outbound Port 25 Open:** Ensure your VPS provider allows outbound TCP port `25` (`nc -zv -w 5 gmail-smtp-in.l.google.com 25`).
2. **rDNS / PTR Record:** In your VPS provider panel, set the PTR record of your server IP to your mail hostname (e.g. `mail.yourdomain.com`).
3. **Initial DNS `A` Records:** Point your panel domain (e.g. `yourdomain.com`) and mail hostname (`mail.yourdomain.com`) to `<SERVER_IP>`. *(If using Cloudflare, temporarily set proxy to DNS-Only during SSL issuance.)*
4. **Low-RAM Servers (`<= 2 GB RAM`) & Swap:** `scripts/install.sh` (in default `--mode full`) automatically creates a 2 GB `/swapfile` when total RAM is `<= 2200 MB` and no swap is active. If you use `--mode app-only` or want to create swap manually before installing (especially if running `--build`), run:
   ```bash
   sudo fallocate -l 2G /swapfile && sudo chmod 600 /swapfile && sudo mkswap /swapfile && sudo swapon /swapfile
   echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
   ```

### 2. One-Command Install
SSH into your raw Ubuntu (22.04/24.04) or Debian (12) VPS and run:

```bash
sudo apt-get update && sudo apt-get install -y git
cd /opt
sudo git clone https://github.com/pourghadiriHossein/smtpilot.git smtpilot
cd /opt/smtpilot
sudo bash scripts/install.sh
```
> **Note:** If you are testing from the `dev` branch before merging into `main`, run `git checkout dev` before `sudo bash scripts/install.sh`.

#### What `scripts/install.sh` Automates
- Installs base OS packages (`ca-certificates`, `curl`, `ufw`, `dnsutils`, `openssl`) and creates a 2 GB `/swapfile` on low-RAM servers (`<= 2.2 GB`) if no swap exists.
- Installs Docker & Docker Compose (skips if already installed; automatically falls back to `docker.io` + `docker-compose-v2` and configures `https://docker.arvancloud.ir` if Docker Hub / `download.docker.com` is unreachable).
- Detects if a host web server (Nginx/Apache/Caddy) already owns port `80` and automatically switches to `--mode app-only` (`127.0.0.1:8088`) to avoid port conflicts.
- Configures UFW firewall (`22, 80, 443, 25, 465, 587, 993, 995, 8088`).
- Generates a secure `.env` (random `JWT_SECRET` & `POSTGRES_PASSWORD`, `DELIVERY_MODE=relay` via `stalwart`, empty `ADMIN_*` for the web wizard).
- Pulls prebuilt `ghcr.io` images (`--build` to compile locally), starts the stack, and waits for `/api/v1/health`.

*(For servers that already have host Nginx, you can explicitly run `sudo bash scripts/install.sh --mode app-only --port 8088`.)*

### 3. Complete the 7-Step Web Setup Wizard
Open `http://<SERVER_IP>:8088` (or `http://<SERVER_IP>`) in your browser and follow the wizard:
1. **Super Admin** (`withoutSuperAdmin`)
2. **Server Domain & Mail Hostname**
3. **DNS Verification** (register the shown records in your DNS panel and verify)
4. **SSL (Automatic HTTPS):** Click **Issue SSL with Certbot** — `frontend` proxies `/.well-known/acme-challenge/` to `backend:80`, and automatically generates port `443` HTTPS config & reloads Nginx as soon as the cert is issued.
5. **Storage** (`local` or `S3` with live SigV4 check)
6. **Mail & Port 25 Check**
7. **Admin Email OTP Verification** -> Server becomes `active`

### 4. Useful Production Operations
```bash
docker compose ps                                      # Check container status
docker compose logs -f backend                         # Tail backend logs
git pull && docker compose pull && docker compose up -d --no-build   # Fast update
ssh -L 8089:127.0.0.1:8089 root@<SERVER_IP>            # Access Stalwart Admin UI at http://localhost:8089
```

---

## Documentation & Engineering Standards

- **Raw VPS Installation Guide (Persian / Detailed):** [docs/technical/vps_installation_guide.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/vps_installation_guide.md)
- **Docker & Installer Reference:** [docs/technical/deployment_and_installer.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/deployment_and_installer.md)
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
