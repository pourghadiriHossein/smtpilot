# 🗄️ مرجع جداول دیتابیس `smtpilot`

> تمام جداول و ستون‌های PostgreSQL در فایل‌های مهاجرت `backend/migrations/20261125000001_CreateInitialSchema.sql`، `backend/migrations/20261126000001_AddIndexesAndCheckConstraints.sql`، `backend/migrations/20261128000001_CreateEndpointsTable.sql`، `backend/migrations/20261128000002_CreatePermissionsAndEndpointPermissionTables.sql`، `backend/migrations/20261128000003_AddServiceAndAgsUserRoleTables.sql` و `backend/migrations/20261128000004_CreatePermissionRoleTable.sql` به صورت استاندارد **`snake_case`** تعریف شده‌اند. مقادیر Enumها در دیتابیس به صورت `snake_case` (مثل `warming_up`، `dry_run`، `hard_bounce`) ذخیره می‌شوند. تمام جداول دارای `id` از نوع `UUID` هستند و یکتایی روی جداول Soft Delete فقط برای رکوردهای `deleted_at IS NULL` اعمال می‌شود.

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

### 🗄️ جدول: `suppressions`
**هدف:** لیست توقف گیرندگان (Hard Bounce، شکایت اسپم، لغو اشتراک یا مسدودسازی دستی) برای جلوگیری از ارسال مجدد و حفظ اعتبار IP.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `email` | ایمیل مسدودشده (به صورت lowercase) |
| `reason` | دلیل (`hardBounce`, `spamComplaint`, `unsubscribe`, `manual`) |
| `detail` | کد خطای تشخیصی یا توضیح بیشتر |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم |

---

### 🗄️ جدول: `webhook_endpoints`
**هدف:** ثبت آدرس‌های Webhook سیستم برای اطلاع‌رسانی لحظه‌ای رویدادهای تحویل، Bounce و شکایت اسپم.

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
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
| `path` | الگوی Regex مسیر اندپوینت (مثلاً `^api/v1/ip-pools/[^/]+$`) |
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
| `preferred_language` | زبان پیش‌فرض کاربر برای پنل و ایمیل‌ها (`fa`, `en`، پیش‌فرض `fa`) |
| `notify_pricing_changes` | دریافت ایمیل اطلاع‌رسانی هنگام تغییر تعرفه‌ها (بولین، پیش‌فرض `true`) |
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
| `accept_replies` | آیا صندوق ایمیل پاسخ‌پذیر است (بولین، پیش‌فرض `true`؛ برای حساب‌های یک‌طرفه `false`) |
| `status` | وضعیت اکانت (`active`, `inactive`, `suspended` — کاربر فقط مجاز به تغییر `active <-> inactive` و ادمین مجاز به `suspended` است) |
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

---

