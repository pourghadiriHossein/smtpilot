#!/usr/bin/env bash
set -euo pipefail

# smtpilot Ubuntu/Debian Installer (Coolify-style single-command setup)
# Supports two modes:
#   --mode full     : Prepares OS/swap/UFW/Docker, pulls & starts full stack on ports 80/443 + :PORT
#                     (auto-switches to app-only if a host web server already owns port 80)
#   --mode app-only : Assumes Docker & host Nginx already exist; binds frontend to 127.0.0.1:<PORT>

MODE="full"
PORT="8088"
DRY_RUN="false"
BUILD_IMAGES="false"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

usage() {
  cat <<EOF
smtpilot Installer (Ubuntu / Debian)

Usage:
  sudo bash scripts/install.sh [OPTIONS]

Options:
  --mode <full|app-only>   Installation mode (default: full)
                             full     : Prepare OS, swap, Docker, UFW, .env and start stack on 80/443 & :<port>
                             app-only : Docker & host Nginx already exist; bind frontend to 127.0.0.1:<port>
  --port <PORT>            Host port for frontend panel (default: 8088)
  --build                  Build images locally instead of pulling prebuilt ghcr.io images
  --dry-run                Print commands without executing them
  -h, --help               Show this help message

Examples:
  sudo bash scripts/install.sh
  sudo bash scripts/install.sh --mode full --port 8088
  sudo bash scripts/install.sh --mode app-only --port 8088
  sudo bash scripts/install.sh --mode full --build
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --mode)
      MODE="${2:-}"
      shift 2
      ;;
    --port)
      PORT="${2:-}"
      shift 2
      ;;
    --build)
      BUILD_IMAGES="true"
      shift
      ;;
    --dry-run)
      DRY_RUN="true"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage
      exit 1
      ;;
  esac
done

if [[ "$MODE" != "full" && "$MODE" != "app-only" ]]; then
  echo "Error: --mode must be 'full' or 'app-only'" >&2
  exit 1
fi

run_cmd() {
  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[DRY-RUN] $*"
  else
    eval "$@"
  fi
}

prepare_os_and_swap() {
  echo "[*] Checking base OS packages..."
  run_cmd "apt-get update -y"
  run_cmd "apt-get install -y ca-certificates curl gnupg lsb-release ufw git dnsutils openssl"

  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[DRY-RUN] Check RAM and create 2G /swapfile if total RAM <= 2200MB and no swap is active"
    return 0
  fi

  local total_ram_mb
  total_ram_mb="$(awk '/MemTotal/ {printf "%d", $2/1024}' /proc/meminfo 2>/dev/null || echo 0)"
  local active_swap
  active_swap="$(swapon --show --noheadings 2>/dev/null || true)"

  if [[ "$total_ram_mb" -le 2200 && -z "$active_swap" && ! -f /swapfile ]]; then
    echo "[*] Low RAM detected (${total_ram_mb}MB); creating 2G swapfile..."
    fallocate -l 2G /swapfile
    chmod 600 /swapfile
    mkswap /swapfile
    swapon /swapfile
    if ! grep -q '^/swapfile ' /etc/fstab 2>/dev/null; then
      echo '/swapfile none swap sw 0 0' >> /etc/fstab
    fi
  else
    echo "[✓] Memory/Swap check passed (${total_ram_mb}MB RAM)."
  fi
}

configure_docker_mirror_if_needed() {
  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[DRY-RUN] Check Docker Hub reachability and configure ArvanCloud mirror in /etc/docker/daemon.json if unreachable"
    return 0
  fi

  if [[ -f /etc/docker/daemon.json ]]; then
    return 0
  fi

  if ! curl -4 -fsS -m 6 -I https://registry-1.docker.io/v2/ >/dev/null 2>&1; then
    echo "[!] Docker Hub unreachable; configuring registry mirror in /etc/docker/daemon.json..."
    mkdir -p /etc/docker
    cat <<'EOF' > /etc/docker/daemon.json
{
  "registry-mirrors": [
    "https://docker.arvancloud.ir"
  ]
}
EOF
    systemctl restart docker
  fi
}

