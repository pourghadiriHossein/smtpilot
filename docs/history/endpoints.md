# 🔗 تاریخچه Entity: `Endpoint` (`endpoints`)

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — ایجاد جدول `endpoints`
- **خواسته کاربر:** ایجاد جدول `endpoints` برای نگهداری آدرس‌های API با ستون‌های `id`، `method`، `path`، `need_authentication`، `need_authorization`، `created_at` و `updated_at`.
- **تصمیم و پیاده‌سازی:**
  - ایجاد فایل مهاجرت `backend/migrations/20261128000001_CreateEndpointsTable.sql` شامل جدول `endpoints` با کلید یکتای ترکیبی `uq_endpoints_method_path (method, path)` و محدودیت‌های `chk_endpoints_method` و `chk_endpoints_auth_consistency`.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — جداول `permissions` و `endpoint_permission`، همگام‌سازی خودکار و Middleware
- **خواسته کاربر:** ایجاد جدول `permissions` (`id`, `key`, `title`, `created_at`, `updated_at`) و جدول پیوت `endpoint_permission` (`endpoint_id`, `permission_id` با کلید اصلی ترکیبی)، استخراج و import خودکار در زمان بالا آمدن سرور با تبدیل `path` به Regex (مثل `^api/v1/tenants/[^/]+$`) و `title` به PascalCase با فاصله (`ApiKeys Create`)، sync کامل جدول پیوت، و افزودن Middleware اولیه برای بررسی `404`، `need_authentication` و `need_authorization`.
- **تصمیم و پیاده‌سازی:**
  - ایجاد فایل مهاجرت `backend/migrations/20261128000002_CreatePermissionsAndEndpointPermissionTables.sql`.
  - افزودن Traitهای `EndpointRegistryRepository`، `TokenAuthenticator` و `PermissionAuthorizer` در `smtpilot-domain` و پیاده‌سازی آن‌ها در `PgStore`، `InMemoryStore` و `auth_stub.rs`.
  - پیاده‌سازی `path_to_regex_pattern` و `permission_key_to_title` در `registry.rs`، اجرای استخراج و sync تراکنشی در `AppState::build_from_env()` و افزودن `endpoint_guard_middleware` در `middleware.rs`.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — افزودن ستون `service` و `deleted_at` به `endpoints` و `permissions`
- **تصمیم و پیاده‌سازی:**
  - افزودن ستون‌های `service` (`ags`/`mail`) و `deleted_at` به جدول `endpoints` و `deleted_at` به جدول `permissions` در مهاجرت `20261128000003_AddServiceAndAgsUserRoleTables.sql` با تبدیل ایندکس‌های یکتا به ایندکس یکتای جزئی (`WHERE deleted_at IS NULL`).
  - افزودن `PlatformService` به `RegistryEndpoint::new(...)` و `endpoints.json` (`health` و `auth/login` در سرویس `ags` و مابقی در سرویس `mail`).
