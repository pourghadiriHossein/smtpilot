# 🐳 معماری Docker و اسکریپت نصب اوبونتو (`scripts/install.sh`)

> **راهنمای گام‌به‌گام VPS خام:** برای مراحل کامل نصب از صفر روی سرور خام Ubuntu/Debian (شامل پیش‌نیازهای DNS/PTR، تنظیم `.env`، راه‌اندازی Nginx + SSL و ویزارد ۷ مرحله‌ای)، مستند [vps_installation_guide.md](./vps_installation_guide.md) را مطالعه کنید.

## ۱. سرویس‌های Docker Compose

- **`postgres` (`postgres:16-alpine`):** دیتابیس اصلی؛ مهاجرت‌ها توسط خود سرویس `backend` در زمان راه‌اندازی (`RUN_MIGRATIONS=true`) با `sqlx::migrate!` اجرا می‌شوند (دیگر از `/docker-entrypoint-initdb.d` استفاده نمی‌شود).
- **`backend` (`ghcr.io/pourghadirihossein/smtpilot-backend:latest` / `backend/Dockerfile`):** بیلد چندمرحله‌ای Rust (`rust:1-bookworm` با `Cargo.lock` و `migrations/` -> `debian:bookworm-slim` همراه با `dnsutils`, `openssl`, `certbot` و Volumeهای `smtpilot_media_data` و `smtpilot_letsencrypt`). متغیرهای کلیدی: `JWT_SECRET`، `MEDIA_LOCAL_DIR`، `DATABASE_URL` (اجباری)، `DATABASE_MIGRATION_URL` (اختیاری برای اتصال مستقیم هنگام استفاده از PgBouncer)، `PGBOUNCER_MODE` (پیش‌فرض `false`؛ غیرفعال‌سازی prepared statement cache)، `DATABASE_MAX_CONNECTIONS` (پیش‌فرض `10`)، `RUN_MIGRATIONS` (پیش‌فرض `true`) و `SEED_DEMO_DATA` (پیش‌فرض `false`). جزئیات بیشتر در [query_and_result_builder.md](./query_and_result_builder.md).
- **`frontend` (`ghcr.io/pourghadirihossein/smtpilot-frontend:latest` / `frontend/Dockerfile`):** بیلد چندمرحله‌ای Vite/React (`node:22-alpine` -> `nginx:alpine`) با Reverse Proxy داخلی روی `/api/` به `backend:8080`، هدایت `/.well-known/acme-challenge/` به `backend:80`، `client_max_body_size 30M`، و واچر داخلی `docker-entrypoint-ssl.sh` برای فعال‌سازی خودکار HTTPS روی پورت `443` پس از صدور گواهی در ویزارد.
- **`stalwart` (`ghcr.io/stalwartlabs/stalwart:latest`):** میل‌سرور واقعی برای ارسال/دریافت SMTP/IMAP/POP3 روی پورت‌های `25, 465, 587, 993, 995` (و پنل ادمین روی `127.0.0.1:8089`). برای اتصال `backend` به آن در محیط Docker کافی است `DELIVERY_MODE=relay` و `SMTP_RELAY_HOST=stalwart` تنظیم شود.

> **انتشار خودکار ایمیج‌ها (`.github/workflows/docker-publish.yml`):** با هر Push به شاخه‌های `main`، `master`، `dev` یا تگ `v*`، ایمیج‌های `backend` و `frontend` در GitHub Actions بیلد و روی `ghcr.io` منتشر می‌شوند. اسکریپت `scripts/install.sh` به‌صورت پیش‌فرض از همین ایمیج‌های آماده (`pull` + `up -d --no-build`) استفاده می‌کند تا در VPSهای بدون دسترسی مستقیم به `crates.io`/`deb.debian.org` نصب در چند ثانیه انجام شود (برای بیلد محلی فلگ `--build` را بدهید).

## ۲. حالت‌های نصب `scripts/install.sh`

1. **حالت کامل (`--mode full` - پیش‌فرض، مدل Coolify):**
   - مناسب برای سرور خام اوبونتو/دبیان.
   - نصب خودکار بسته‌های پایه و Swap (در صورت کمبود رم)، نصب Docker (با Skip در صورت نصب بودن و fallback به `docker.io` + تنظیم میرور در صورت نیاز)، باز کردن پورت‌های ضروری در UFW (`22, 80, 443, 25, 465, 587, 993, 995, FRONTEND_PORT`)، تولید `.env` امن، و اجرای کانتینرها روی پورت‌های `80/443` و `FRONTEND_PORT` (`8088`). اگر از قبل وب‌سرور میزبان روی پورت `80` فعال باشد، به‌طور خودکار به حالت `app-only` سوئیچ می‌کند.
2. **حالت App-Only (`--mode app-only --port 8088`):**
   - مناسب برای سرورهایی که از قبل Docker و Nginx دارند.
   - با استفاده از فایل `docker-compose.app-only.yml` فرانت‌اند را صرفاً روی `127.0.0.1:8088` بایند می‌کند تا Nginx میزبان بدون تداخل پورت `80/443` به آن Proxy بزند.

## ۳. اجرای Migrationها به صورت دستی و توسعهٔ لوکال

برای اجرای دستی `migrate`، `migrate-fresh`، `seed` و اجرای همزمان Backend + Frontend در محیط لوکال (`make dev`)، به راهنمای [local_dev_and_migrations.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/local_dev_and_migrations.md) مراجعه کنید.
