# 🛡️ معماری ضداسپم و تحویل‌پذیری (Deliverability)

## چرا میل‌سرور خام (مثل Stalwart بدون لایه ESP) اسپم می‌شود؟
اسپم شدن ایمیل‌ها تقریباً هیچ‌گاه به دلیل نرم‌افزار میل‌سرور نیست؛ بلکه به دلیل **اعتبار IP (IP Reputation)**، **تنظیمات هویتی (PTR, SPF, DKIM, DMARC)**، **ساختار MIME** و **عدم مدیریت Bounce/Warm-up** رخ می‌دهد.

## ۵ لایه حفاظتی در `smtpilot`

1. **تولید خودکار `text/plain` در MIME (`StalwartMimeComposer`):**
   - ارسال ایمیل‌های HTML-only یکی از سیگنال‌های رایج اسپم است. `smtpilot` با `mail-builder` به صورت خودکار نسخه متنی متناظر را تولید و ساختار `multipart/alternative` می‌سازد.
2. **تزریق استاندارد RFC 8058 (الزام Gmail و Yahoo از ۲۰۲۴):**
   - در صورت ارائه لینک لغو اشتراک، هدرهای `List-Unsubscribe` و `List-Unsubscribe-Post: List-Unsubscribe=One-Click` به پیام اضافه می‌شوند.
3. **امضای 2048-bit RSA DKIM (`RsaDkimSigner`):**
   - هنگام ثبت دامنه، جفت کلید RSA 2048-bit تولید شده و ایمیل‌ها با `a=rsa-sha256; c=relaxed/relaxed` امضا می‌شوند.
4. **جداسازی جریان (Stream Isolation) و Warm-up:**
   - استخرهای IP بین `transactional` و `marketing` جدا می‌شوند و هر IP دارای `daily_limit` متناسب با `warmup_stage` است.
5. **Watchdog زنده ۱۹ بلک‌لیست + Circuit Breaker:**
   - `SystemDnsInspector` رکوردهای `PTR`, `FCrDNS` و ۱۹ لیست سیاه عمومی (`zen.spamhaus.org`, `b.barracudacentral.org`, `bl.spamcop.net`, `dnsbl.justspam.org` و...) را چک می‌کند و در صورت لیست شدن، وضعیت IP به `blacklisted` تغییر یافته و از چرخه ارسال خارج می‌شود.

## نتیجه بررسی عملی رنج `46.209.12.18` تا `46.209.12.30` (تاریخ ۱۴۰۵/۰۹/۰۴)
- **ASN:** `AS42337` (Respina Networks) — ثبت‌شده در RIPE با توضیح `PPPOE customers in Sari`.
- **۱۱ آدرس پاک در ۱۹ DNSBL:** `.18` تا `.24` و `.27` تا `.30` (بدون PTR).
- **`46.209.12.25`:** پاک در DNSBL اما دارای دو PTR فعال (`mail.arianahad.com.`, `mail.rahito.com.`).
- **`46.209.12.26`:** لیست‌شده در **`b.barracudacentral.org`** و **`dnsbl.justspam.org`** (`127.0.0.2`).
