# راهنمای جامع نصب و راه‌اندازی `smtpilot` روی VPS خام (Ubuntu / Debian)

این مستند شامل **بررسی امکان‌سنجی اتوماسیون کامل در اسکریپت نصب**، **راهنمای گام‌به‌گام نصب روی سرور خام**، **نقشه راه ارتقای `scripts/install.sh`** و **دستورات نگهداری و عیب‌یابی** است.

---

## ۱. آیا قرار دادن کل فرایند در اسکریپت نصب شدنی است؟ (Feasibility Matrix)

**بله، بخش اصلی و سنگین فرایند (حدود ۹۰٪ کار)** کاملاً قابل خودکارسازی در `scripts/install.sh` است؛ اما **۳ مورد بیرونی** به دلیل اینکه خارج از سیستم‌عامل VPS قرار دارند، توسط کاربر در پنل ارائه‌دهنده VPS یا پنل DNS انجام می‌شوند.

### الف) کارهایی که ۱۰۰٪ در `scripts/install.sh` قابل خودکارسازی هستند
- به‌روزرسانی سیستم‌عامل (`apt-get update && apt-get upgrade -y`) و نصب بسته‌های پایه (`git`, `curl`, `ufw`, `dnsutils`, `ca-certificates`, `gnupg`).
- ساخت خودکار فضای **Swap** (مثلاً ۲ گیگابایت) در سرورهای با رم ۲ گیگابایت یا کمتر برای جلوگیری از خطای OOM هنگام کامپایل Rust.
- تنظیم Hostname سرور (مثلاً `mail.yourdomain.com`) و Timezone.
- پیکربندی فایروال UFW و باز کردن پورت‌های ضروری (`22, 80, 443, 25, 465, 587, 993, 995` و پورت پنل).
- نصب **Docker Engine** و **Docker Compose Plugin**.
- کلون یا آپدیت مخزن پروژه و ساخت خودکار `.env` با تولید رمزهای تصادفی امن (`JWT_SECRET` و `POSTGRES_PASSWORD`).
- اجرای `docker compose up -d --build` و بررسی سلامت سرویس‌ها (`/api/v1/health`).
- نصب و پیکربندی **Nginx** روی هاست به عنوان Reverse Proxy به همراه **Certbot** برای صدور گواهی SSL روی پورت‌های `80/443`.

### ب) ۳ موردی که خارج از VPS هستند و قابل اسکریپت‌نویسی نیستند
1. **باز کردن پورت خروجی `25` در پنل ارائه‌دهنده VPS:** بسیاری از ارائه‌دهندگان ابری (مثل Hetzner, DigitalOcean, Vultr, AWS) پورت خروجی `25` را به‌صورت پیش‌فرض مسدود می‌کنند و باید از طریق تیکت یا تنظیمات شبکه پنل آن‌ها باز شود.
2. **تنظیم رکورد rDNS / PTR:** نگاشت IP سرور به `mail.yourdomain.com` فقط از پنل شرکت ارائه‌دهنده VPS انجام می‌شود.
3. **ثبت رکوردهای DNS دامنه:** ثبت رکوردهای `A` اولیه (برای دامنه پنل و `mail.yourdomain.com`) و سپس رکوردهای `MX`، `SPF`، `DKIM`، `DMARC` و `BIMI` در پنل DNS (مثل Cloudflare یا ArvanCloud).

---

## ۲. پیش‌نیازهای قبل از شروع (VPS & DNS Prerequisites)

- **سیستم‌عامل پشتیبانی‌شده:** Ubuntu 22.04 LTS / 24.04 LTS یا Debian 12 (Bookworm).
- **حداقل سخت‌افزار پیشنهادی:**
  - `2 vCPU`، `2–4 GB RAM` و حداقل `20 GB SSD` (کامپایل Docker برای Rust به RAM کافی نیاز دارد؛ در سرور ۲ گیگابایتی حتماً Swap بسازید).
- **تست باز بودن پورت خروجی `25`:**
  ```bash
  nc -zv -w 5 gmail-smtp-in.l.google.com 25
  ```
  اگر خروجی `succeeded` بود، پورت ۲۵ باز است. در غیر این صورت قبل از ارسال ایمیل واقعی باید از پشتیبانی VPS درخواست باز کردن آن را بدهید.
