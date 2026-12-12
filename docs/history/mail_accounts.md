# 📜 تاریخچه تصمیمات: `MailAccount` (`mail_accounts`)

## 📅 2026-12-01 — فاز ۳: پیاده‌سازی کامل اکانت‌های ایمیل (`mail_accounts`)
- **درخواست:** ساخت ساختار اکانت‌های ایمیل (ارسال + دریافت / `SMTP`، `IMAP`، `POP3`) با شرط اجباری `adminPermit = true` و `dnsStatus = verified` برای دامنه هدف.
- **تغییرات:**
  - **دیتابیس:** ایجاد مایگریشن `20261201000002_CreateMailAccountsTable.sql` با کلید اصلی `UUID`، کلیدهای خارجی به `domains` و `users`، هش رمز عبور Argon2، سهمیه و سقف ارسال روزانه، و ایندکس یکتای جزئی روی `email WHERE deleted_at IS NULL`.
  - **دامنه و زیرساخت:** افزودن `MailAccountStatus`، `MailAccount` (با `#[serde(skip_serializing)]` روی `password_hash`) و `MailAccountRepository` در `smtpilot-domain` و پیاده‌سازی در `PgStore` (`postgres/mail_accounts.rs`) و `InMemoryStore`.
  - **کاربردی:** ایجاد `MailAccountService` با اعتبارسنجی `localPart`، اجبار هر دو شرط `admin_permit` و `dns_status == verified`، به‌روزرسانی جزئی سه‌حالته `PatchField<T>` و حذف نرم مستقیم (`204`/`404`).
  - **API:** ثبت ۹ اندپوینت در `controllers/mail_accounts.rs` زیر سرویس `mail` (پنل مدیریت با ACL و پنل کاربری Self-Service محدود به مالک).
  - **فرانت‌اند:** ایجاد `MailAccountsPanel.tsx` با جدول استاندارد ۱۰تایی، فیلتر `LIKE`، تغییر رمز/وضعیت و نمایش اطلاعات اتصال `SMTP`/`IMAP`/`POP3` در هر دو پنل مدیریت و کاربری.

---

## 📅 2026-12-08 — افزودن قابلیت `accept_replies` به اکانت‌های ایمیل
- **درخواست:** مشخص کردن اینکه هر اکانت ایمیل پاسخ‌پذیر هست یا یک‌طرفه (مانند `noreply`).
- **تغییرات:** افزودن ستون `accept_replies` به `mail_accounts` (و `server_mail_accounts`) در مایگریشن `20261208000001`، پشتیبانی سه‌حالته `PatchField<bool>` در `MailAccountService` و `ServerMailService`، افزودن هدرهای `Auto-Submitted: auto-generated` و `Precedence: bulk` در `mime_dkim.rs` برای حساب‌های `accept_replies = false`، و افزودن چک‌باکس/دکمه وضعیت در `MailAccountsPanel.tsx` و `ServerMailPanel.tsx`.

---

## 📅 2026-12-12 — حذف `quota_mb` و `daily_send_limit` و وضعیت سه‌حالته اکانت‌ها (فاز ۱)
- **درخواست:** حذف محدودیت سهمیه و سقف ارسال روزانه از اکانت‌های ایمیل برای مدل محاسبه ساعتی Storage و توکن `pilo` و محدودکردن کاربر به تغییر وضعیت `active <-> inactive` در برابر وضعیت ادمین `suspended`.
- **تغییرات:**
  - مایگریشن `20261212000001`: حذف ستون‌های `quota_mb` و `daily_send_limit` از `mail_accounts` و گسترش `status` به `('active', 'inactive', 'suspended')`.
  - به‌روزرسانی `MailAccount`، `MailAccountService` (جلوگیری از تغییر وضعیت `suspended` توسط کاربر عادی و محدودکردن ارسال به وضعیت `active` در `MailSendService`) و حذف فیلدها از `MailAccountsPanel.tsx` و `types/api.ts`.
