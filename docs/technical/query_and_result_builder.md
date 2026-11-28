# 🧩 استاندارد ResultBuilder، QueryBuilder و اتصال PgBouncer

این ماژول‌ها با الهام از پکیج `ICOT.Core` (`icot-utils`) برای استانداردسازی پاسخ‌ها، کوئری‌های JSON:API و پشتیبانی از Transaction Pooling در PgBouncer پیاده‌سازی شده‌اند.

---

## ۱. `ResultBuilder` (`smtpilot-api/src/result_builder.rs`)

تمام پاسخ‌های API در قالب استاندارد `ApiResponse<T>` تولید می‌شوند:
- `success`: `true` / `false`
- `code`: کد وضعیت HTTP
- `message`: پیام خوانا
- `data`: بدنه اصلی پاسخ (در صورت وجود)
- `meta`: متادیتای صفحه‌بندی یا اطلاعات جانبی
- `errors`: خطاهای اعتبارسنجی (در کد `422`)

### قابلیت `?select=...` (`JsonApiDataShaper`)
اندپوینت‌های لیستی به صورت خودکار پارامتر `select` را پشتیبانی می‌کنند:
- انتخاب فیلدهای خاص: `?select=id,slug`
- حذف فیلدهای خاص: `?select=-dailyQuota`
- پشتیبانی از مسیرهای تو در تو (مثل `meta.ip` یا `-meta.trace`) و حفظ کلید `meta` در پاسخ‌های صفحه‌بندی‌شده.

---

## ۲. `QueryBuilder` (`smtpilot-domain/src/query_builder/` و `postgres/query_builder.rs`)

- **`JsonApiQueryOptions`:** استخراج خودکار `filter[...]`، `sort`، `include`، `select`، `trash` (`true`/`1`/`all`/`with`/`*`) و `page[number]` / `page[size]`.
- **`parse_filters`:** پشتیبانی از عملگرهای `==`, `!=`, `>`, `>=`, `<`, `<=`, `!`, `in:a,b`, `nin:a,b`, `null`, `!null`، عملگر `|` (OR درون یک فیلد) و `filter[$or]=field1:val1|field2:>10` با لیست سفید فیلدها (`AllowedField`) برای جلوگیری از SQL Injection.
- **`parse_sort`:** مرتب‌سازی چندفیلدی (`?sort=-dailyQuota,name`) با Tie-breaker خودکار `id DESC` و Fallback پیش‌فرض `created_at DESC, id DESC`.
- **`postgres::query_builder`:** اعمال پارامتری `apply_trash_filter`، `apply_filters`، `apply_sort` و `apply_pagination` روی `sqlx::QueryBuilder`.

---

## ۳. پشتیبانی از PgBouncer (`PgConnectionConfig`)

در [config.rs](file:///home/pourghadirihossein/Desktop/smtpilot/backend/crates/smtpilot-infrastructure/src/postgres/config.rs):
- **`DATABASE_URL`:** آدرس اتصال اصلی (می‌تواند به PgBouncer روی پورت `6432` اشاره کند).
- **`DATABASE_MIGRATION_URL`:** آدرس اتصال مستقیم به PostgreSQL برای اجرای Migrationها (دور زدن Transaction Pooler جهت قفل‌های Advisory).
- **`PGBOUNCER_MODE`:** اگر `true` باشد (یا `DATABASE_MIGRATION_URL` متفاوت از `DATABASE_URL` باشد)، کش Prepared Statement (`statement_cache_capacity(0)`) در `PgConnectOptions` غیرفعال می‌شود.
- **تنظیمات Pool:** `DATABASE_MIN_CONNECTIONS`، `DATABASE_MAX_CONNECTIONS`، `DATABASE_IDLE_TIMEOUT_SECS` و `DATABASE_MAX_LIFETIME_SECS`.
