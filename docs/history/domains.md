# 📜 تاریخچه تصمیمات: `ManagedDomain` (`domains`, `domain_dns_records`)

## 📅 2026-11-30 — سرویس مستقل `domain` و تکمیل اسکیمای `domains` و `domain_dns_records`
- **درخواست:** جداسازی سرویس دامنه و رکوردهای DNS تحت سرویس مستقل `domain`، رفع ریسک امنیتی `dkimPrivateKeyPem` در `meta` و انتقال فیلدهای مفید دامنه به `domains` (بدون تغییر در `sending_domains`).
- **تغییرات:**
  - افزودن `PlatformService::Domain` (`'domain'`) و ثبت تمام ۷ اندپوینت دامنه، DNS و SSL زیر آن در `controllers/domains.rs`.
  - افزودن ستون‌های `is_primary`, `is_locked`, `ns_verified_at`, `dkim_selector`, `dkim_public_key`, `dkim_private_key` (با `#[serde(skip_serializing)]`), `spf_verified`, `dkim_verified`, `dmarc_verified`، قید `chk_domains_domain_lower` و ایندکس یکتای `uq_domains_primary_active` به `domains`.
  - افزودن ستون‌های `priority`, `purpose`, `verification_status`, `verified_at`, `last_checked_at` و ایندکس `idx_domain_dns_records_domain_type_name` به `domain_dns_records` و استانداردسازی `type` به رکوردهای استاندارد DNS (حذف `spf`/`dkim` از `type`).
  - ایجاد `ManagedDomainService` در `smtpilot-application` و به‌روزرسانی `SettingsPanel.tsx` برای خواندن وضعیت قفل، دامنه اصلی و مسیرهای SSL از `domains`.

---

## 📅 2026-11-30 — منوی مدیریت دامنه و نمایش رکوردهای DNS در پنل مدیریت
- **تغییرات:**
  - افزودن فیلتر `LIKE` در `ManagedDomainService` و کنترلر `domains.rs` برای لیست دامنه‌ها (`domain`, `status`, `sslStatus`) و رکوردهای DNS (`type`, `name`, `purpose`).
  - افزودن منوی بازشونده **مدیریت دامنه -> دامنه‌ها** در `AdminDashboard.tsx` و ایجاد `ManagedDomainsPanel.tsx` با صفحه‌بندی ۱۰تایی، فیلتر و پنل باز/بسته‌شونده **رکوردهای DNS** برای هر دامنه.

---

## 📅 2026-11-30 — منوی مدیریت دامنه در پنل کاربری (`my-domains`)
- **تغییرات:**
  - افزودن اندپوینت‌های Self-Service `GET|POST /api/v1/my-domains` و `GET /api/v1/my-domains/{id}/dns-records` بدون نیاز به مجوز ACL (با ایزوله‌سازی مالکیت بر اساس `user_id` توکن در `ManagedDomainService`).
  - استفاده مجدد از `ManagedDomainsPanel` با `scope="user"` در منوی بازشونده **مدیریت دامنه -> دامنه‌ها** در `UserDashboard.tsx` همراه با فرم افزودن دامنه جدید و تولید خودکار کلید DKIM و ۹ رکورد DNS.

---

## 📅 2026-11-30 — کپی تکی فیلدها، خروجی متنی DNS و تایید `adminPermit`
- **تغییرات:**
  - افزودن `PATCH /api/v1/domains/{id}` (`domains.update`) برای تغییر `adminPermit` و `status` با `PatchField<T>` سه‌حالته.
  - جایگزینی ستون کپی ردیفی با `CopyCell` (`dir="ltr"`) در تمام سلول‌های `Type`، `Name`، `Value`، `Priority` و `TTL`، افزودن دکمه خروجی متنی (`Export TXT`) در هر دو پنل مدیریت و کاربری و دکمه تایید/لغو `adminPermit` در پنل مدیریت.

---

## 📅 2026-12-01 — فاز ۱: تفکیک زیرساخت سرور از دامنه‌های ایمیل
- **تغییرات:**
  - حذف ستون‌های مربوط به سرور/پنل/SSL (`is_primary`, `is_locked`, `ns_verified_at`, `ssl_status`, `privkey_path`, `fullchain_path`) از `domains` و افزودن `mx_verified`, `dns_status`, `last_dns_checked_at`.
  - تولید ۶ رکورد واقعی ارسال+دریافت (`MX`, `SPF`, `DKIM`, `DMARC`, `autoconfig`, `autodiscover`) برای دامنه‌های مشتریان با ارجاع به `dns.mail_hostname` و `dns.server_ipv4` / `dns.server_ipv6`.

---

## 📅 2026-12-01 — فاز ۲: استعلام آنلاین رکوردهای DNS دامنه‌های ایمیل
- **تغییرات:**
  - افزودن `DnsInspector::query_records` و پیاده‌سازی آن در `SystemDnsInspector` با `dig +short`.
  - افزودن `ManagedDomainService::verify_domain_dns` و `verify_user_domain_dns` به همراه تطبیق هوشمند رکوردها (`MX`, `CNAME`, `TXT` برای `DKIM`/`SPF`/`DMARC`, `A`/`AAAA`) و ثبت `lastObserved` در `meta`.
  - ثبت اندپوینت‌های `POST /api/v1/domains/{id}/verify-dns` (`domains.verifyDns`) و `POST /api/v1/my-domains/{id}/verify-dns` (محدود به مالک دامنه) در `controllers/domains.rs`.
  - افزودن دکمه **بررسی DNS** در جدول دامنه‌ها و هدر لیست رکوردهای DNS در `ManagedDomainsPanel.tsx` به همراه نمایش `lastDnsCheckedAt` و tooltip مقدار مشاهده‌شده.
