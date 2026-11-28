# 🛡️ تاریخچه Entity: `Suppression`, `InboundEvent` & `WebhookEndpoint`

## ۱۴۰۵/۰۹/۰۴ (۲۰۲۶/۱۱/۲۵) — پردازش Bounce/FBL و لیست توقف
- **خواسته کاربر:** دریافت خودکار Bounce/FBL (پورت ۲۵) برای آپدیت لیست سیاه گیرندگان + فوروارد رویدادها به Webhook و نمایش لاگ در پنل.
- **تصمیم و پیاده‌سازی:**
  - پیاده‌سازی `StalwartBounceParser` با `mail-parser` برای تشخیص `hardBounce`، `softBounce`، `spamComplaint` و `inboundReply`.
  - اصلاح مهم در حین تست یکپارچه: در ایمیل‌های DSN، هدر `To:` به صندوق Bounce اشاره دارد و آدرس گیرنده نامعتبر داخل بدنه ایمیل است؛ بنابراین استخراج ایمیل از بدنه پیام در اولویت اول قرار گرفت تا `dead-box@example.org` به درستی استخراج و به `suppressions` اضافه شود.
  - افزودن شبیه‌ساز Inbound Bounce در پنل React برای تست فوری چرخه Bounce -> Auto-Suppression -> Blocked on next send.

## ۱۴۰۵/۰۹/۰۵ (۲۰۲۶/۱۱/۲۶) — فاز ۱: PostgreSQL، جلوگیری از تکرار و تست‌های DELETE
- **تصمیم و پیاده‌سازی:**
  - پیاده‌سازی `SuppressionRepository`، `WebhookEndpointRepository` و `InboundEventRepository` روی `PgStore`.
  - افزودن بررسی تکراری بودن ایمیل در `SuppressionService::create` (خطای `422`) و ایندکس یکتای جزئی `uq_suppressions_tenant_email_active`.
  - تکمیل تست‌های `204`/`404`/`trash=true` برای `suppressions` و `webhook-endpoints` روی هر دو موتور `memory` و `postgres`.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — حذف متدهای شمارش وابستگی DELETE
- **خواسته کاربر:** حذف بررسی تداخل حذف (`409 Conflict`) چون متعلق به پروژه دیگری بوده است.
- **تصمیم و پیاده‌سازی:**
  - حذف `count_active_by_tenant` از `SuppressionRepository` و `WebhookEndpointRepository` و یکسان‌سازی مستندات حذف نرم مستقیم.
