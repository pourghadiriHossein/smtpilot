#!/usr/bin/env bash
set -euo pipefail

# smtpilot Local Development Database Setup
# Populates all initial server wizard steps in the database so you can access the panel immediately:
# - Super Admin from ADMIN_USERNAME / ADMIN_EMAIL / ADMIN_PASSWORD (fake email verified)
# - Domain example.com, mail.example.com, IPv4 127.0.0.1 (DNS records marked verified without lookup)
# - otp-pool + 127.0.0.1 SendingIp + noreply@example.com
# - Storage disk set to S3 (using AWS_*/S3_* env vars) when MEDIA_DISK=s3, otherwise local
# - Skips SSL & port 25 verification and activates server immediately

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

if [[ -f "${PROJECT_DIR}/.env" ]]; then
  while IFS=$'\t' read -r key val; do
    [[ -z "$key" ]] && continue
    if [[ -z "${!key+x}" ]]; then
      export "${key}=${val}"
    fi
  done < <(python3 -c '
import pathlib, re
env_path = pathlib.Path("'"${PROJECT_DIR}"'") / ".env"
for raw in env_path.read_text(encoding="utf-8").splitlines():
    line = raw.strip()
    if not line or line.startswith("#"):
        continue
    m = re.match(r"^([A-Za-z_][A-Za-z0-9_]*)=(.*)$", line)
    if not m:
        continue
    key, val = m.group(1), m.group(2).strip()
    if len(val) >= 2 and val[0] == val[-1] and val[0] in ("\"", "\x27"):
        val = val[1:-1]
    else:
        # Strip inline # comment when outside quotes, then strip wrapping quotes
        in_quote = None
        cleaned = []
        for ch in val:
            if ch in ("\"", "\x27") and in_quote is None:
                in_quote = ch
                cleaned.append(ch)
            elif ch == in_quote:
                in_quote = None
                cleaned.append(ch)
            elif ch == "#" and in_quote is None:
                break
            else:
                cleaned.append(ch)
        val = "".join(cleaned).strip()
        if len(val) >= 2 and val[0] == val[-1] and val[0] in ("\"", "\x27"):
            val = val[1:-1]
    print(f"{key}\t{val}")
')
fi

if [[ -z "${DATABASE_URL:-}" ]]; then
  echo "Error: DATABASE_URL is not set." >&2
  echo "Create .env from .env.example or run 'make dev-db' first." >&2
  exit 1
fi

cd "${PROJECT_DIR}/backend"
exec cargo run -p smtpilot-api -- local-setup "$@"
