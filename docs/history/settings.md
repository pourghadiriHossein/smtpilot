# ⚙️ تاریخچه Entity: `Setting` (`settings`)

## ۱۴۰۵/۰۹/۰۸ (۲۰۲۶/۱۱/۲۹) — جدول `settings`، سید `settings.json`، انتقال IP به دامنه و پورت ثابت `1234`
- **خواسته کاربر:**
  - ایجاد جدول `settings` در AGS (`id`, `category`, `title`, `key`, `value`, `meta`, `created_at`, `updated_at`, `deleted_at`) با seed اولیه از `backend/registries/settings.json` هنگام اجرا (بر اساس `key`، بدون بازنویسی کلیدهای موجود).
  - سرو یکپارچه فرانت‌اند و بک‌اند روی پورت پیش‌فرض `1234` و امکان بررسی رکوردهای NS/A دامنه در پنل مدیریت و انتقال دسترسی از IP به دامنه (مسدودسازی دسترسی مستقیم با IP پس از انتقال).
  - تب تنظیمات در پنل مدیریت با دسته‌بندی بر اساس `category` و پشتیبانی از CRUD کامل.
- **تصمیم و پیاده‌سازی:**
  - مهاجرت `backend/migrations/20261129000002_CreateSettingsTable.sql` و فایل `backend/registries/settings.json`.
  - پیاده‌سازی `SettingCategory`، `Setting`، `SettingRepository` و `SettingService` (شامل `verify_panel_domain`، `switch_to_domain` و `check_host_allowed`).
  - افزودن `host_enforcement_middleware` و `ServeDir` SPA fallback در `smtpilot-api` و پورت پیش‌فرض `1234` در `main.rs`.
  - پیاده‌سازی `SettingsPanel.tsx` و اتصال به `AdminDashboard.tsx`.
