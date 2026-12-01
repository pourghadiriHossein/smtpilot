# 📜 تاریخچه تصمیمات: `MailAccount` (`mail_accounts`)

## 📅 2026-12-01 — فاز ۳: پیاده‌سازی کامل اکانت‌های ایمیل (`mail_accounts`)
- **درخواست:** ساخت ساختار اکانت‌های ایمیل (ارسال + دریافت / `SMTP`، `IMAP`، `POP3`) با شرط اجباری `adminPermit = true` و `dnsStatus = verified` برای دامنه هدف.
- **تغییرات:**
  - **دیتابیس:** ایجاد مایگریشن `20261201000002_CreateMailAccountsTable.sql` با کلید اصلی `UUID`، کلیدهای خارجی به `domains` و `users`، هش رمز عبور Argon2، سهمیه و سقف ارسال روزانه، و ایندکس یکتای جزئی روی `email WHERE deleted_at IS NULL`.
  - **دامنه و زیرساخت:** افزودن `MailAccountStatus`، `MailAccount` (با `#[serde(skip_serializing)]` روی `password_hash`) و `MailAccountRepository` در `smtpilot-domain` و پیاده‌سازی در `PgStore` (`postgres/mail_accounts.rs`) و `InMemoryStore`.
  - **کاربردی:** ایجاد `MailAccountService` با اعتبارسنجی `localPart`، اجبار هر دو شرط `admin_permit` و `dns_status == verified`، به‌روزرسانی جزئی سه‌حالته `PatchField<T>` و حذف نرم مستقیم (`204`/`404`).
  - **API:** ثبت ۹ اندپوینت در `controllers/mail_accounts.rs` زیر سرویس `mail` (پنل مدیریت با ACL و پنل کاربری Self-Service محدود به مالک).
  - **فرانت‌اند:** ایجاد `MailAccountsPanel.tsx` با جدول استاندارد ۱۰تایی، فیلتر `LIKE`، تغییر رمز/وضعیت و نمایش اطلاعات اتصال `SMTP`/`IMAP`/`POP3` در هر دو پنل مدیریت و کاربری.