### 🗄️ جدول: `servers`
**هدف:** نگهداری رکورد تک‌ردیفه وضعیت سرور (`without_super_admin` / `init` / `active` / `inactive`)، دامنه، IPهای سرور، دیسک ذخیره‌سازی (`local` / `s3`)، وضعیت گواهی داخلی Certbot SSL و تاریخ انقضا و مراحل راه‌اندازی در `meta.steps` (`20261205000002`, `20261206000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `status` | وضعیت سرور (`without_super_admin`, `init`, `active`, `inactive`) |
| `domain` | دامنه اصلی پنل |
| `mail_hostname` | هاست‌نیم ایمیل سرور (مثل `mail.smart-space.xyz`) |
| `ipv4` | آدرس IPv4 سرور |
| `ipv6` | آدرس IPv6 اختیاری سرور |
| `enforce_domain_only` | مسدودسازی دسترسی مستقیم با IP پس از فعال‌سازی SSL |
| `ssl_status` | وضعیت گواهی SSL (`pending`, `active`, `expired`, `failed`) |
| `ssl_certbot_email` | ایمیل ثبت‌شده برای Certbot |
| `ssl_privkey_path` | مسیر کلید خصوصی گواهی SSL |
| `ssl_fullchain_path` | مسیر زنجیره کامل گواهی SSL |
| `ssl_expires_at` | تاریخ انقضای گواهی SSL |
| `storage_disk` | دیسک ذخیره‌سازی فایل‌ها (`local` یا `s3`) |
| `meta` | JSON مراحل راه‌اندازی (`steps`) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `media`
**هدف:** نگهداری متادیتای فایل‌های آپلودشده و ضمیمه‌های Offload شده روی دیسک لوکال یا S3 (`20261206000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `disk` | نام دیسک ذخیره‌سازی (`local` یا `s3`) |
| `object_key` | کلید/مسیر فایل در دیسک یا باکت S3 |
| `original_name` | نام اصلی فایل |
| `extension` | پسوند فایل |
| `mime_type` | نوع MIME فایل |
| `size` | حجم فایل به بایت |
| `checksum` | هش SHA-256 فایل |
| `owner_scope` | مالکیت فایل (`user` یا `server`) |
| `user_id` | کلید خارجی اختیاری به `users(id)` |
| `mail_account_id` | کلید خارجی اختیاری به `mail_accounts(id)` |
| `server_mail_account_id` | کلید خارجی اختیاری به `server_mail_accounts(id)` |
| `mail_log_id` | کلید خارجی اختیاری به `mail_logs(id)` برای حذف آبشاری پیوست هنگام حذف پیام |
| `purpose` | کاربرد فایل (مانند `email_attachment`, `bimi_logo`, `general`) |
| `is_billable` | آیا در محاسبه هزینه ساعتی Storage لحاظ می‌شود (بولین؛ فقط پیوست‌های بارگذاری‌شده `true` هستند) |
| `meta` | متادیتای JSON فایل (مثل `scope` و `domain`) |
| `created_at` | زمان ایجاد |
| `updated_at` | زمان آخرین ویرایش |
| `deleted_at` | زمان حذف نرم (Soft Delete) |

---

### 🗄️ جدول: `server_domains` (جدول اختصاصی دامنه سرور)
**هدف:** جداسازی دامنه اصلی زیرساخت سرور و ارسال ایمیل‌های سیستمی (`OTP`) از جدول دامنه‌های مشتریان (`domains`) همراه با پیکربندی DKIM و BIMI (`20261208000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `domain` | نام دامنه با حروف کوچک (یکتا بین رکوردهای فعال) |
| `ssl_status` | وضعیت گواهی SSL (`pending`, `active`, `expired`, `failed`) |
| `privkey_path` | مسیر فایل کلید خصوصی SSL (اختیاری) |
| `fullchain_path` | مسیر فایل زنجیره گواهی SSL (اختیاری) |
| `dkim_selector` | سلکتور DKIM دامنه سرور (اختیاری) |
| `dkim_public_key` | کلید عمومی DKIM برای رکورد TXT (اختیاری) |
| `dkim_private_key` | کلید خصوصی RSA برای امضای DKIM (در خروجی JSON برگردانده نمی‌شود) |
| `mx_verified`, `spf_verified`, `dkim_verified`, `dmarc_verified` | وضعیت تایید رکوردهای DNS |
| `dns_status` | وضعیت کلی DNS (`pending`, `partial`, `verified`) |
| `last_dns_checked_at` | زمان آخرین بررسی DNS (اختیاری) |
| `status` | وضعیت دامنه (`active`, `inactive`) |
| `admin_permit` | مجوز ارسال (پیش‌فرض `true`) |
| `meta` | متادیتای JSONB (شامل `role` و `bimiLogoUrl`) |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `server_domain_dns_records`
**هدف:** نگهداری رکوردهای DNS موردنیاز دامنه سرور (شامل `A`, `AAAA`, `MX`, `SPF`, `DKIM`, `DMARC`, `BIMI`) به صورت فقط‌خواندنی در پنل مدیریت (`20261208000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `server_domain_id` | کلید خارجی به `server_domains(id)` |
| `type` | نوع استاندارد DNS با حروف کوچک (`a`, `aaaa`, `cname`, `txt`, `mx`, `ns`, `srv`, `ptr`, `caa`, `soa`, `aname`) |
| `name` | نام رکورد DNS |
| `value` | مقدار رکورد DNS |
| `ttl` | زمان کش بر حسب ثانیه (پیش‌فرض `3600`) |
| `priority`, `purpose` | اولویت و کاربرد رکورد (مثل `bimi`, `dkim`, `spf_root`) |
| `verification_status` | وضعیت تایید (`pending`, `verified`, `failed`) |
| `verified_at`, `last_checked_at` | زمان تایید و آخرین بررسی |
| `is_proxied`, `provider_record_id`, `meta` | تنظیمات پروکسی و متادیتای JSONB |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `server_mail_accounts`
**هدف:** نگهداری صندوق‌های ایمیل اختصاصی سرور (مانند `noreply@<domain>`) مستقل از اکانت‌های کاربران (`20261208000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `server_domain_id` | کلید خارجی به `server_domains(id)` |
| `local_part`, `email` | بخش محلی و آدرس کامل ایمیل با حروف کوچک (یکتا بین رکوردهای فعال) |
| `display_name` | نام نمایشی فرستنده (اختیاری) |
| `password_hash` | هش Argon2 رمز عبور (در خروجی JSON حذف می‌شود) |
| `accept_replies` | آیا حساب پاسخ‌پذیر است (پیش‌فرض `true`؛ برای `noreply` مقدار `false`) |
| `status` | وضعیت حساب (`active`, `suspended`) |
| `last_login_at` | زمان آخرین ورود |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `server_mail_logs`
**هدف:** ثبت لاگ ایمیل‌های سیستمی و OTP ارسال‌شده از طریق `server_mail_accounts` (`20261208000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `server_mail_account_id` | کلید خارجی به `server_mail_accounts(id)` |
| `server_domain_id` | کلید خارجی به `server_domains(id)` |
| `from_email`, `to_email`, `subject` | فرستنده، گیرنده و موضوع ایمیل |
| `body_text`, `body_html` | بدنه متنی و HTML ایمیل |
| `message_id`, `dkim_signed` | شناسه پیام و وضعیت امضای DKIM |
| `status`, `smtp_response` | وضعیت ارسال (`queued`, `dry_run`, `delivered`, `failed`) و پاسخ SMTP |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `profiles` (سرویس `ags`)
**هدف:** نگهداری اطلاعات اختیاری حقیقی یا حقوقی هر کاربر به صورت رابطه ۱ به ۱ برای صدور فاکتورهای رسمی/غیررسمی (`20261212000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id` | کلید خارجی یکتا به `users(id)` (روی رکوردهای فعال `WHERE deleted_at IS NULL`) |
| `profile_type` | نوع شخصیت (`natural` حقیقی یا `legal` حقوقی) |
| `first_name`, `last_name`, `national_code` | نام، نام خانوادگی و کد ملی (حقیقی) |
| `company_name`, `economic_code`, `registration_number`, `national_id` | مشخصات شرکت (حقوقی) |
| `phone`, `postal_code`, `address` | اطلاعات تماس و نشانی پستی |
| `meta` | متادیتای JSONB |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `notifications` (سرویس `ags`)
**هدف:** ثبت اعلانات پنل کاربری با تفکیک خوانده‌شده/خوانده‌نشده و ثبت زمان ارسال ایمیل متناظر (`20261212000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id` | کلید خارجی به `users(id)` |
| `notification_type` | نوع اعلان (مثلاً `general`, `storage_warning`, `pricing_change`) |
| `title`, `body` | عنوان و متن اعلان |
| `is_read`, `read_at` | وضعیت خوانده‌شدن و زمان مطالعه |
| `email_dispatched_at` | زمان ارسال ایمیل متناظر از طریق صف |
| `meta` | متادیتای JSONB |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `jobs`
**هدف:** صف تراکنشی مبتنی بر PostgreSQL (`FOR UPDATE SKIP LOCKED`) برای پردازش کارهای پس‌زمینه مانند ارسال ایمیل اعلانات و پردازش‌های مالی آینده (`20261212000001`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `queue`, `job_type`, `payload` | نام صف، نوع کار و داده JSONB |
| `status` | وضعیت صف (`pending`, `processing`, `completed`, `failed`) |
| `attempts`, `max_attempts` | تعداد تلاش‌ها و سقف مجاز تلاش |
| `available_at`, `locked_at`, `locked_by`, `completed_at`, `last_error` | زمان‌بندی، قفل Worker، زمان اتمام و آخرین خطا |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `wallets` (سرویس `asset`)
**هدف:** نگهداری کیف پول ریالی (`IRR`) هر کاربر؛ موجودی منحصراً در اثر کسر ساعتی فضای ذخیره‌سازی می‌تواند منفی شود تا چرخه ۵ روزه بدهی اجرا گردد (`20261212000002`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id` | کلید خارجی یکتا به `users(id)` (روی رکوردهای فعال `WHERE deleted_at IS NULL`) |
| `currency` | واحد پول (پیش‌فرض `IRR`) |
| `balance_irr` | موجودی صحیح ریالی (`BIGINT`، مجاز به منفی شدن در صورت بدهی ذخیره‌سازی) |
| `status` | وضعیت کیف پول (`active`, `frozen`) |
| `debt_started_at`, `last_debt_warning_day` | زمان شروع منفی شدن موجودی و آخرین روز هشدار ارسال‌شده (۱ تا ۵) |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `wallet_transactions` (سرویس `asset`)
**هدف:** دفتر کل تغییرناپذیر تراکنش‌های کیف پول ریالی با کلید یکتای جلوگیری از تکرار (`idempotency_key`) و اسنپ‌شات تعرفه لحظه‌ای در `meta` (`20261212000002`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `wallet_id`, `user_id` | کلیدهای خارجی به `wallets(id)` و `users(id)` |
| `tx_type` | نوع تراکنش (`deposit_gateway`, `deposit_manual`, `admin_gift`, `storage_hourly_charge`, `convert_to_pilo`, `adjustment`) |
| `amount_irr`, `balance_before`, `balance_after` | مبلغ علامت‌دار ریالی و موجودی قبل/بعد تراکنش |
| `idempotency_key` | کلید یکتای جلوگیری از کسر/شارژ تکراری (مثل `storage_hourly:<user>:<hour>`) |
| `reference_type`, `reference_id` | مرجع عملیات متناظر |
| `description`, `meta` | شرح و متادیتای تعرفه/مصرف JSONB |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `pilo_wallets` (سرویس `asset`)
**هدف:** موجودی مرکزی توکن ارسال ایمیل (`pilo`) هر کاربر؛ غیرمنفی و قابل انتقال یک‌طرفه به اکانت‌های ایمیل (`20261212000002`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id` | کلید خارجی یکتا به `users(id)` (`WHERE deleted_at IS NULL`) |
| `balance` | تعداد صحیح توکن پیلو (`>= 0`) |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `mail_account_pilo_balances` (سرویس `asset`)
**هدف:** نگهداری سهمیه `pilo` اختصاص‌یافته به هر `mail_accounts` با پایش هشدار زیر ۱۰٪ و مسدودسازی خودکار در موجودی صفر (`20261212000002`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id`, `mail_account_id` | کلیدهای خارجی به `users(id)` و `mail_accounts(id)` (یکتا روی هر اکانت فعال) |
| `balance` | موجودی صحیح پیلو اکانت (`>= 0`) |
| `last_allocated_balance` | آخرین سقف شارژ تخصیص‌یافته جهت محاسبه آستانه ۱۰٪ |
| `low_balance_alert_sent` | بولین جلوگیری از ارسال تکراری اعلان افت به زیر ۱۰٪ |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |

---

### 🗄️ جدول: `pilo_transactions` (سرویس `asset`)
**هدف:** دفتر کل تغییرناپذیر تراکنش‌های پیلو شامل چرخه بلوکه (`held`)، قطعی (`committed`) و بازگشت جبرانی متصل به تراکنش والد (`parent_transaction_id`) (`20261212000002`).

| نام ستون | توضیحات |
| :--- | :--- |
| `id` | شناسه یکتای UUID |
| `user_id`, `mail_account_id` | کاربر و اکانت ایمیل (در تخصیص/ارسال/بازگشت) |
| `tx_type` | نوع تراکنش (`convert_from_wallet`, `admin_gift`, `allocate_to_account`, `receive_from_central`, `mail_send_charge`, `refund`) |
| `status` | وضعیت (`committed`, `held`, `refunded`) |
| `amount`, `balance_before`, `balance_after` | مقدار علامت‌دار پیلو و موجودی قبل/بعد |
| `parent_transaction_id`, `wallet_transaction_id`, `mail_log_id` | ارتباط زنجیره‌ای برای برگشت خطای ارسال و ردیابی |
| `description`, `meta` | شرح و متادیتای تعرفه JSONB |
| `created_at`, `updated_at`, `deleted_at` | زمان ایجاد، ویرایش و حذف نرم |