install_docker_ubuntu() {
  if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
    echo "[✓] Docker and Docker Compose plugin are already installed. Skipping."
    configure_docker_mirror_if_needed
    return 0
  fi

  echo "[*] Installing Docker Engine & Compose plugin..."
  if [[ "$DRY_RUN" == "true" ]]; then
    run_cmd "install -m 0755 -d /etc/apt/keyrings"
    run_cmd "curl -fsSL https://download.docker.com/linux/ubuntu/gpg | gpg --dearmor -o /etc/apt/keyrings/docker.gpg"
    run_cmd "chmod a+r /etc/apt/keyrings/docker.gpg"
    run_cmd 'echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/ubuntu $(. /etc/os-release && echo "$VERSION_CODENAME") stable" | tee /etc/apt/sources.list.d/docker.list > /dev/null'
    run_cmd "apt-get update -y"
    run_cmd "apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin"
  else
    install -m 0755 -d /etc/apt/keyrings
    if curl -fsSL https://download.docker.com/linux/ubuntu/gpg | gpg --dearmor -o /etc/apt/keyrings/docker.gpg 2>/dev/null; then
      chmod a+r /etc/apt/keyrings/docker.gpg
      echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/ubuntu $(. /etc/os-release && echo "$VERSION_CODENAME") stable" | tee /etc/apt/sources.list.d/docker.list > /dev/null
      apt-get update -y
      apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
    else
      echo "[!] download.docker.com unreachable; falling back to Ubuntu/Debian docker.io + docker-compose-v2..."
      rm -f /etc/apt/keyrings/docker.gpg
      apt-get install -y docker.io docker-compose-v2
    fi
  fi

  run_cmd "systemctl enable --now docker"
  configure_docker_mirror_if_needed

  if [[ -n "${SUDO_USER:-}" ]]; then
    run_cmd "usermod -aG docker ${SUDO_USER}"
  fi
}

detect_port_80_conflict() {
  if [[ "$DRY_RUN" == "true" ]]; then
    return 0
  fi

  local listener=""
  if command -v ss >/dev/null 2>&1; then
    listener="$(ss -tlnp 2>/dev/null | awk '$4 ~ /:80$/ {print}' || true)"
  elif command -v lsof >/dev/null 2>&1; then
    listener="$(lsof -iTCP:80 -sTCP:LISTEN -n -P 2>/dev/null || true)"
  fi

  if [[ -n "$listener" ]] && ! echo "$listener" | grep -qi "docker-proxy"; then
    echo "[!] Port 80 is already in use on the host (e.g., existing Nginx/Apache/Caddy)."
    echo "[!] Automatically switching to app-only mode (binding 127.0.0.1:${PORT}) to avoid port conflicts."
    MODE="app-only"
  fi
}

configure_firewall() {
  if command -v ufw >/dev/null 2>&1; then
    echo "[*] Configuring UFW rules (SSH 22, HTTP 80, HTTPS 443, Mail 25/465/587/993/995, Panel ${PORT})..."
    run_cmd "ufw allow 22/tcp"
    run_cmd "ufw allow 80/tcp"
    run_cmd "ufw allow 443/tcp"
    run_cmd "ufw allow 25/tcp"
    run_cmd "ufw allow 465/tcp"
    run_cmd "ufw allow 587/tcp"
    run_cmd "ufw allow 993/tcp"
    run_cmd "ufw allow 995/tcp"
    run_cmd "ufw allow ${PORT}/tcp"
    if [[ "$DRY_RUN" == "true" ]]; then
      run_cmd "ufw --force enable"
    elif ufw status 2>/dev/null | grep -qi "Status: inactive"; then
      ufw --force enable
    fi
  fi
}

prepare_env() {
  cd "$PROJECT_DIR"
  local fresh_env="false"
  if [[ ! -f ".env" ]]; then
    echo "[*] Creating .env from .env.example..."
    run_cmd "cp .env.example .env"
    fresh_env="true"
  fi

  if grep -q "^FRONTEND_PORT=" .env 2>/dev/null; then
    run_cmd "sed -i 's/^FRONTEND_PORT=.*/FRONTEND_PORT=${PORT}/' .env"
  else
    run_cmd "echo 'FRONTEND_PORT=${PORT}' >> .env"
  fi

  if grep -q "^JWT_SECRET=change-me-to-a-64-char-random-secret-in-production$" .env 2>/dev/null && command -v openssl >/dev/null 2>&1; then
    local generated_jwt
    generated_jwt="$(openssl rand -hex 32)"
    echo "[*] Generating random JWT_SECRET in .env..."
    run_cmd "sed -i 's/^JWT_SECRET=.*/JWT_SECRET=${generated_jwt}/' .env"
  fi

  if [[ "$fresh_env" == "true" ]] && command -v openssl >/dev/null 2>&1; then
    if grep -q "^POSTGRES_PASSWORD=smtpilot_secret_password$" .env 2>/dev/null; then
      local generated_db_pass
      generated_db_pass="$(openssl rand -hex 16)"
      echo "[*] Generating random POSTGRES_PASSWORD in .env..."
      run_cmd "sed -i 's/^POSTGRES_PASSWORD=.*/POSTGRES_PASSWORD=${generated_db_pass}/' .env"
      run_cmd "sed -i 's|smtpilot_secret_password|${generated_db_pass}|g' .env"
    fi
    if grep -q "^DELIVERY_MODE=dry_run$" .env 2>/dev/null; then
      run_cmd "sed -i 's/^DELIVERY_MODE=.*/DELIVERY_MODE=relay/' .env"
    fi
    if grep -q "^SMTP_RELAY_HOST=$" .env 2>/dev/null; then
      run_cmd "sed -i 's/^SMTP_RELAY_HOST=.*/SMTP_RELAY_HOST=stalwart/' .env"
    fi
  fi
}

