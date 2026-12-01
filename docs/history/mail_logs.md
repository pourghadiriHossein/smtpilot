# 📜 تاریخچه تصمیمات: `MailLog` (`mail_logs`)

## 📅 2026-12-01 — فاز ۴: ارسال ایمیل بر پایه اکانت‌های ایمیل (`HTTP Send API`) و ثبت لاگ‌ها
- **درخواست:** امکان ارسال ایمیل از طریق اکانت‌های ایمیل ساخته‌شده (`mail_accounts`) با امضای DKIM، کنترل سقف ارسال روزانه، لاگ ترمینال و ذخیره در دیتابیس (`mail_logs`).
- **تغییرات:**
  - **دیتابیس:** ایجاد مایگریشن `20261201000003_CreateMailLogsTable.sql` با کلید اصلی `UUID` و ایندکس‌های جزئی روی `user_id`، `mail_account_id` و `domain_id`.
  - **دامنه و زیرساخت:** افزودن `MailLogStatus`، `MailLog` و `MailLogRepository` در `smtpilot-domain`، پیاده‌سازی در `PgStore` و `InMemoryStore`، و ثبت لاگ `tracing::info!` در `DryRunOrSmtpTransport`.
  - **کاربردی:** ایجاد `MailSendService` برای بررسی فعال‌بودن اکانت ایمیل، تاییدشدن دامنه (`admin_permit` + `verified`)، کنترل `daily_send_limit`، ساخت MIME، امضای DKIM و ذخیره لاگ.
  - **API:** ثبت ۵ اندپوینت در `controllers/mail_send.rs` زیر سرویس `mail` (`/api/v1/mail/send`, `/api/v1/mail/logs*` و نسخه Self-Service `/api/v1/my-mail/send`, `/api/v1/my-mail/logs`).
  - **فرانت‌اند:** ایجاد `MailSendPanel.tsx` با فرم ارسال، نمایش خروجی RFC822 امضاشده و جدول لاگ ارسال در هر دو پنل مدیریت و کاربری.
