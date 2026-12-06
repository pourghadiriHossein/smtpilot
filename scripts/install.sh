#!/usr/bin/env bash
set -euo pipefail

# smtpilot Ubuntu/Debian Installer
# Supports two modes:
#   --mode full     : Installs Docker Engine + Compose plugin, configures UFW & permissions, builds & starts stack
#   --mode app-only : Assumes Docker & Nginx are already installed; binds app to 127.0.0.1:<PORT>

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
                             full     : Install Docker, configure firewall/supervisor policy, build & start
                             app-only : Docker & Nginx already exist; run containers on 127.0.0.1:<port>
  --port <PORT>            Host port for frontend (default: 8088)
  --build                  Build images locally instead of pulling prebuilt ghcr.io images
  --dry-run                Print commands without executing them
  -h, --help               Show this help message

Examples:
  sudo bash scripts/install.sh --mode full
  sudo bash scripts/install.sh --mode app-only --port 8088
  sudo bash scripts/install.sh --mode app-only --port 8088 --build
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

install_docker_ubuntu() {
  if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
    echo "[✓] Docker and Docker Compose plugin are already installed."
    return 0
  fi

  echo "[*] Installing Docker Engine & Compose plugin..."
  run_cmd "apt-get update -y"
  run_cmd "apt-get install -y ca-certificates curl gnupg lsb-release ufw"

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

  if [[ -n "${SUDO_USER:-}" ]]; then
    run_cmd "usermod -aG docker ${SUDO_USER}"
  fi
}

configure_firewall() {
  if command -v ufw >/dev/null 2>&1; then
    echo "[*] Configuring UFW rules (SSH 22, HTTP 80, HTTPS 443, SMTP 25/587, Panel ${PORT})..."
    run_cmd "ufw allow 22/tcp"
    run_cmd "ufw allow 80/tcp"
    run_cmd "ufw allow 443/tcp"
    run_cmd "ufw allow 25/tcp"
    run_cmd "ufw allow 465/tcp"
    run_cmd "ufw allow 587/tcp"
    run_cmd "ufw allow 993/tcp"
    run_cmd "ufw allow 995/tcp"
    run_cmd "ufw allow ${PORT}/tcp"
  fi
}

prepare_env() {
  cd "$PROJECT_DIR"
  if [[ ! -f ".env" ]]; then
    echo "[*] Creating .env from .env.example..."
    run_cmd "cp .env.example .env"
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
  install_docker_ubuntu
  configure_firewall
  if [[ "$BUILD_IMAGES" == "true" ]]; then
    echo "[*] Building and starting full smtpilot stack..."
    run_cmd "cd '$PROJECT_DIR' && docker compose up -d --build"
  else
    echo "[*] Pulling prebuilt images and starting full smtpilot stack..."
    run_cmd "cd '$PROJECT_DIR' && docker compose pull"
    run_cmd "cd '$PROJECT_DIR' && docker compose up -d --no-build"
  fi
  echo "[✓] smtpilot is running on http://<SERVER_IP>:${PORT}"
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
  cat <<NGINX

[✓] smtpilot containers are running on 127.0.0.1:${PORT}.
Add this block to your existing Nginx server configuration:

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