- **تنظیم rDNS / PTR:** در پنل VPS، مقدار PTR آی‌پی سرور را روی `mail.yourdomain.com` تنظیم کنید.
- **ثبت رکوردهای `A` اولیه در DNS:**
  - `panel.yourdomain.com` (یا `yourdomain.com`) -> `<SERVER_IP>`
  - `mail.yourdomain.com` -> `<SERVER_IP>`
  - در صورت استفاده از Cloudflare، در مرحله صدور SSL تیک Proxy (ابر نارنجی) را موقتاً غیرفعال (`DNS Only`) کنید.

---

## ۳. مراحل نصب گام‌به‌گام روی VPS خام

### گام ۱: به‌روزرسانی سیستم، نصب ابزارها، Hostname و Swap
با کاربر `root` (یا کاربر دارای `sudo`) وارد سرور شوید:

```bash
sudo apt-get update && sudo apt-get upgrade -y
sudo apt-get install -y git curl ufw ca-certificates gnupg lsb-release dnsutils netcat-openbsd openssl
```

تنظیم Hostname سرور:
```bash
sudo hostnamectl set-hostname mail.yourdomain.com
```

**(پیشنهادی برای سرورهای با رم ۲ گیگابایت یا کمتر)** ساخت ۲ گیگابایت Swap:
```bash
sudo fallocate -l 2G /swapfile
sudo chmod 600 /swapfile
sudo mkswap /swapfile
sudo swapon /swapfile
echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
```

---

### گام ۲: پیکربندی فایروال (UFW)
قبل از فعال‌سازی UFW، حتماً پورت `22` (SSH) را باز کنید تا دسترسی قطع نشود:

```bash
sudo ufw allow 22/tcp
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw allow 25/tcp
sudo ufw allow 465/tcp
sudo ufw allow 587/tcp
sudo ufw allow 993/tcp
sudo ufw allow 995/tcp
sudo ufw --force enable
sudo ufw status
```
> اگر قصد دارید مستقیماً بدون Nginx به پورت `8088` وصل شوید، `sudo ufw allow 8088/tcp` را هم اضافه کنید. در حالت استفاده از Nginx (گام ۶) نیازی به باز کردن `8088` روی فایروال نیست.

---

### گام ۳: نصب Docker Engine و Docker Compose Plugin
*(نکته: اگر در گام ۵ از `scripts/install.sh --mode full` استفاده کنید، این مرحله به‌صورت خودکار انجام می‌شود.)*

```bash
sudo install -m 0755 -d /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg | sudo gpg --dearmor -o /etc/apt/keyrings/docker.gpg
sudo chmod a+r /etc/apt/keyrings/docker.gpg
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/ubuntu $(. /etc/os-release && echo "$VERSION_CODENAME") stable" | sudo tee /etc/apt/sources.list.d/docker.list > /dev/null
sudo apt-get update -y
sudo apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
sudo systemctl enable --now docker
```
*(در Debian به جای `ubuntu` در URL مخزن Docker از `debian` استفاده کنید.)*

---

### گام ۴: دریافت پروژه و تنظیم فایل `.env`
پروژه را در مسیر `/opt/smtpilot` (یا مسیر دلخواه) قرار دهید و `.env` را بسازید:

```bash
cd /opt
sudo git clone https://github.com/pourghadiriHossein/smtpilot.git smtpilot
cd /opt/smtpilot
cp .env.example .env
```

تولید کلید امن `JWT_SECRET` و رمز دیتابیس:
```bash
openssl rand -hex 32   # مقدار خروجی را برای JWT_SECRET استفاده کنید
openssl rand -hex 16   # مقدار خروجی را برای POSTGRES_PASSWORD استفاده کنید
```

فایل `.env` را باز کنید (`nano .env`) و مقادیر زیر را تنظیم کنید:
```env
APP_ENV=production
HTTP_HOST=0.0.0.0
HTTP_PORT=8080
FRONTEND_PORT=8088

JWT_SECRET=<OUTPUT_OF_OPENSSL_RAND_HEX_32>
JWT_TTL_SECS=604800

# خالی بگذارید تا مرحله ساخت Super Admin از طریق ویزارد وب انجام شود:
ADMIN_USERNAME=
ADMIN_EMAIL=
ADMIN_PASSWORD=

POSTGRES_DB=smtpilot
POSTGRES_USER=smtpilot
POSTGRES_PASSWORD=<STRONG_DB_PASSWORD>
DATABASE_URL=postgres://smtpilot:<STRONG_DB_PASSWORD>@postgres:5432/smtpilot
RUN_MIGRATIONS=true
SEED_DEMO_DATA=false

# اتصال به کانتینر Stalwart برای ارسال واقعی ایمیل:
DELIVERY_MODE=relay
SMTP_RELAY_HOST=stalwart
SMTP_RELAY_PORT=587
SMTP_RELAY_TLS=opportunistic
```

