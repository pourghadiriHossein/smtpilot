# 📜 تاریخچه تصمیمات: `MailLog` (`mail_logs`)

## 📅 2026-12-01 — فاز ۴: ارسال ایمیل بر پایه اکانت‌های ایمیل (`HTTP Send API`) و ثبت لاگ‌ها
- **درخواست:** امکان ارسال ایمیل از طریق اکانت‌های ایمیل ساخته‌شده (`mail_accounts`) با امضای DKIM، کنترل سقف ارسال روزانه، لاگ ترمینال و ذخیره در دیتابیس (`mail_logs`).
- **تغییرات:**
  - **دیتابیس:** ایجاد مایگریشن `20261201000003_CreateMailLogsTable.sql` با کلید اصلی `UUID` و ایندکس‌های جزئی روی `user_id`، `mail_account_id` و `domain_id`.
  - **دامنه و زیرساخت:** افزودن `MailLogStatus`، `MailLog` و `MailLogRepository` در `smtpilot-domain`، پیاده‌سازی در `PgStore` و `InMemoryStore`، و ثبت لاگ `tracing::info!` در `DryRunOrSmtpTransport`.
  - **کاربردی:** ایجاد `MailSendService` برای بررسی فعال‌بودن اکانت ایمیل، تاییدشدن دامنه (`admin_permit` + `verified`)، کنترل `daily_send_limit`، ساخت MIME، امضای DKIM و ذخیره لاگ.
  - **API:** ثبت ۵ اندپوینت در `controllers/mail_send.rs` زیر سرویس `mail` (`/api/v1/mail/send`, `/api/v1/mail/logs*` و نسخه Self-Service `/api/v1/my-mail/send`, `/api/v1/my-mail/logs`).
  - **فرانت‌اند:** ایجاد `MailSendPanel.tsx` با فرم ارسال، نمایش خروجی RFC822 امضاشده و جدول لاگ ارسال در هر دو پنل مدیریت و کاربری.

---

## 📅 2026-12-02 — پیاده‌سازی ارسال واقعی SMTP (Stalwart Relay + Direct-MX) با `lettre`
- **درخواست:** تکمیل `DryRunOrSmtpTransport` برای ارسال واقعی ایمیل به اینترنت از طریق اتصال SMTP به Stalwart (یا Direct-MX).
- **تغییرات:**
  - افزودن `lettre` (`tokio1-rustls-tls`, `smtp-transport`) به `backend/Cargo.toml` و `smtpilot-infrastructure`.
  - پیاده‌سازی حالت‌های `DryRun`، `Relay` و `DirectMx` در `smtpilot-infrastructure/src/transport.rs` با پشتیبانی از `SmtpTlsMode` (`None`, `Opportunistic`, `StartTls`, `Tls`)، احراز هویت `Credentials`، خواندن تنظیمات زنده از `SettingRepository`، استعلام MX از `DnsInspector` و ثبت خطاهای SMTP در `mail_logs` به‌صورت `failed` همراه با پیام پاسخ سرور.
  - افزودن سرویس `stalwart` (`stalwartlabs/mail-server:latest`) به `docker-compose.yml` و باز کردن پورت‌های `465, 993, 995` در `scripts/install.sh`.
  - افزودن ۵ تست واحد (از جمله تست اتصال واقعی TCP SMTP با `tokio::net::TcpListener`) در `transport.rs`.

---

## 📅 2026-12-05 — اتصال بررسی لیست توقف (`Suppression`) به `MailSendService`
- **درخواست:** جلوگیری از ارسال ایمیل به گیرندگانی که در لیست توقف (`suppressions`) ثبت شده‌اند پیش از ساخت MIME و ارسال.
- **تغییرات:**
  - افزودن متد `is_suppressed_any(&self, email)` به `SuppressionRepository` در `smtpilot-domain` و پیاده‌سازی در `PgStore` و `InMemoryStore`.
  - تزریق `Arc<dyn SuppressionRepository>` به `MailSendService` و بازگرداندن خطای `422` روی `toEmail` در صورت وجود گیرنده در لیست توقف.
  - افزودن تست یکپارچه در `test_mailbox_http_send_and_logs`.
- **اتصال انتخاب خودکار IP بر اساس Stream (`transactional` / `marketing`) به `MailSendService`:**
  - افزودن فیلد اختیاری `streamType` به `SendMailboxEmailDto` و تزریق `IpPoolRepository` و `SendingIpRepository` به `MailSendService` برای انتخاب IP سالم استخر متناظر (با fallback به تنظیمات سرور در صورت نبود IP ثبت‌شده).
  - افزودن فرم ساخت استخر IP و ثبت IP ارسال در `AdminDashboard.tsx` و انتخابگر Stream در `MailSendPanel.tsx`.

---

## 📅 2026-12-12 — حذف لاگ پیام همراه با آزادسازی فایل‌های `media` و فیلتر پیام‌های حجم‌دار (فاز ۱)
- **درخواست:** امکان یافتن پیام‌های دارای فایل پیوست/حجم، نمایش حجم اشغالی هر پیام و حذف پیام به‌همراه Soft-Delete خودکار رکوردهای `media` متصل به آن.
- **تغییرات:**
  - افزودن `MailLogRepository::soft_delete` و `MediaRepository::soft_delete_by_mail_log_id` و اتصال `mail_log_id` روی فایل‌های پیوست ذخیره‌شده در `MailSendService::send`.
  - افزودن `MailSendService::list_with_storage` (فیلتر `hasAttachments=true` و محاسبه `storageBytes` / `attachmentMediaCount`) و `MailSendService::delete` با اندپوینت‌های `DELETE /api/v1/mail/logs/{id}` و `DELETE /api/v1/my-mail/logs/{id}` (`204`/`404`).
  - به‌روزرسانی `MailSendPanel.tsx` برای فیلتر پیام‌های دارای پیوست، نمایش ستون حجم و دکمه حذف.
