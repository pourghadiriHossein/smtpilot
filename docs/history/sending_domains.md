# 🔐 تاریخچه Entity: `SendingDomain` (`sending_domains`)

## ۱۴۰۵/۰۹/۰۴ (۲۰۲۶/۱۱/۲۵) — راه‌اندازی اولیه و احراز هویت ایمیل
- **خواسته کاربر:** جلوگیری از تکرار مشکل اسپم شدن در Stalwart از طریق احراز هویت کامل دامنه.
- **تصمیم و پیاده‌سازی:**
  - هنگام ثبت هر دامنه (`POST /api/v1/sending-domains`)، یک جفت کلید **2048-bit RSA DKIM** به صورت خودکار تولید می‌شود (`dkim_public_key` برای ثبت رکورد TXT در DNS و `dkim_private_key` برای امضای پیام).
  - اندپوینت `POST /api/v1/sending-domains/{id}/verify-dns` رکوردهای `SPF` (`v=spf1`)، `DKIM` (`v=DKIM1`) و `DMARC` (`v=DMARC1`) را به صورت زنده استعلام می‌گیرد.
  - اندپوینت `DELETE /api/v1/sending-domains/{id}` در صورت داشتن `email_messages` فعال، خطای `409 Conflict` برمی‌گرداند.

## ۱۴۰۵/۰۹/۰۵ (۲۰۲۶/۱۱/۲۶) — فاز ۱: PostgreSQL و تکمیل تست‌های DELETE
- **تصمیم و پیاده‌سازی:**
  - پیاده‌سازی `SendingDomainRepository` روی `PgStore` با ایندکس یکتای جزئی `uq_sending_domains_tenant_domain_active` و محدودیت‌های `CHECK` (`status` و `domain = lower(domain)`).
  - تکمیل تست‌های `409`/`204`/`404` برای `DELETE /api/v1/sending-domains/{id}` روی هر دو موتور `memory` و `postgres`.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — حذف قانون ۴۰۹ و تبدیل DELETE به Soft Delete مستقیم
- **خواسته کاربر:** حذف بررسی تداخل حذف (`409 Conflict`) چون متعلق به پروژه دیگری بوده است.
- **تصمیم و پیاده‌سازی:**
  - حذف بررسی وابستگی از `SendingDomainService::delete` و حذف وابستگی `EmailMessageRepository` از سازنده.
  - حذف `count_active_by_tenant` و `count_active_by_pool` از `SendingDomainRepository`.
  - به‌روزرسانی تست `sending-domains` به Soft Delete مستقیم (`204` و سپس `404`).