---

### گام ۵: اجرای اسکریپت نصب و بالا آوردن کانتینرها (با ایمیج‌های آماده `ghcr.io`)
اسکریپت `scripts/install.sh` به‌صورت پیش‌فرض ایمیج‌های آماده را از `ghcr.io` دانلود (`pull`) می‌کند تا نیازی به کامپایل Rust/Node روی VPS نباشد (در صورت نیاز به بیلد لوکال روی سرور، فلگ `--build` را اضافه کنید).

> **نکته برای مخزن/پکیج‌های `ghcr.io`:** پس از اولین اجرای موفق GitHub Actions (`.github/workflows/docker-publish.yml`)، در صفحه Packages گیت‌هاب خود دو پکیج `smtpilot-backend` و `smtpilot-frontend` را روی **Public** بگذارید (یا در VPS با یک PAT دستور `docker login ghcr.io -u pourghadiriHossein` را اجرا کنید).

- **حالت پیشنهادشده (با Nginx روی هاست برای SSL/HTTPS):**
  ```bash
  sudo bash scripts/install.sh --mode app-only --port 8088
  ```
  این دستور فرانت‌اند را فقط روی `127.0.0.1:8088` بایند می‌کند تا Nginx هاست روی پورت‌های `80/443` به آن متصل شود.

- **یا حالت کامل (بدون Nginx هاست، باز کردن پورت `8088` روی IP عمومی):**
  ```bash
  sudo bash scripts/install.sh --mode full --port 8088
  ```

بررسی وضعیت کانتینرها و سلامت بک‌اند:
```bash
docker compose ps
curl -fsS http://127.0.0.1:8080/api/v1/health
```

---

### گام ۶: تنظیم Nginx Reverse Proxy و SSL روی هاست (پورت‌های 80 / 443)
نصب Nginx و Certbot روی سیستم‌عامل میزبان:
```bash
sudo apt-get install -y nginx certbot python3-certbot-nginx
```

ایجاد فایل کانفیگ Nginx (`/etc/nginx/sites-available/smtpilot.conf`):
```nginx
server {
    listen 80;
    server_name panel.yourdomain.com;

    client_max_body_size 30M;

    location / {
        proxy_pass http://127.0.0.1:8088;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```
> **نکته:** مقدار `client_max_body_size 30M;` برای هماهنگی با محدودیت ۲۵ مگابایتی پیوست ایمیل در `smtpilot-api` ضروری است.

فعال‌سازی سایت و صدور گواهی Let's Encrypt:
```bash
sudo ln -s /etc/nginx/sites-available/smtpilot.conf /etc/nginx/sites-enabled/
sudo nginx -t && sudo systemctl reload nginx
sudo certbot --nginx -d panel.yourdomain.com --non-interactive --agree-tos -m admin@yourdomain.com --redirect
```

---

### گام ۷: تکمیل ویزارد ۷ مرحله‌ای راه‌اندازی در مرورگر
آدرس `https://panel.yourdomain.com` را در مرورگر باز کنید. سیستم در وضعیت اولیه قرار دارد و ویزارد به‌صورت خودکار نمایش داده می‌شود:

1. **Super Admin (`withoutSuperAdmin`):** نام کاربری، ایمیل و رمز عبور مدیر کل را ثبت کنید.
2. **Domain:** دامنه پنل و هاست‌نیم ایمیل (`mail.yourdomain.com`) را وارد کنید.
3. **DNS Verify:** رکوردهای DNS نمایش‌داده‌شده را در پنل DNS ثبت کرده و دکمه بررسی را بزنید.
4. **SSL:** وضعیت گواهی SSL را تأیید کنید.
5. **Storage:** فضای ذخیره‌سازی `local` یا `S3` (با تست زنده SigV4 `HEAD`) را انتخاب کنید.
6. **Mail / Port 25:** تست اتصال پورت ۲۵ و پیکربندی ارسال ایمیل را انجام دهید.
7. **Admin Email OTP:** کد تأیید ۱۰ دقیقه‌ای ارسال‌شده به ایمیل ادمین را وارد کنید تا وضعیت سرور به `active` تغییر یابد.