wait_for_health() {
  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[DRY-RUN] Wait for http://127.0.0.1:8080/api/v1/health"
    return 0
  fi

  echo "[*] Waiting for smtpilot backend to become healthy..."
  local i=0
  while [[ $i -lt 45 ]]; do
    if curl -fsS "http://127.0.0.1:8080/api/v1/health" >/dev/null 2>&1; then
      echo "[✓] Backend is healthy."
      return 0
    fi
    sleep 2
    i=$((i + 1))
  done
  echo "[!] Backend health check timed out; inspect logs with: docker compose logs -f backend"
}

detect_public_ip() {
  if [[ "$DRY_RUN" == "true" ]]; then
    echo "<SERVER_IP>"
    return
  fi
  local ip
  ip="$(curl -4 -fsS -m 5 https://api.ipify.org 2>/dev/null || hostname -I 2>/dev/null | awk '{print $1}' || echo '<SERVER_IP>')"
  echo "${ip:-<SERVER_IP>}"
}

echo "=========================================="
echo "  smtpilot Installer | Mode: ${MODE}"
echo "  Project Dir: ${PROJECT_DIR}"
echo "=========================================="

if [[ "$DRY_RUN" != "true" && "$EUID" -ne 0 ]]; then
  echo "Please run as root or with sudo." >&2
  exit 1
fi

prepare_env

if [[ "$MODE" == "full" ]]; then
  prepare_os_and_swap
  install_docker_ubuntu
  detect_port_80_conflict
fi

if [[ "$MODE" == "full" ]]; then
  configure_firewall
  if [[ "$BUILD_IMAGES" == "true" ]]; then
    echo "[*] Building and starting full smtpilot stack..."
    run_cmd "cd '$PROJECT_DIR' && docker compose up -d --build"
  else
    echo "[*] Pulling prebuilt images and starting full smtpilot stack..."
    run_cmd "cd '$PROJECT_DIR' && docker compose pull"
    run_cmd "cd '$PROJECT_DIR' && docker compose up -d --no-build"
  fi
  wait_for_health
  SERVER_IP="$(detect_public_ip)"
  cat <<DONE

==========================================
[✓] smtpilot is installed and running!
    Panel (Port ${PORT}): http://${SERVER_IP}:${PORT}
    Panel (HTTP)       : http://${SERVER_IP}

    Open the URL above in your browser to complete the 7-step Setup Wizard.
    SSL (HTTPS on port 443) will activate automatically when issued in Step 4!
==========================================
DONE
else
  if ! command -v docker >/dev/null 2>&1; then
    echo "Error: Docker is not installed. Use --mode full instead." >&2
    exit 1
  fi
  if [[ "$BUILD_IMAGES" == "true" ]]; then
    echo "[*] Building and starting smtpilot in app-only mode (bound to 127.0.0.1:${PORT})..."
    run_cmd "cd '$PROJECT_DIR' && docker compose -f docker-compose.yml -f docker-compose.app-only.yml up -d --build"
  else
    echo "[*] Pulling prebuilt images and starting smtpilot in app-only mode (bound to 127.0.0.1:${PORT})..."
    run_cmd "cd '$PROJECT_DIR' && docker compose -f docker-compose.yml -f docker-compose.app-only.yml pull"
    run_cmd "cd '$PROJECT_DIR' && docker compose -f docker-compose.yml -f docker-compose.app-only.yml up -d --no-build"
  fi
  wait_for_health
  cat <<NGINX

[✓] smtpilot containers are running on 127.0.0.1:${PORT}.
Add this block to your existing host Nginx server configuration:

  client_max_body_size 30M;

  location ^~ /.well-known/acme-challenge/ {
      proxy_pass http://127.0.0.1:${PORT};
      proxy_http_version 1.1;
      proxy_set_header Host \$host;
  }

  location / {
      proxy_pass http://127.0.0.1:${PORT};
      proxy_http_version 1.1;
      proxy_set_header Host \$host;
      proxy_set_header X-Real-IP \$remote_addr;
      proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
      proxy_set_header X-Forwarded-Proto \$scheme;
  }
NGINX
fi
