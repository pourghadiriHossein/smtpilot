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

---

## 📅 2026-11-30 — سخت‌سازی محدودیت‌های `users` و `codes`
- **درخواست:** اعمال بهبودهای ارزیابی دیتابیس روی سرویس `ags` (`users`, `codes`, `endpoints`).
- **تغییرات:**
  - افزودن قیدهای `chk_users_identity_present`، `chk_users_email_lower`، `chk_users_username_lower` و نرمال‌سازی حروف کوچک در `AuthService`، `PgStore` و `InMemoryStore`.
  - تغییر ایندکس یکتای `uq_users_phone_active` به `(COALESCE(country_code, ''), phone)`.
  - افزودن ستون `purpose` (`CodePurpose`) و ایندکس `idx_codes_lookup` به `codes` و حذف سریالایز `value` در `Code`.

---

## 📅 2026-11-30 — پنل مدیریت AGS (کاربران، نقش‌ها و دسترسی‌دهی)
- **درخواست:** افزودن منوی بازشونده AGS در پنل مدیریت با زیرمنوهای مدیریت کاربران، نقش‌ها و دسترسی‌دهی.
- **تغییرات:**
  - افزودن اندپوینت‌های `GET|POST /api/v1/users`، `GET|PATCH|DELETE /api/v1/users/{id}`، `PUT /api/v1/users/{id}/access`، `GET|POST /api/v1/roles`، `GET|PATCH|DELETE /api/v1/roles/{id}`، `PUT /api/v1/roles/{id}/permissions` و `GET /api/v1/permissions` زیر سرویس `ags`.
  - ایجاد سرویس‌های `UserManagementService` و `RoleManagementService` در `smtpilot-application/src/ags_access_service.rs` و پیاده‌سازی `RoleRepository` و `PermissionRepository` در `PgStore` و `InMemoryStore`.
  - افزودن منوی بازشونده **AGS** در `AdminDashboard.tsx` با ۳ زیرمنوی **کاربران**، **نقش‌ها** و **دسترسی‌ها و مجوزها** و پیاده‌سازی `AgsPanel.tsx`.

---

## 📅 2026-11-30 — استاندارد صفحه‌بندی ۱۰تایی، فیلتر LIKE و پنل‌های بازشونده AGS
- **تغییرات:**
  - افزودن فیلتر `LIKE` در `UserManagementService::list` (`username`, `email`, `phone`) و `RoleManagementService::list_roles` (`key`, `title`) از طریق `filter[...]` در کنترلرهای `users.rs` و `roles.rs`.
  - ایجاد کامپوننت‌های مشترک `DataTableControls.tsx` شامل `TableActiveFiltersBar` (باکس تمام‌عرض بالای جدول با تگ‌های `×`)، `TableFilterBar` (نوار فیلتر زیر هدر جدول با انتخاب ستون و مقدار) و `TablePaginationBar` (صفحه‌بندی ۱۰تایی).
  - جداسازی ستون‌های `username`، `email` و `phone` در جدول کاربران، نمایش دو ستون `title` و `key` در جدول نقش‌ها، حذف ستون تعداد دسترسی‌ها و باز/بسته‌شدن انتخابی پنل‌های تنظیم دسترسی.

---

## 📅 2026-11-30 — منوی تنظیمات و پروفایل کاربر در پنل کاربری (Self-Service)
- **درخواست:** افزودن منوی بازشونده تنظیمات در پنل کاربری با زیرمنوی پروفایل برای ویرایش اطلاعات شخصی و تغییر رمز عبور بدون نیاز به مجوز ACL (فقط با توکن معتبر).
- **تغییرات:**
  - افزودن اندپوینت‌های `PATCH /api/v1/auth/me` و `POST /api/v1/auth/change-password` با `need_authentication = true` و `need_authorization = false` در `controllers/auth.rs` و پیاده‌سازی `update_profile` و `change_own_password` در `AuthService`.
  - افزودن منوی بازشونده **تنظیمات -> پروفایل** در `UserDashboard.tsx` با فرم ویرایش پروفایل (`PatchField<T>` جزئی) و فرم تغییر رمز عبور.

---

## 📅 2026-12-08 — لینک موقت ۱۰ دقیقه‌ای امضاشده برای بازیابی رمز عبور (`/reset-password`)
- **درخواست:** حذف وارد کردن دستی کد ۶ رقمی در بازیابی رمز عبور، ارسال ایمیل دوزبانه (فارسی/انگلیسی) حاوی دکمه و لینک بازگشتی با پارامتر `code` و امضای موقت ۱۰ دقیقه‌ای، و نمایش فرم رمز عبور جدید همراه با فیلدهای مخفی (`hidden`) و شمارشگر معکوس اعتبار لینک.
- **تغییرات:**
  - افزودن `exp` و `sig` (HMAC-SHA256) به `ResetPasswordDto` و `AuthService::issue_email_otp` / `AuthService::reset_password` در `auth_service.rs`.
  - به‌روزرسانی `backend/registries/email_templates.json` و `email_templates.rs` برای ارسال ایمیل دوزبانه مبتنی بر لینک (بدون باکس کد ۶ رقمی).
  - به‌روزرسانی `App.tsx`، `services/api.ts`، `messages.json` و `AuthPage.tsx` برای حذف دکمه ورود کد از فرم فراموشی رمز، استفاده از `<input type="hidden">` برای پارامترهای لینک و نمایش Count Down زنده زمان باقی‌مانده لینک.

---

## 📅 2026-12-12 — زبان پیش‌فرض ثبت‌نام، اعلان تغییر تعرفه و پروفایل حقیقی/حقوقی (`profiles`) (فاز ۱)
- **درخواست:** ثبت زبان فعال پنل به عنوان زبان پیش‌فرض هنگام ثبت‌نام، تنظیمات دریافت ایمیل تغییر تعرفه و جدول ۱ به ۱ `profiles` برای اطلاعات حقیقی/حقوقی کاربران جهت فاکتورهای آینده.
- **تغییرات:**
  - افزودن `preferred_language` و `notify_pricing_changes` به `users` و ساخت جدول `profiles` در مایگریشن `20261212000001`.
  - به‌روزرسانی `AuthService::login_or_register` و `update_profile`، ایجاد `UserProfileService` و افزودن اندپوینت‌های `GET|PATCH /api/v1/auth/profile`.
  - ارسال زبان فعال پنل از `AuthPage.tsx` هنگام ورود/ثبت‌نام و افزودن تنظیمات زبان، اعلان تغییر قیمت و فرم اختیاری پروفایل حقیقی/حقوقی در `UserDashboard.tsx`.