---

### گام ۸: دسترسی امن به پنل ادمین Stalwart
پنل ادمین Stalwart به دلایل امنیتی فقط روی `127.0.0.1:8089` در دسترس است. برای باز کردن آن روی سیستم خودتان از SSH Tunnel استفاده کنید:
```bash
ssh -L 8089:127.0.0.1:8089 root@<SERVER_IP>
```
سپس در مرورگر سیستم خودتان آدرس `http://localhost:8089` را باز کنید.

---

## ۴. نقشه راه یکپارچه‌سازی کامل در `scripts/install.sh` (All-in-One Installer Blueprint)

برای اینکه در آینده کل این فرایند با یک دستور اجرا شود، پایپ‌لاین پیشنهادی برای ارتقای `scripts/install.sh` به ترتیب زیر است:

1. **دریافت آرگومان‌ها:** `--mode <full|app-only>`, `--domain <FQDN>`, `--email <EMAIL>`, `--port <8088>`, `--swap <2G>`, `--dry-run`.
2. **آماده‌سازی سیستم‌عامل:** `apt-get update && apt-get upgrade -y`، نصب پیش‌نیازها، تنظیم Swap در صورت کمبود رم.
3. **تنظیم Hostname و UFW:** ست کردن `hostnamectl` (در صورت پاس دادن `--domain`) و باز کردن پورت‌های `22, 80, 443, 25, 465, 587, 993, 995`.
4. **نصب Docker Engine & Compose:** نصب خودکار در صورت نبودن.
5. **ساخت `.env` امن:** تولید خودکار `JWT_SECRET` و `POSTGRES_PASSWORD` (همگام با `DATABASE_URL`) و خالی گذاشتن `ADMIN_*` برای فعال ماندن ویزارد `withoutSuperAdmin`.
6. **بیلد و اجرای Stack + Health Check:** اجرای `docker compose up -d --build` و انتظار تا پاسخ `200 OK` از `/api/v1/health`.
7. **پیکربندی خودکار Nginx + Certbot (در صورت دادن `--domain` و `--email`):** ساخت فایل VirtualHost، فعال‌سازی و اجرای `certbot --nginx`.

### وضعیت اصلاحات `docker-compose.yml` و `Dockerfile` (انجام‌شده)
۴ مورد کلیدی زیر برای نصب آماده روی VPS در فایل‌های پروژه اعمال شده‌اند:
1. **`docker-compose.yml` (سرویس `backend`):** متغیرهای `APP_ENV`، `JWT_SECRET`، `JWT_TTL_SECS` و `MEDIA_LOCAL_DIR` به `environment` اضافه شدند.
2. **`docker-compose.yml` (سرویس `backend`):** مقادیر پیش‌فرض `ADMIN_USERNAME`، `ADMIN_EMAIL` و `ADMIN_PASSWORD` خالی شدند تا در نصب تازه، مرحله اول ویزارد (`withoutSuperAdmin`) اجرا شود.
3. **`docker-compose.yml` (Volumes):** دو Volume پایدار `smtpilot_media_data:/app/storage/media` و `smtpilot_letsencrypt:/etc/letsencrypt` به `backend` مانت شدند.
4. **`backend/Dockerfile` & `frontend/nginx.conf`:** بسته‌های `openssl` و `certbot` به ایمیج نهایی بک‌اند و `client_max_body_size 30M;` به Nginx اضافه شدند.

---

## ۵. نگهداری، بکاپ و عیب‌یابی سریع

- **مشاهده لاگ سرویس‌ها:**
  ```bash
  docker compose logs -f backend
  docker compose logs -f stalwart
  ```
- **بکاپ دستی دیتابیس PostgreSQL:**
  ```bash
  docker exec smtpilot-postgres pg_dump -U smtpilot smtpilot > backup_$(date +%F).sql
  ```
- **آپدیت پروژه روی سرور:**
  ```bash
  cd /opt/smtpilot
  git pull
  docker compose pull && docker compose up -d --no-build
  ```
- **باز کردن قفل Host Enforcement (در صورت تغییر دامنه یا قفل شدن دسترسی):**
  ```bash
  docker exec -it smtpilot-backend smtpilot-api reset-host-lock
  ```
