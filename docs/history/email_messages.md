# ✉️ تاریخچه Entity: `EmailMessage` (`email_messages`)

## ۱۴۰۵/۰۸/۲۸ تا ۱۴۰۵/۰۹/۰۴ — تصمیم معماری هسته ارسال با Rust
- **زمینه گفت‌وگو:** کاربر تجربه کار با Stalwart را داشت و ایمیل‌ها اسپم می‌شدند؛ همچنین قصد داشت با زبان Rust هسته را طوری بسازد که چرخ از نو اختراع نشود.
- **تصمیم و پیاده‌سازی:**
  - به جای نوشتن پارسرهای RFC از صفر، از Crateهای تیم Stalwart (`mail-builder` و `mail-parser`) به همراه `rsa` و `axum` استفاده شد.
  - انتخاب مدل **Outbound ESP** (شبیه Postmark/Resend) با Pre-Flight Check شامل:
    1. بررسی لیست توقف (`suppressions`) قبل از ارسال.
    2. بررسی سهمیه روزانه مستاجر و سقف Warm-up آی‌پی.
    3. تولید خودکار `text/plain` از روی HTML.
    4. تزریق هدرهای استاندارد **RFC 8058 One-Click Unsubscribe**.
    5. امضای `DKIM-Signature` (`rsa-sha256`, `relaxed/relaxed`).
  - افزودن اندپوینت `POST /api/v1/email-messages/preview-mime` برای مشاهده خروجی خام RFC 822 و DKIM در پنل React قبل از ارسال.

## ۱۴۰۵/۰۹/۰۵ (۲۰۲۶/۱۱/۲۶) — فاز ۱: PostgreSQL و ایندکس‌های پیام
- **تصمیم و پیاده‌سازی:**
  - پیاده‌سازی `EmailMessageRepository` روی `PgStore` با نگاشت Enumها به `snake_case` (مثل `dry_run`).
  - افزودن ایندکس‌های جزئی روی `(tenant_id, created_at DESC)`، `sending_domain_id` و `sending_ip_id` و `CHECK`های `stream_type` و `status`.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — حذف متدهای شمارش وابستگی DELETE
- **خواسته کاربر:** حذف بررسی تداخل حذف (`409 Conflict`) چون متعلق به پروژه دیگری بوده است.
- **تصمیم و پیاده‌سازی:**
  - حذف متدهای `count_active_by_tenant`، `count_active_by_domain` و `count_active_by_ip` از `EmailMessageRepository` و پیاده‌سازی‌های `InMemoryStore` و `PgStore`.
