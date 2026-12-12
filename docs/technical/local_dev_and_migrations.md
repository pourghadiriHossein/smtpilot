# 🛠️ اجرای پروژه در محیط لوکال و مدیریت Migrationها

این راهنما نحوهٔ اجرای دستی **Migration**ها (از جمله `migrate-fresh` و `seed`) و اجرای پروژه در **محیط لوکال (توسعه)** را توضیح می‌دهد.

---

## ۱. اجرای Migration و Seed دیتابیس

باینری `smtpilot-api` فایل `.env` ریشهٔ پروژه را به صورت خودکار می‌خواند (بدون بازنویسی متغیرهایی که از قبل در Shell تنظیم شده‌اند) و در دستورات `migrate`، `migrate-fresh`، `seed` و `serve` در صورت وجود نداشتن دیتابیسِ مشخص‌شده در `DATABASE_URL`، آن را به صورت خودکار می‌سازد. دستورات CLI زیر پشتیبانی می‌شوند:

### با استفاده از `Makefile` (پیشنهادی)
```bash
# اجرای migrationهای در انتظار
make migrate

# پاک کردن کامل schema public، بازسازی آن و اجرای تمام migrationها از صفر
make migrate-fresh

# همانند بالا + درج داده‌های دمو پس از migration
make migrate-fresh-seed

# درج داده‌های دمو (فقط در صورتی که جدول tenants خالی باشد)
make seed

# استخراج فایل‌های endpoints.json و permissions.json در backend/registries/
make extract-registries
```

### اجرای مستقیم با `cargo run`
```bash
cd backend

cargo run -p smtpilot-api -- migrate
cargo run -p smtpilot-api -- migrate-fresh
cargo run -p smtpilot-api -- migrate-fresh --seed
cargo run -p smtpilot-api -- seed
```

> [!WARNING]
> دستور `migrate-fresh` تمام داده‌ها و جداول موجود در `public` schema را حذف می‌کند. در صورتی که `APP_ENV=production` باشد، اجرای این دستور به صورت پیش‌فرض مسدود می‌شود و برای اجرا حتماً باید فلگ `--force` را اضافه کنید:
> ```bash
> cargo run -p smtpilot-api -- migrate-fresh --force
> ```

---

## ۲. اجرای پروژه در محیط لوکال و مشاهدهٔ پنل

### گام ۱: راه‌اندازی دیتابیس لوکال
اگر دیتابیس لوکال ندارید، می‌توانید با یک دستور یک کانتینر PostgreSQL روی پورت `5433` (برای جلوگیری از تداخل با پورت پیش‌فرض `5432`) بالا بیاورید:
```bash
make dev-db
```

### گام ۲: تنظیم فایل `.env`
فایل `.env` را از روی `.env.example` بسازید (اگر وجود ندارد) و مقدار `DATABASE_URL` را به دیتابیس لوکال خود متصل کنید (مثلاً روی پورت `5433`):
```env
APP_ENV=development
DATABASE_URL=postgres://smtpilot:smtpilot_secret_password@127.0.0.1:5433/smtpilot
SEED_DEMO_DATA=true
```
سپس migration و داده‌های اولیه را اجرا کنید:
```bash
make migrate-fresh-seed
```

یا اگر می‌خواهید بدون طی کردن دستی مراحل ویزارد وب، کل راه‌اندازی اولیه سرور (`ADMIN_*`، دامنه `example.com`، تایید خودکار DNS و ایمیل، رد کردن SSL و پورت ۲۵ و تنظیم خودکار `s3` از روی `MEDIA_DISK=s3` یا `local`) در دیتابیس پر شود و مستقیماً وارد پنل شوید:
```bash
make local-setup
# یا مستقیماً:
bash scripts/local-setup.sh
```

### گام ۳: اجرای همزمان Backend و Frontend
```bash
make dev
```
این دستور اسکریپت `scripts/dev.sh` را اجرا می‌کند که `smtpilot-api` و سرور توسعهٔ Vite را همزمان بالا می‌آورد.

اگر مایل به اجرای جداگانه در دو ترمینال هستید:
```bash
# ترمینال ۱ (Backend)
make dev-backend

# ترمینال ۲ (Frontend)
make dev-frontend
```

### آدرس‌های مشاهده در مرورگر
- **داشبورد و پنل مدیریت (Frontend):** `http://localhost:5173`
- **بررسی سلامت API (Backend):** `http://localhost:8080/api/v1/health`

*(سرور Vite درخواست‌های `/api/*` را به صورت خودکار به `http://localhost:8080` پروکسی می‌کند.)*

---

## ۳. اجرای کامل با Docker Compose

برای اجرای کل استک (PostgreSQL + Backend + Nginx/Frontend) با یک دستور:
```bash
docker compose up -d --build
```
- **پنل وب:** `http://localhost:8088`
- **توقف سرویس‌ها:** `docker compose down`
