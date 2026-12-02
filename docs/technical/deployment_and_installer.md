# 🐳 معماری Docker و اسکریپت نصب اوبونتو (`scripts/install.sh`)

## ۱. سرویس‌های Docker Compose

- **`postgres` (`postgres:16-alpine`):** دیتابیس اصلی؛ مهاجرت‌ها توسط خود سرویس `backend` در زمان راه‌اندازی (`RUN_MIGRATIONS=true`) با `sqlx::migrate!` اجرا می‌شوند (دیگر از `/docker-entrypoint-initdb.d` استفاده نمی‌شود).
- **`backend` (`backend/Dockerfile`):** بیلد چندمرحله‌ای Rust (`rust:1-bookworm` با `Cargo.lock` و `migrations/` -> `debian:bookworm-slim` همراه با `dnsutils` برای اجرای `dig` زنده در Watchdog). متغیرهای جدید: `DATABASE_URL` (اجباری)، `DATABASE_MIGRATION_URL` (اختیاری برای اتصال مستقیم هنگام استفاده از PgBouncer)، `PGBOUNCER_MODE` (پیش‌فرض `false`؛ غیرفعال‌سازی prepared statement cache)، `DATABASE_MAX_CONNECTIONS` (پیش‌فرض `10`)، `RUN_MIGRATIONS` (پیش‌فرض `true`) و `SEED_DEMO_DATA` (پیش‌فرض `false`). جزئیات بیشتر در [query_and_result_builder.md](./query_and_result_builder.md).
- **`frontend` (`frontend/Dockerfile`):** بیلد چندمرحله‌ای Vite/React (`node:22-alpine` -> `nginx:alpine`) با Reverse Proxy داخلی روی `/api/` به `backend:8080`.
- **`stalwart` (`stalwartlabs/mail-server:latest`):** میل‌سرور واقعی برای ارسال/دریافت SMTP/IMAP/POP3 روی پورت‌های `25, 465, 587, 993, 995` (و پنل ادمین روی `127.0.0.1:8089`). برای اتصال `backend` به آن در محیط Docker کافی است `DELIVERY_MODE=relay` و `SMTP_RELAY_HOST=stalwart` تنظیم شود.

## ۲. حالت‌های نصب `scripts/install.sh`

1. **حالت کامل (`--mode full`):**
   - مناسب برای سرور خام اوبونتو/دبیان.
   - نصب خودکار Docker Engine و Docker Compose Plugin، افزودن کاربر به گروه `docker`، باز کردن پورت‌های ضروری در UFW (`22, 80, 443, 25, 465, 587, 993, 995, FRONTEND_PORT`) و اجرای `docker compose up -d --build`.
2. **حالت App-Only (`--mode app-only --port 8088`):**
   - مناسب برای سرورهایی که از قبل Docker و Nginx دارند.
   - با استفاده از فایل `docker-compose.app-only.yml` فرانت‌اند را صرفاً روی `127.0.0.1:8088` بایند می‌کند تا Nginx میزبان بدون تداخل پورت `80/443` به آن Proxy بزند.

## ۳. اجرای Migrationها به صورت دستی و توسعهٔ لوکال

برای اجرای دستی `migrate`، `migrate-fresh`، `seed` و اجرای همزمان Backend + Frontend در محیط لوکال (`make dev`)، به راهنمای [local_dev_and_migrations.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/technical/local_dev_and_migrations.md) مراجعه کنید.
