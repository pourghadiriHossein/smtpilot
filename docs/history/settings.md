# 📜 تاریخچه تصمیمات: `Setting` (`settings`)

## 📅 2026-11-30 — جداسازی SRP و افزودن `is_secret`
- **درخواست:** ارزیابی و اصلاح جدول `settings` و حذف موازی‌کاری با جدول `domains`.
- **تغییرات:**
  - افزودن ستون `is_secret` به `settings` و ماسک کردن خودکار مقدار با `********` از طریق `Setting::redacted()` در `SettingService`.
  - حذف ۵ کلید تکراری دامنه/SSL (`dns.panel_domain`, `dns.panel_domain_locked`, `dns.last_ns_verified_at`, `ssl.privkey_path`, `ssl.fullchain_path`) از `settings` و `settings.json` تا `domains` تنها منبع حقیقت باشد.
  - جداسازی کامل منطق دامنه، DNS، DKIM و Certbot از `SettingService` و انتقال آن به `ManagedDomainService`.

---

## 📅 2026-12-01 — فاز ۱: تمرکز تنظیمات زیرساخت سرور (`IPv4/IPv6`, `mail_hostname`, `panel_domain`, `SSL`) در `settings`
- **تغییرات:**
  - افزودن و یکپارچه‌سازی کلیدهای `dns.server_ipv4`، `dns.server_ipv6`، `dns.panel_domain`، `dns.mail_hostname`، `dns.panel_domain_locked`، `dns.last_ns_verified_at`، `ssl.status`، `ssl.privkey_path` و `ssl.fullchain_path` در `settings.json` و مهاجرت `20261201000001`.
