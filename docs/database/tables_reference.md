# 🗄️ مرجع جداول دیتابیس `smtpilot`

> تمام جداول و ستون‌های PostgreSQL در فایل‌های مهاجرت `backend/migrations/20261125000001_CreateInitialSchema.sql`، `backend/migrations/20261126000001_AddIndexesAndCheckConstraints.sql`، `backend/migrations/20261128000001_CreateEndpointsTable.sql`، `backend/migrations/20261128000002_CreatePermissionsAndEndpointPermissionTables.sql`، `backend/migrations/20261128000003_AddServiceAndAgsUserRoleTables.sql` و `backend/migrations/20261128000004_CreatePermissionRoleTable.sql` به صورت استاندارد **`snake_case`** تعریف شده‌اند. مقادیر Enumها در دیتابیس به صورت `snake_case` (مثل `warming_up`، `dry_run`، `hard_bounce`) ذخیره می‌شوند. تمام جداول دارای `id` از نوع `UUID` هستند و یکتایی روی جداول Soft Delete فقط برای رکوردهای `deleted_at IS NULL` اعمال می‌شود.

---

### 🗄️ جدول: `tenants`
**هدف:** نگهداری مستاجران (سازمان‌ها یا سرویس‌های استفاده‌کننده از پلتفرم در مدل Multi-Tenant SaaS) به همراه سهمیه ارسال روزانه و ماهانه.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `name` | نام نمایشی مستاجر |
| `slug` | نامک یکتا با فرمت `kebab-case` |
| `status` | وضعیت مستاجر (`active`, `suspended`) |
| `daily_quota` | سقف مجاز ارسال ایمیل در روز |
| `monthly_quota` | سقف مجاز ارسال ایمیل در ماه |
| `sent_today` | تعداد ایمیل‌های ارسال‌شده در روز جاری |
| `sent_this_month` | تعداد ایمیل‌های ارسال‌شده در ماه جاری |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `api_keys`
**هدف:** نگهداری کلیدهای دسترسی API برای هر مستاجر (ذخیره‌سازی امن به صورت هش SHA-256).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `tenant_id` | کلید خارجی به جدول `tenants` |
| `name` | نام دلخواه کلید |
| `key_prefix` | پیشوند قابل نمایش کلید (مثلاً `sk_live_...`) |
| `key_hash` | هش SHA-256 کلید (هرگز در API برگردانده نمی‌شود) |
| `scopes` | آرایه دسترسی‌ها (مثلاً `emails:send`) |
| `last_used_at` | آخرین زمان استفاده از کلید |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `ip_pools`
**هدف:** دسته‌بندی IPهای ارسال برای جداسازی ترافیک `transactional` (مثل OTP) و `marketing` (خبرنامه) جهت محافظت از اعتبار IPها.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `name` | نام یکتای استخر IP |
| `stream_type` | نوع جریان ترافیک (`transactional`, `marketing`) |
| `description` | توضیحات اختیاری استخر |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `sending_ips`
**هدف:** نگهداری آدرس‌های IP اختصاصی ارسال، وضعیت `PTR/FCrDNS`، مرحله Warm-up، سقف روزانه، امتیاز اعتبار و نتایج اسکن بلک‌لیست.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `ip_pool_id` | کلید خارجی به جدول `ip_pools` |
| `ip_address` | آدرس IPv4/IPv6 یکتا |
| `ehlo_hostname` | نام هاست `EHLO/HELO` اختصاصی برای این IP |
| `ptr_record` | رکورد rDNS کشف‌شده در استعلام زنده |
| `fcrdns_valid` | آیا PTR با رکورد `A` و `ehlo_hostname` منطبق است؟ |
| `warmup_stage` | مرحله فعلی Warm-up |
| `daily_limit` | سقف ارسال روزانه بر اساس مرحله Warm-up |
| `sent_today` | تعداد ارسال امروز از این IP |
| `status` | وضعیت (`active`, `warmingUp`, `paused`, `blacklisted`) |
| `blacklist_hits` | لیست بلک‌لیست‌هایی که این IP در آن لیست شده |
| `reputation_score` | امتیاز اعتبار (۰ تا ۱۰۰) |
| `last_checked_at` | زمان آخرین اسکن زنده DNSBL |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `sending_domains`
**هدف:** مدیریت دامنه‌های ارسال متعلق به هر مستاجر، کلیدهای 2048-bit RSA DKIM و وضعیت تایید رکوردهای `SPF`, `DKIM`, `DMARC`.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `tenant_id` | کلید خارجی به جدول `tenants` |
| `ip_pool_id` | کلید خارجی اختیاری به جدول `ip_pools` |
| `domain` | نام دامنه (مثلاً `mail.icot.ir`) |
| `dkim_selector` | سلکتور DKIM (پیش‌فرض `smtpilot`) |
| `dkim_public_key` | مقدار رکورد TXT کلید عمومی DKIM برای ثبت در DNS |
| `dkim_private_key` | کلید خصوصی PEM (هرگز در API افشا نمی‌شود) |
| `spf_verified` | وضعیت تایید رکورد SPF |
| `dkim_verified` | وضعیت تایید رکورد DKIM |
| `dmarc_verified` | وضعیت تایید رکورد DMARC |
| `status` | وضعیت دامنه (`pending`, `verified`, `failed`) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `email_messages`
**هدف:** ثبت لاگ کامل تمام ایمیل‌های ارسالی، IP استفاده‌شده، وضعیت امضای DKIM، تولید خودکار `text/plain`، هدر RFC 8058 و پاسخ SMTP مقصد.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `tenant_id` | کلید خارجی به جدول `tenants` |
| `sending_domain_id` | کلید خارجی به جدول `sending_domains` |
| `sending_ip_id` | کلید خارجی اختیاری به جدول `sending_ips` |
| `from_email` | آدرس فرستنده |
| `to_email` | آدرس گیرنده |
| `subject` | موضوع ایمیل |
| `stream_type` | نوع جریان (`transactional`, `marketing`) |
| `status` | وضعیت (`queued`, `delivered`, `dryRun`, `bounced`, `suppressed`, `failed`) |
| `message_id_header` | هدر یکتای `Message-ID` |
| `dkim_signed` | آیا پیام با DKIM امضا شده است؟ |
| `has_text_fallback` | آیا نسخه `text/plain` در MIME وجود دارد؟ |
| `has_unsubscribe_header` | آیا هدرهای RFC 8058 One-Click Unsubscribe درج شده‌اند؟ |
| `smtp_response` | پاسخ سرور مقصد یا توضیح حالت Dry-Run / Suppression |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `suppressions`
**هدف:** لیست توقف گیرندگان (Hard Bounce، شکایت اسپم، لغو اشتراک یا مسدودسازی دستی) برای جلوگیری از ارسال مجدد و حفظ اعتبار IP.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `tenant_id` | کلید خارجی به جدول `tenants` |
| `email` | ایمیل مسدودشده (به صورت lowercase) |
| `reason` | دلیل (`hardBounce`, `spamComplaint`, `unsubscribe`, `manual`) |
| `detail` | کد خطای تشخیصی یا توضیح بیشتر |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `webhook_endpoints`
**هدف:** ثبت آدرس‌های Webhook هر مستاجر برای اطلاع‌رسانی لحظه‌ای رویدادهای تحویل، Bounce و شکایت اسپم.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `tenant_id` | کلید خارجی به جدول `tenants` |
| `url` | آدرس HTTP/HTTPS مقصد وب‌هوک |
| `events` | آرایه رویدادهای مشترک‌شده |
| `secret` | کلید امضای HMAC وب‌هوک (`whsec_...`) |
| `is_active` | وضعیت فعال بودن وب‌هوک |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `inbound_events`
**هدف:** ثبت رویدادهای ورودی (گزارش‌های DSN Bounce، شکایت‌های ARF/FBL و پاسخ‌های ورودی) جهت تحلیل و بروزرسانی خودکار `suppressions`.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `tenant_id` | کلید خارجی اختیاری به جدول `tenants` |
| `event_type` | نوع رویداد (`hardBounce`, `softBounce`, `spamComplaint`, `inboundReply`) |
| `sender_email` | فرستنده گزارش (مثلاً `mailer-daemon@...`) |
| `recipient_email` | آدرس گیرنده آسیب‌دیده |
| `diagnostic_code` | کد خطای SMTP استخراج‌شده از بدنه پیام |
| `raw_summary` | خلاصه موضوع پیام ورودی |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `endpoints`
**هدف:** نگهداری رجیستری اندپوینت‌های HTTP سیستم و وضعیت نیاز به احراز هویت و بررسی دسترسی برای هر مسیر.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `method` | متد HTTP (`get`, `post`, `put`, `patch`, `delete`) |
| `service` | نام سرویس مالک (`ags` یا `mail`) |
| `path` | الگوی Regex مسیر اندپوینت (مثلاً `^api/v1/tenants/[^/]+$`) |
| `need_authentication` | آیا نیاز به توکن / لاگین بودن دارد؟ |
| `need_authorization` | آیا نیاز به بررسی دسترسی (ACL) دارد؟ |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `permissions`
**هدف:** نگهداری لیست دسترسی‌های سیستم (`key` مطابق `permissions.json` و `title` به صورت PascalCase با فاصله).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `key` | کلید یکتای دسترسی (مثلاً `apiKeys.create`) |
| `title` | عنوان خوانای دسترسی (مثلاً `ApiKeys Create`) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `endpoint_permission`
**هدف:** جدول Pivot برای اتصال هر اندپوینت به دسترسی‌های مورد نیاز آن (کلید اصلی ترکیبی).

