# 📜 تاریخچه تصمیمات: زیرساخت ایمیل سرور (`server_domains`, `server_mail_accounts`, `server_mail_logs`)

## 📅 2026-12-08 — جداسازی کامل دامنه و اکانت ایمیل سرور از مشتریان + BIMI و `accept_replies`
- **درخواست:** خروج دامنه اصلی سرور، رکوردهای DNS و اکانت سیستمی `noreply@<domain>` از حساب کاربری ادمین به جداول مستقل (`server_domains`, `server_domain_dns_records`, `server_mail_accounts`, `server_mail_logs`)، جلوگیری از ثبت دامنه اصلی سرور توسط کاربران، افزودن فیلد `accept_replies` برای اکانت‌های یک‌طرفه، ایجاد زیرمنوهای تنظیمات سرور در پنل ادمین (با دامنه سرور فقط‌خواندنی)، و تبدیل `favicon.svg` به لوگوی استاندارد BIMI برای دامنه سرور.
- **تغییرات:**
  - **دیتابیس:** مایگریشن `20261208000001_CreateServerMailTablesAndAcceptReplies.sql` جداول `server_domains`، `server_domain_dns_records`، `server_mail_accounts` و `server_mail_logs` را ایجاد و ستون `accept_replies` را به `mail_accounts` و `server_mail_accounts` اضافه کرد، و مایگریشن `20261208000002_FixServerDnsTypeAndSslStatusConstraints.sql` قیدهای `chk_server_dns_type` و `chk_server_domains_ssl_status` را با مقادیر حروف کوچک `DnsRecordType` و وضعیت‌های `ServerSslStatus` هم‌تراز نمود.
  - **دامنه و زیرساخت:** موجودیت‌ها و Traitهای مخازن جدید در `smtpilot-domain`، پیاده‌سازی در `PgStore` (`postgres/server_mail.rs`) و `InMemoryStore`، و افزودن هدرهای RFC 3834 (`Auto-Submitted: auto-generated` و `Precedence: bulk`) هنگام `!accept_replies` در `mime_dkim.rs`.
  - **کاربردی و API:** ایجاد `ServerMailService`، مهاجرت `ServerService` و `AuthService` به استفاده از جداول سرور، مسدودسازی ثبت دامنه سرور توسط کاربران با خطای `422` در `ManagedDomainService`، و ثبت ۸ اندپوینت جدید زیر `/api/v1/server/...` در `controllers/server.rs` (استخراج رجیستری به `100` اندپوینت و `67` مجوز).
  - **BIMI سرور:** ساخت فایل `frontend/public/bimi-logo.svg` مطابق استاندارد SVG Tiny 1.2 Portable/Secure از روی `favicon.svg` و تولید خودکار رکورد `default._bimi.<domain>` (`TXT`) در `ServerMailService::provision_server_domain`.
  - **فرانت‌اند:** افزودن `ServerMailPanel.tsx` و زیرمنوی بازشونده تنظیمات سرور در `AdminDashboard.tsx` (دامنه سرور فقط‌خواندنی با بررسی مجدد و خروجی DNS، مدیریت اکانت‌های سرور و ارسال/لاگ ایمیل سرور) و افزودن `acceptReplies` به `MailAccountsPanel.tsx`.

---

## 📅 2026-12-09 — معافیت اکانت‌های سروری از سهمیه حجمی/توکن ارسال (`pilo`) + اسکریپت `scripts/local-setup.sh`
- **درخواست:** معافیت دامنه و اکانت‌های سروری از سهمیه فضای ذخیره‌سازی (`quota_mb`) و توکن ارسال روزانه (`pilo` / `daily_send_limit`) مع‌الوصف حفظ محدودیت یکسان حجم پیوست هر ایمیل برای همه، به علاوه ساخت اسکریپت لوکال جهت تکمیل مستقیم ویزارد سرور در دیتابیس.
- **تغییرات:**
  - **دیتابیس و بک‌اند:** مایگریشن `20261209000001_DropQuotaAndSendLimitFromServerMailAccounts.sql` برای حذف `quota_mb` و `daily_send_limit` از `server_mail_accounts` و حذف فیلدها/بررسی‌ها از `ServerMailAccount`، `CreateServerMailAccountDto`، `UpdateServerMailAccountDto`، `ServerMailService` و فرانت‌اند (`ServerMailPanel.tsx`).
  - **راه‌اندازی سریع لوکال:** افزودن زیرفرمان `smtpilot-api local-setup [--force]` (`ServerService::setup_local_dev_from_env`)، اسکریپت `scripts/local-setup.sh` و هدف `make local-setup` برای ساخت ادمین از `ADMIN_*` (با تایید ایمیل جعلی)، ثبت `example.com` / `mail.example.com` / `127.0.0.1` و تایید همه رکوردهای DNS بدون بررسی واقعی، ساخت `otp-pool` + `noreply@example.com`، تنظیم ذخیره‌سازی روی `s3` (در صورت `MEDIA_DISK=s3` همراه با متغیرهای `AWS_*`/`S3_*`) یا `local`، رد کردن SSL و پورت ۲۵ و فعال‌سازی فوری پنل روی IP/localhost.
