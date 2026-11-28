#!/usr/bin/env bash
set -euo pipefail

# smtpilot Local Development Launcher
# Starts backend (Axum on :8080) and frontend (Vite on :5173) together.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

# Load .env without overriding variables already exported in the shell.
if [[ -f "${PROJECT_DIR}/.env" ]]; then
  while IFS= read -r line || [[ -n "$line" ]]; do
    [[ -z "$line" || "$line" =~ ^[[:space:]]*# ]] && continue
    if [[ "$line" =~ ^([A-Za-z_][A-Za-z0-9_]*)=(.*)$ ]]; then
      key="${BASH_REMATCH[1]}"
      val="${BASH_REMATCH[2]}"
      val="${val%\"}"
      val="${val#\"}"
      val="${val%\'}"
      val="${val#\'}"
      if [[ -z "${!key+x}" ]]; then
        export "${key}=${val}"
      fi
    fi
  done < "${PROJECT_DIR}/.env"
fi

if [[ -z "${DATABASE_URL:-}" ]]; then
  echo "Error: DATABASE_URL is not set." >&2
  echo "Create .env from .env.example or run 'make dev-db' and export DATABASE_URL=postgres://smtpilot:smtpilot_secret_password@127.0.0.1:5433/smtpilot" >&2
  exit 1
fi

if [[ ! -d "${PROJECT_DIR}/frontend/node_modules" ]]; then
  echo "[*] Installing frontend dependencies..."
  (cd "${PROJECT_DIR}/frontend" && npm install)
fi

BACK_PID=""
FRONT_PID=""

cleanup() {
  if [[ -n "$BACK_PID" ]] && kill -0 "$BACK_PID" 2>/dev/null; then
    kill "$BACK_PID" 2>/dev/null || true
  fi
  if [[ -n "$FRONT_PID" ]] && kill -0 "$FRONT_PID" 2>/dev/null; then
    kill "$FRONT_PID" 2>/dev/null || true
  fi
}

trap cleanup EXIT INT TERM

(cd "${PROJECT_DIR}/backend" && cargo run -p smtpilot-api) &
BACK_PID=$!

(cd "${PROJECT_DIR}/frontend" && npm run dev) &
FRONT_PID=$!

echo "=========================================="
echo "  smtpilot Local Dev Running"
echo "  Frontend: http://localhost:5173"
echo "  Backend : http://localhost:${HTTP_PORT:-8080}/api/v1/health"
echo "=========================================="

wait -n "$BACK_PID" "$FRONT_PID"