| نام ستون | توضیحات |
| :--- | :--- |
| `endpoint_id` | کلید خارجی به `endpoints(id)` (بخش اول کلید اصلی ترکیبی) |
| `permission_id` | کلید خارجی به `permissions(id)` (بخش دوم کلید اصلی ترکیبی) |

---

### 🗄️ جدول: `users` (سرویس `ags`)
**هدف:** نگهداری کاربران سیستم (مدیران و مشتریان) برای احراز هویت و کنترل دسترسی در Access Gateway Service.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `username` | نام کاربری یکتا و اختیاری (روی رکوردهای فعال) |
| `email` | ایمیل یکتا و اختیاری (روی رکوردهای فعال) |
| `country_code` | کد کشور (اختیاری) |
| `phone` | شماره تماس یکتا و اختیاری (روی رکوردهای فعال) |
| `password` | رمز عبور هش‌شده |
| `status` | وضعیت کاربر (`active`, `inactive`) |
| `email_verify_at` | زمان تایید ایمیل (اختیاری) |
| `phone_verify_at` | زمان تایید شماره موبایل (اختیاری) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `roles` (سرویس `ags`)
**هدف:** نگهداری نقش‌های کاربری در سیستم ACL.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `key` | کلید یکتای نقش (روی رکوردهای فعال) |
| `title` | عنوان نمایشی نقش |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `role_user` (سرویس `ags`)
**هدف:** جدول Pivot اتصال نقش‌ها به کاربران (`PRIMARY KEY (role_id, user_id)`).

