# 🌐 تاریخچه Entity: `IpPool` & `SendingIp` (`ip_pools`, `sending_ips`)

## ۱۴۰۵/۰۸/۲۹ (۲۰۲۶/۱۱/۱۹) — استعلام رنج IP کاربر (`46.209.12.18` تا `46.209.12.30`)
- **خواسته کاربر:** بررسی تمیزی ۱۳ آدرس IP در رنج `46.209.12.18` تا `46.209.12.30` روی بلک‌لیست‌ها و DNS.
- **نتیجه بررسی:**
  - کل رنج متعلق به `AS42337` (Respina Networks) با توضیح RIPE: `PPPOE customers in Sari` بود.
  - ۱۱ آدرس (`.18` تا `.24` و `.27` تا `.30`) در ۱۹ DNSBL پاک و بدون `PTR` بودند.
  - آدرس `.25` پاک در DNSBL اما دارای دو رکورد `PTR` فعال (`mail.arianahad.com.`, `mail.rahito.com.`) بود.
  - آدرس `.26` در `b.barracudacentral.org` و `dnsbl.justspam.org` لیست شده بود.

## ۱۴۰۵/۰۹/۰۴ (۲۰۲۶/۱۱/۲۵) — پیاده‌سازی ماژول‌های IP Pool و Watchdog
- **خواسته کاربر:** مدیریت اعتبار IPها، جلوگیری از اسپم شدن و امکان اسکن زنده رنج IP در پنل.
- **تصمیم و پیاده‌سازی:**
  - جداسازی `IpPool` بر اساس `streamType` (`transactional` در مقابل `marketing`).
  - پیاده‌سازی `SystemDnsInspector` برای اسکن زنده `PTR`, `FCrDNS` و ۱۹ لیست سیاه عمومی + اندپوینت `POST /api/v1/sending-ips/scan-subnet`.
  - پیاده‌سازی Circuit Breaker: در صورت لیست شدن IP در DNSBL، وضعیت خودکار به `blacklisted` تغییر می‌یابد و از چرخه ارسال خارج می‌شود.
  - Seed کردن اولیه IPهای `.18`, `.19` و `.26` در `InMemoryStore` برای تست فوری در پنل.

## ۱۴۰۵/۰۹/۰۵ (۲۰۲۶/۱۱/۲۶) — فاز ۱: PostgreSQL، رفع کد مرده و تست‌های 409/204
- **تصمیم و پیاده‌سازی:**
  - پیاده‌سازی `IpPoolRepository` (شامل `find_active_by_name`) و `SendingIpRepository` روی `PgStore`.
  - حذف کد مرده و وابستگی اضافی `messages` از `IpPoolService::delete` (حذف فراخوانی اشتباه `count_active_by_tenant(id)`).
  - افزودن بررسی یکتایی نام استخر IP در `create`/`update` و اعتبارسنجی `warmupStage >= 1` در `SendingIpService::update`.
  - افزودن ایندکس‌های یکتای جزئی، ایندکس `ip_pool_id` و محدودیت‌های `CHECK` و تکمیل تست‌های `409`/`204`/`404` برای `ip-pools` و `sending-ips` روی `memory` و `postgres`.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — حذف قانون ۴۰۹ و تبدیل DELETE به Soft Delete مستقیم
- **خواسته کاربر:** حذف بررسی تداخل حذف (`409 Conflict`) چون متعلق به پروژه دیگری بوده است.
- **تصمیم و پیاده‌سازی:**
  - حذف بررسی وابستگی از `IpPoolService::delete` و `SendingIpService::delete` و ساده‌سازی سازنده‌ها.
  - حذف `count_active_by_pool` از `SendingIpRepository`.
  - به‌روزرسانی تست‌های `ip-pools` و `sending-ips` به Soft Delete مستقیم (`204` و سپس `404`).
