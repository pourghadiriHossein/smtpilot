# راهنمای جامع نصب و راه‌اندازی `smtpilot` روی VPS خام (مدل Coolify)

در معماری جدید، نصب `smtpilot` روی VPS خام دقیقاً شبیه **Coolify** انجام می‌شود: شما فقط **یک دستور** روی سرور خام اجرا می‌کنید؛ اسکریپت تمام پیش‌نیازها (OS، Swap، Docker، Mirror، UFW و `.env`) را آماده می‌کند، سرویس‌ها را بالا می‌آورد و در پایان آدرس `http://<SERVER_IP>:8088` (و `http://<SERVER_IP>`) را به شما می‌دهد. از آنجا به بعد **تمام مراحل از جمله صدور SSL و فعال‌سازی HTTPS روی پورت ۴۴۳** به‌صورت خودکار از داخل **ویزارد ۷ مرحله‌ای پنل** انجام می‌شود — **بدون نیاز به نصب دستی Nginx یا اجرای Certbot روی هاست**.

---

## ۱. پیش‌نیازهای بیرونی (خارج از سیستم‌عامل VPS)

این ۳ مورد در پنل ارائه‌دهنده VPS یا پنل DNS انجام می‌شوند:
1. **باز بودن پورت خروجی `25`:** در پنل ارائه‌دهنده VPS مطمئن شوید پورت `25` باز است (تست: `nc -zv -w 5 gmail-smtp-in.l.google.com 25`).
2. **تنظیم rDNS / PTR:** در پنل VPS، مقدار PTR آی‌پی سرور را روی `mail.yourdomain.com` تنظیم کنید.
3. **ثبت رکورد `A` اولیه در DNS:**
   - `yourdomain.com` (یا `panel.yourdomain.com`) -> `<SERVER_IP>`
   - `mail.yourdomain.com` -> `<SERVER_IP>`
   - *(اگر از Cloudflare استفاده می‌کنید، در زمان صدور SSL تیک Proxy / ابر نارنجی را موقتاً خاموش کنید.)*
4. **سرورهای با رم کم (`<= 2 GB RAM`) و Swap:** اسکریپت `scripts/install.sh` (در حالت پیش‌فرض `--mode full`) اگر رم سرور ۲ گیگابایت یا کمتر باشد و Swap فعال نباشد، به‌صورت خودکار ۲ گیگابایت `/swapfile` می‌سازد. در صورتی که از `--mode app-only` استفاده می‌کنید یا می‌خواهید قبل از نصب (به‌خصوص هنگام استفاده از `--build`) دستی Swap بسازید، اجرا کنید:
   ```bash
   sudo fallocate -l 2G /swapfile && sudo chmod 600 /swapfile && sudo mkswap /swapfile && sudo swapon /swapfile
   echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
   ```

---

## ۲. نصب تک‌دستوری روی VPS خام (Ubuntu 22.04/24.04 یا Debian 12)

وارد سرور شوید و این دستورات را اجرا کنید:

```bash
sudo apt-get update && sudo apt-get install -y git
cd /opt
sudo git clone https://github.com/pourghadiriHossein/smtpilot.git smtpilot
cd /opt/smtpilot
sudo bash scripts/install.sh
```

### اسکریپت `scripts/install.sh` چه کارهایی را به‌صورت خودکار انجام می‌دهد؟
1. **به‌روزرسانی سیستم‌عامل و ابزارهای پایه:** نصب `ca-certificates`، `curl`، `ufw`، `dnsutils` و `openssl`.
2. **ساخت خودکار Swap:** اگر رم سرور ۲ گیگابایت یا کمتر باشد و Swap فعال نباشد، یک Swapfile ۲ گیگابایتی می‌سازد.
3. **نصب هوشمند Docker (با Skip در صورت نصب بودن):**
   - اگر Docker از قبل نصب باشد، مرحله نصب را رد می‌کند.
   - اگر مخزن `download.docker.com` در دسترس نباشد (خطای `403`)، خودکار از `docker.io` + `docker-compose-v2` نصب می‌کند.
   - اگر Docker Hub در دسترس نباشد، خودکار میرور `https://docker.arvancloud.ir` را در `/etc/docker/daemon.json` تنظیم می‌کند.
4. **تشخیص خودکار وب‌سرور میزبان:** اگر از قبل Nginx/Apache/Caddy روی پورت `80` هاست فعال باشد، برای جلوگیری از تداخل به‌صورت خودکار به حالت `--mode app-only` (بایند روی `127.0.0.1:8088`) سوئیچ می‌کند و بلوک Nginx آماده را چاپ می‌کند.
5. **تنظیم فایروال UFW:** باز کردن پورت‌های `22, 80, 443, 25, 465, 587, 993, 995` و `8088`.
6. **تولید خودکار `.env` امن:** ساخت `.env` از روی `.env.example`، تولید `JWT_SECRET` و `POSTGRES_PASSWORD` تصادفی امن، فعال‌سازی `DELIVERY_MODE=relay` روی `stalwart` و خالی گذاشتن `ADMIN_*` برای ویزارد وب.
7. **دریافت ایمیج‌های آماده از `ghcr.io` و بررسی سلامت:** کانتینرها را بدون نیاز به کامپایل Rust/Node بالا می‌آورد و پس از آماده شدن `/api/v1/health`، آدرس دسترسی را نمایش می‌دهد:
   - `http://<SERVER_IP>:8088`
   - `http://<SERVER_IP>`

---

## ۳. تکمیل ویزارد ۷ مرحله‌ای و فعال‌سازی خودکار HTTPS

آدرس `http://<SERVER_IP>:8088` را در مرورگر باز کنید و مراحل ویزارد را جلو بروید:

1. **ساخت سوپرادمین (`withoutSuperAdmin`):** نام کاربری، ایمیل و رمز عبور مدیر کل را ثبت کنید.
2. **دامنه و IP سرور:** دامنه پنل (مثلاً `backupservice.top`) و هاست‌نیم ایمیل (`mail.backupservice.top`) را ثبت کنید.
3. **تنظیم و بررسی DNS:** رکوردهای نمایش‌داده‌شده را در پنل DNS ثبت کرده و دکمه بررسی DNS را بزنید.
4. **صدور SSL (خودکار):** ایمیل Certbot را وارد کرده و دکمه **دریافت SSL با Certbot** را بزنید:
   - کانتینر `frontend` درخواست `/.well-known/acme-challenge/` را مستقیم به `certbot --standalone` داخل `backend` هدایت می‌کند.
   - به محض صدور گواهی در Volume مشترک `/etc/letsencrypt`، واچر داخلی `frontend` کانفیگ HTTPS (پورت `443`) را تولید و Nginx را Reload می‌کند.
   - از این لحظه به بعد پنل روی `https://<YOUR_DOMAIN>` در دسترس است.
5. **فضای ذخیره‌سازی:** انتخاب `local` یا `S3` (با تست زنده SigV4).
6. **تایید ایمیل و پورت ۲۵:** بررسی باز بودن پورت ۲۵ و سلامت IP.
7. **تایید ایمیل ادمین:** وارد کردن کد OTP ده دقیقه‌ای برای فعال‌سازی کامل سرور (`active`).

---

## ۴. دسترسی امن به پنل ادمین Stalwart
پنل ادمین Stalwart به دلایل امنیتی فقط روی `127.0.0.1:8089` بایند شده است. برای باز کردن آن روی سیستم خودتان:
```bash
ssh -L 8089:127.0.0.1:8089 root@<SERVER_IP>
```
سپس در مرورگر سیستم خودتان `http://localhost:8089` را باز کنید.

---

## ۵. نگهداری، بکاپ و آپدیت سریع

- **مشاهده لاگ سرویس‌ها:**
  ```bash
  docker compose logs -f backend
  docker compose logs -f frontend
  docker compose logs -f stalwart
  ```
- **آپدیت پروژه روی سرور (در چند ثانیه با ایمیج‌های آماده):**
  ```bash
  cd /opt/smtpilot
  git pull
  docker compose pull && docker compose up -d --no-build
  ```
- **بکاپ دستی دیتابیس PostgreSQL:**
  ```bash
  docker exec smtpilot-postgres pg_dump -U smtpilot smtpilot > backup_$(date +%F).sql
  ```
- **باز کردن قفل Host Enforcement (در صورت نیاز):**
  ```bash
  docker exec -it smtpilot-backend smtpilot-api reset-host-lock
  ```