| نام ستون | توضیحات |
| :--- | :--- |
| `role_id` | کلید خارجی به `roles(id)` |
| `user_id` | کلید خارجی به `users(id)` |

---

### 🗄️ جدول: `permission_user` (سرویس `ags`)
**هدف:** جدول Pivot اعطای مستقیم دسترسی به کاربران (`PRIMARY KEY (permission_id, user_id)`).

| نام ستون | توضیحات |
| :--- | :--- |
| `permission_id` | کلید خارجی به `permissions(id)` |
| `user_id` | کلید خارجی به `users(id)` |

---

### 🗄️ جدول: `permission_role` (سرویس `ags`)
**هدف:** جدول Pivot اتصال دسترسی‌ها به نقش‌ها (`PRIMARY KEY (permission_id, role_id)`).

| نام ستون | توضیحات |
| :--- | :--- |
| `permission_id` | کلید خارجی به `permissions(id)` |
| `role_id` | کلید خارجی به `roles(id)` |

---

### 🗄️ جدول: `codes` (سرویس `ags`)
**هدف:** نگهداری کدهای یک‌بار مصرف، تایید ایمیل/موبایل و بازیابی رمز عبور.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id` | کلید خارجی اختیاری به `users(id)` (ایندکس‌گذاری‌شده) |
| `destination` | مقصد ارسال کد مانند ایمیل یا شماره تماس (ایندکس‌گذاری‌شده) |
| `ip` | آدرس IP درخواست‌کننده (اختیاری) |
| `language` | زبان ارسال از enum حروف کوچک (`en`, `fa`) |
| `type` | نوع کانال ارسال از enum حروف کوچک (`email`, `sms`) |
| `value` | مقدار کد یا توکن |
| `expired_at` | زمان انقضای کد (اختیاری) |
| `used_at` | زمان مصرف شدن کد (اختیاری) |
| `status` | وضعیت اعتبار کد از enum حروف کوچک (`valid`, `invalid`) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `settings` (سرویس `ags`)
**هدف:** نگهداری تنظیمات لحظه‌ای کل سیستم و کنترل دسترسی IP به دامنه بدون نیاز به ری‌استارت.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `category` | دسته‌بندی تنظیمات از enum حروف کوچک (`general`, `dns`, `seo`, `ssl`, `security`, `mail`, `notifications`) |
| `title` | عنوان نمایشی تنظیم |
| `key` | کلید یکتا روی رکوردهای فعال (`WHERE deleted_at IS NULL`) |
| `value` | مقدار متنی تنظیم (اختیاری) |
| `meta` | متادیتای JSONB (نوع ورودی، گزینه‌ها و وضعیت نیاز به ری‌استارت) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `domains` (سرویس `ags`)
**هدف:** نگهداری دامنه‌های اصلی سیستم و وضعیت SSL و مجوز ادمین برای ارسال ایمیل.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id` | کلید خارجی به `users(id)` |
| `domain` | نام دامنه یکتا (روی رکوردهای فعال) |
| `ssl_status` | وضعیت SSL (`valid`, `invalid`) |
| `privkey_path` | مسیر فایل کلید خصوصی SSL (اختیاری) |
| `fullchain_path` | مسیر فایل گواهی زنجیره کامل SSL (اختیاری) |
| `status` | وضعیت دامنه (`active`, `inactive`) |
| `admin_permit` | تاییدیه مدیر برای فعال‌سازی سرویس (پیش‌فرض `false`) |
| `meta` | متادیتای JSONB (شامل selector و کلید DKIM) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `domain_dns_records` (سرویس `ags`)
**هدف:** نگهداری رکوردهای DNS تولیدشده (مشابه Stalwart) برای دامنه‌های جدول `domains`.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `domain_id` | کلید خارجی به `domains(id)` |
| `type` | نوع رکورد از enum حروف کوچک (`a`, `aaaa`, `cname`, `txt`, `mx`, `ns`, `srv`, `ptr`, `caa`, `soa`, `spf`, `dkim`, `aname`) |
| `name` | نام رکورد DNS |
| `value` | مقدار رکورد DNS (اختیاری) |
| `ttl` | زمان نگهداری کش بر حسب ثانیه (اختیاری) |
| `is_proxied` | وضعیت پروکسی CDN (پیش‌فرض `false`) |
| `provider_record_id` | شناسه رکورد در ارائه‌دهنده خارجی (اختیاری) |
| `meta` | متادیتای JSONB |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `mail_accounts` (سرویس `mail`)
**هدف:** نگهداری اکانت‌های ایمیل (صندوق‌های ارسال و دریافت برای `SMTP`، `IMAP` و `POP3`) روی دامنه‌های تاییدشده جدول `domains`.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `domain_id` | کلید خارجی به `domains(id)` |
| `user_id` | کلید خارجی به `users(id)` (مالک اکانت) |
| `local_part` | بخش محلی ایمیل با حروف کوچک (مثلاً `info`) |
| `email` | آدرس کامل ایمیل با حروف کوچک (مثلاً `info@example.com`)، یکتا برای رکوردهای فعال |
| `display_name` | نام نمایشی فرستنده (اختیاری) |
| `password_hash` | هش Argon2 رمز عبور برای احراز هویت `SMTP`/`IMAP`/`POP3` (در JSON برگردانده نمی‌شود) |
| `quota_mb` | سهمیه فضای صندوق بر حسب مگابایت (`> 0`، پیش‌فرض `1024`) |
| `daily_send_limit` | سقف ارسال روزانه (`> 0`، پیش‌فرض `500`) |
| `status` | وضعیت اکانت (`active`, `suspended`) |
| `last_login_at` | زمان آخرین ورود (اختیاری) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `mail_logs` (سرویس `mail`)
**هدف:** ثبت لاگ و وضعیت ایمیل‌های ارسالی از طریق اکانت‌های ایمیل (`mail_accounts`) به صورت HTTP API یا SMTP.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `mail_account_id` | کلید خارجی به `mail_accounts(id)` |
| `domain_id` | کلید خارجی به `domains(id)` |
| `user_id` | کلید خارجی به `users(id)` |
| `from_email` | آدرس فرستنده |
| `to_email` | آدرس گیرنده |
| `subject` | موضوع ایمیل |
| `body_text` | متن ساده ایمیل (اختیاری) |
| `body_html` | بدنه HTML ایمیل (اختیاری) |
| `message_id` | شناسه استاندارد RFC `Message-ID` |
| `dkim_signed` | آیا ایمیل با کلید DKIM دامنه امضا شده است |
| `status` | وضعیت ارسال (`queued`, `dry_run`, `delivered`, `failed`) |
| `smtp_response` | پاسخ متنی سرور یا لاگ درای‌ران (اختیاری) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |
