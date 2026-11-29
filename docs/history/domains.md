# 🌐 تاریخچه Entity: `ManagedDomain` & `DomainDnsRecord` (`domains`, `domain_dns_records`)

## ۱۴۰۵/۰۹/۰۸ (۲۰۲۶/۱۱/۲۹) — جداول `domains` و `domain_dns_records`، قفل دامنه، SSL/Certbot و SSR SEO
- **خواسته کاربر:**
  - افزودن دسته `seo` و `ssl` به `settings.json` و پیاده‌سازی تزریق سمت سرور (SSR) متاتگ‌های SEO و `/robots.txt` و `/sitemap.xml` توسط Rust بدون نیاز به Node.js در پروداکشن.
  - مدیریت SSL در پنل با دو حالت `external` (مانند آروان کلود HTTP) و `internal` (تشخیص نصب Certbot، نصب خودکار، دریافت گواهی SSL و ذخیره مسیر کلیدها در `settings` و `domains`).
  - ایجاد جدول `domains` و جدول `domain_dns_records` (با ستون `meta` از نوع `JSONB`)؛ قفل‌شدن دامنه پنل پس از انتقال از IP به دامنه و تولید خودکار رکوردهای DNS ارسال ایمیل (مشابه Stalwart).
- **تصمیم و پیاده‌سازی:**
  - مهاجرت `backend/migrations/20261129000003_AddSeoSslCategoriesAndDomainsTables.sql`.
  - پیاده‌سازی `SystemCertbotManager` (`certbot.rs`)، `ManagedDomainRepository` (`postgres/domains.rs` و `in_memory_store.rs`)، و منطق تولید ۹ رکورد DNS (`A`, `MX`, `SPF`, `DKIM`, `DMARC`, `MTA-STS`, `TLS-RPT`, `CNAME`) در `SettingService::switch_to_domain`.
  - افزودن دستور CLI `reset-host-lock` و استثنای `/api/v1/health` در `host_enforcement_middleware`.
