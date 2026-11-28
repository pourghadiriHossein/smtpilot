# 👤 تاریخچه Entity: `User` & `Role` (`users`, `roles`, `role_user`, `permission_user`)

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — ایجاد جداول سرویس AGS (`users`, `roles`, `role_user`, `permission_user`)
- **خواسته کاربر:** تفکیک پروژه به دو سرویس `ags` (Access Gateway Service: IdP + Policy + API Gateway) و `mail` (Mail Service)، افزودن `users` با `username`، `email`، `country_code`، `phone`، `password`، `status` (`active`/`inactive`) و `deleted_at`، جدول `roles` (`id`, `key`, `title`, `created_at`, `updated_at`, `deleted_at`) و جداول پیوت `role_user` و `permission_user` با کلیدهای یکتای جزئی (`WHERE deleted_at IS NULL`) و شناسه‌های UUID.
- **تصمیم و پیاده‌سازی:**
  - ایجاد `PlatformService` (`ags`, `mail`) و `UserStatus` (`active`, `inactive`) در `smtpilot-domain/src/enums.rs`.
  - ایجاد فایل مهاجرت `backend/migrations/20261128000003_AddServiceAndAgsUserRoleTables.sql` بدون حذف هیچ جدول قبلی و با تایید کاربر مبنی بر غیر یکتا بودن `country_code`.
  - افزودن قانون یکتایی جزئی (`WHERE deleted_at IS NULL`) و شناسه‌های `UUID` در `GEMINI.md`.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — جدول `permission_role`، `role.json` و بوت‌استرپ ادمین هنگام اجرا
- **تصمیم و پیاده‌سازی:**
  - ایجاد فایل مهاجرت `backend/migrations/20261128000004_CreatePermissionRoleTable.sql` (`permission_role` با کلید اصلی ترکیبی `permission_id, role_id`).
  - ایجاد `backend/registries/role.json` برای نقش `superAdmin`.
  - پس از استخراج و sync اندپوینت‌ها و دسترسی‌ها در `AppState::build_from_env()`، نقش `superAdmin` ساخته/به‌روزرسانی و دسترسی‌هایش در `permission_role` sync می‌شود، سپس کاربر ادمین بر اساس `ADMIN_USERNAME`/`ADMIN_EMAIL`/`ADMIN_PASSWORD` (در صورت نبودن کاربر فعال با آن نام کاربری یا ایمیل) با هش Argon2 ساخته شده و نقش `superAdmin` و تمام دسترسی‌های آن به کاربر داده می‌شود.

## ۱۴۰۵/۰۹/۰۷ (۲۰۲۶/۱۱/۲۸) — ورود/ثبت‌نام یک‌کلیکی، ستون‌های تایید، فراموشی رمز و داشبوردهای نقش‌محور
- **خواسته کاربر:**
  - افزودن `email_verify_at` و `phone_verify_at` (nullable datetime) به جدول `users`.
  - پیاده‌سازی ورود/ثبت‌نام همزمان (One-Click) با تشخیص خودکار ایمیل در برابر `username`، خطای `401` برای رمز نادرست، و اندپوینت فراموشی رمز عبور (پاسخ `200` بدون افشای وجود ایمیل).
  - طراحی فرانت‌اند با رنگ اصلی سبز زمردی، پشتیبانی کامل از Light/Dark Mode، صفحه اصلی تک‌اسلایدی با انیمیشن تایپ‌رایتر و پس‌زمینه شبکه فعال، صفحه ورود/ثبت‌نام و فراموشی رمز، و تفکیک پنل ادمین و پنل کاربری بر اساس نقش.
- **تصمیم و پیاده‌سازی:**
  - افزودن مهاجرت `backend/migrations/20261128000005_AddVerifyTimestampsToUsers.sql` و نقش `user` در `backend/registries/role.json`.
  - پیاده‌سازی `Hs256TokenService` و `JwtTokenAuthenticator` در `smtpilot-infrastructure/src/jwt.rs` و `UserRepository` در `PgStore` و `InMemoryStore`.
  - پیاده‌سازی `AuthService` در `smtpilot-application/src/auth_service.rs` و ثبت اندپوینت‌های `POST /api/v1/auth/forgot-password` و `GET /api/v1/auth/me`.
  - پیاده‌سازی فرانت‌اند در `LandingPage.tsx`، `NetworkCanvas.tsx`، `AuthPage.tsx`، `UserDashboard.tsx`، `AdminDashboard.tsx`، `useTheme.ts` و `App.tsx`.
