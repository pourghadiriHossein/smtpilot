# 📜 تاریخچه تصمیمات: `Media`, `Notification` و `QueueJob` (فاز ۱)

## 📅 2026-12-12 — مالکیت فایل‌های `media`، گزارش‌گیری مصرف Storage، جدول اعلانات (`notifications`) و صف تراکنشی (`jobs`)
- **درخواست:**
  - استفاده از `media` به عنوان منبع واحد محاسبه مصرف فضای اشغال‌شده هر اکانت ایمیل، هر کاربر، سرور و کل سیستم (با معافیت هزینه برای BIMI/سرور و محاسبه هزینه فقط برای پیوست‌های بارگذاری‌شده).
  - ثبت اعلانات در پنل با وضعیت خوانده‌شده/خوانده‌نشده و ارسال ایمیل متناظر آن‌ها از طریق صف پس‌زمینه.
- **تغییرات:**
  - **دیتابیس (`20261212000001`):** افزودن `owner_scope`، `user_id`، `mail_account_id`، `server_mail_account_id`، `mail_log_id`، `purpose` و `is_billable` به `media` و ایجاد جداول `notifications` و `jobs`.
  - **سرویس‌ها:** پیاده‌سازی `StorageUsageService` (گزارش تفکیکی ادمین و کاربر)، `NotificationService` (ثبت اعلان و افزودن به صف `notifications`) و `JobWorkerService` (پردازش صف با `FOR UPDATE SKIP LOCKED` در Postgres و ارسال ایمیل به زبان `preferred_language` کاربر از طریق `ServerMailService::send_system_email`).
  - **API و UI:** ثبت اندپوینت‌های `GET /api/v1/(my-)storage/usage` و `notifications`، و نمایش کارت‌های مصرف Storage و پنل اعلانات در `AdminDashboard.tsx` و `UserDashboard.tsx`.
