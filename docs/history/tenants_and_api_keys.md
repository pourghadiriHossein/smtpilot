# 🧾 تاریخچه Entity: `Tenant` & `ApiKey` (`tenants`, `api_keys`)

## ۲۰۲۵/۱۱/۲۵ (۱۴۰۵/۰۹/۰۴) — راه‌اندازی اولیه
- **خواسته کاربر:** پشتیبانی از مدل **چندمستاجری تجاری کامل (Multi-Tenant SaaS)** با نقش‌های ادمین کل/مشتری و سهمیه‌بندی (Quota) روی هر اکانت.
- **تصمیم و پیاده‌سازی:**
  - موجودیت `Tenant` با `daily_quota`، `monthly_quota`، `sent_today`، `sent_this_month` و وضعیت `active`/`suspended` ایجاد شد.
  - موجودیت `ApiKey` با تولید کلید `sk_live_...` و ذخیره هش `SHA-256` (بدون افشای کلید خام بعد از لحظه ساخت) پیاده‌سازی شد.
  - اندپوینت `PATCH /api/v1/tenants/{id}` با `PatchField<T>` سه‌حالته پیاده‌سازی شد.
  - اندپوینت `DELETE /api/v1/tenants/{id}` به `DeletionDependencyGuard` متصل شد تا در صورت وجود `sending_domains`، `api_keys`، `email_messages`، `suppressions` یا `webhook_endpoints` فعال، خطای `409 Conflict` برگرداند.

## ۱۴۰۵/۰۹/۰۵ (۲۰۲۶/۱۱/۲۶) — فاز ۱: ذخیره‌سازی PostgreSQL و تست‌های DELETE
- **تصمیم و پیاده‌سازی:**
  - پیاده‌سازی `TenantRepository` و `ApiKeyRepository` روی `PgStore` (`sqlx`) با بازگرداندن ردیف واقعی از `RETURNING *`.
  - افزودن ایندکس یکتای جزئی `uq_tenants_slug_active` و `idx_api_keys_tenant_id` به همراه `CHECK`های وضعیت، سهمیه و فرمت `slug`.
  - تکمیل تست‌های یکپارچه برای `DELETE /api/v1/api-keys/{id}` (`204`، `404` در حذف مجدد و بررسی `trash=true`) روی هر دو موتور `memory` و `postgres`.
