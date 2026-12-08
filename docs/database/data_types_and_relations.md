# 📊 ساختار داده‌ها و روابط جداول `smtpilot`

> دیتابیس اصلی: `smtpilot` (PostgreSQL 16)  
> تمام کلیدهای اصلی و خارجی از نوع `UUID` هستند و تمام جداول از حذف نرم (`deleted_at`) پشتیبانی می‌کنند.

---

### 🔗 روابط جداول و سیاست حذف نرم (`Soft Delete`)

تمام جداول از حذف نرم (`deleted_at`) پشتیبانی می‌کنند. تمام اندپوینت‌های `DELETE` به صورت مستقیم رکورد را Soft Delete می‌کنند (`deleted_at` و `updated_at` مقداردهی می‌شوند) و هیچ بررسی تداخل وابستگی یا خطای `409` روی `DELETE` انجام نمی‌شود.

روابط کلید خارجی (`FK`) بین جداول:
- `ip_pools` ← `sending_ips`
- `users` ← `domains`, `mail_accounts`, `mail_logs`, `codes`, `role_user`, `permission_user`
- `domains` ← `domain_dns_records`, `mail_accounts`, `mail_logs`
- `mail_accounts` ← `mail_logs`
- `server_domains` ← `server_domain_dns_records`, `server_mail_accounts`, `server_mail_logs`
- `server_mail_accounts` ← `server_mail_logs`

---

### 📋 تایپ داده‌های جداول

#### 1. `ip_pools`
| ستون | نوع داده |
| :--- | :--- |
| `id` | `uuid, pk` |
| `name` | `varchar(150), unique` |
| `stream_type` | `varchar(40)` |
| `description` | `text, nullable` |
| `created_at`, `updated_at` | `timestamptz` |
| `deleted_at` | `timestamptz, nullable` |

#### 2. `sending_ips`
| ستون | نوع داده |
| :--- | :--- |
| `id` | `uuid, pk` |
| `ip_pool_id` | `uuid, fk -> ip_pools(id)` |
| `ip_address` | `varchar(45), unique` |
| `ehlo_hostname` | `varchar(255)` |
| `ptr_record` | `varchar(255), nullable` |
| `fcrdns_valid` | `bool` |
| `warmup_stage` | `int` |
| `daily_limit` | `int` |
| `sent_today` | `int` |
| `status` | `varchar(30)` |
| `blacklist_hits` | `text[]` |
| `reputation_score` | `int` |
| `last_checked_at` | `timestamptz, nullable` |
| `created_at`, `updated_at` | `timestamptz` |
| `deleted_at` | `timestamptz, nullable` |

#### 3. `suppressions`, `webhook_endpoints`, `inbound_events`
- **`suppressions`**: `id (uuid)`, `email (varchar(255))`, `reason (varchar(40))`, `detail (text, nullable)`, `created_at`, `updated_at`, `deleted_at`.
- **`webhook_endpoints`**: `id (uuid)`, `url (text)`, `events (text[])`, `secret (varchar(128))`, `is_active (bool)`, `created_at`, `updated_at`, `deleted_at`.
- **`inbound_events`**: `id (uuid)`, `event_type (varchar(40))`, `sender_email (varchar(255))`, `recipient_email (varchar(255))`, `diagnostic_code (text, nullable)`, `raw_summary (text, nullable)`, `created_at`, `updated_at`, `deleted_at`.
- **`endpoints`**: `id (uuid, pk)`, `method (varchar(16))`, `service (varchar(32), check in ('ags','domain','mail'))`, `path (varchar(255))`, `need_authentication (bool)`, `need_authorization (bool)`, `created_at (timestamptz)`, `updated_at (timestamptz)`, `deleted_at (timestamptz, nullable)` — با ایندکس یکتای جزئی `uq_endpoints_method_path_active ON (method, path) WHERE deleted_at IS NULL`، `idx_endpoints_service` و محدودیت‌های `chk_endpoints_method` و `chk_endpoints_auth_consistency`.
- **`permissions`**: `id (uuid, pk)`, `key (varchar(150))`, `title (varchar(200))`, `created_at (timestamptz)`, `updated_at (timestamptz)`, `deleted_at (timestamptz, nullable)` — با ایندکس یکتای جزئی `uq_permissions_key_active ON (key) WHERE deleted_at IS NULL`.
- **`endpoint_permission`**: `endpoint_id (uuid, fk -> endpoints on delete cascade)`, `permission_id (uuid, fk -> permissions on delete cascade)` — کلید اصلی ترکیبی `PRIMARY KEY (endpoint_id, permission_id)` و ایندکس `idx_endpoint_permission_permission_id`.
- **`users`**: `id (uuid, pk)`, `username (varchar(150), nullable)`, `email (varchar(255), nullable)`, `country_code (varchar(16), nullable)`, `phone (varchar(32), nullable)`, `password (varchar(255))`, `status (varchar(32), check in ('active','inactive'))`, `email_verify_at (timestamptz, nullable)`, `phone_verify_at (timestamptz, nullable)`, `created_at`, `updated_at`, `deleted_at` — ایندکس‌های یکتای جزئی روی `username`، `email` و `(COALESCE(country_code, ''), phone)` برای `deleted_at IS NULL` همراه با قیدهای `chk_users_identity_present`، `chk_users_email_lower` و `chk_users_username_lower`.
- **`roles`**: `id (uuid, pk)`, `key (varchar(150))`, `title (varchar(200))`, `created_at`, `updated_at`, `deleted_at` — ایندکس یکتای جزئی `uq_roles_key_active ON (key) WHERE deleted_at IS NULL`.
- **`role_user`**: `role_id (uuid, fk -> roles on delete cascade)`, `user_id (uuid, fk -> users on delete cascade)` — `PRIMARY KEY (role_id, user_id)` و `idx_role_user_user_id`.
- **`permission_user`**: `permission_id (uuid, fk -> permissions on delete cascade)`, `user_id (uuid, fk -> users on delete cascade)` — `PRIMARY KEY (permission_id, user_id)` و `idx_permission_user_user_id`.
- **`permission_role`**: `permission_id (uuid, fk -> permissions on delete cascade)`, `role_id (uuid, fk -> roles on delete cascade)` — `PRIMARY KEY (permission_id, role_id)` و `idx_permission_role_role_id`.
- **`codes`**: `id (uuid, pk)`, `user_id (uuid, nullable, fk -> users on delete set null)`, `destination (varchar(255))`, `ip (varchar(64), nullable)`, `language (varchar(16), check in ('en','fa'))`, `type (varchar(16), check in ('email','sms'))`, `purpose (varchar(32), check in ('login','verify_email','verify_phone','reset_password'))`, `value (varchar(255))`, `expired_at (timestamptz, nullable)`, `used_at (timestamptz, nullable)`, `status (varchar(16), check in ('valid','invalid'))`, `created_at`, `updated_at`, `deleted_at` — ایندکس‌های جزئی `idx_codes_user_id`، `idx_codes_destination` و `idx_codes_lookup` روی `deleted_at IS NULL`.
- **`settings`**: `id (uuid, pk)`, `category (varchar(32), check in ('general','dns','seo','ssl','security','mail','notifications'))`, `title (varchar(200))`, `key (varchar(150))`, `value (text, nullable)`, `is_secret (bool)`, `meta (jsonb)`, `created_at`, `updated_at`, `deleted_at` — ایندکس یکتای جزئی `uq_settings_key_active ON (key) WHERE deleted_at IS NULL` و `idx_settings_category`.
- **`domains`**: `id (uuid, pk)`, `user_id (uuid, fk -> users on delete cascade)`, `domain (varchar(255), check domain = lower(domain))`, `status (varchar(16), check in ('active','inactive'))`, `admin_permit (bool)`, `dkim_selector (varchar(64), nullable)`, `dkim_public_key (text, nullable)`, `dkim_private_key (text, nullable)`, `mx_verified (bool)`, `spf_verified (bool)`, `dkim_verified (bool)`, `dmarc_verified (bool)`, `dns_status (varchar(16), check in ('pending','partial','verified'))`, `last_dns_checked_at (timestamptz, nullable)`, `meta (jsonb)`, `created_at`, `updated_at`, `deleted_at` — ایندکس یکتای جزئی `uq_domains_domain_active` و `idx_domains_user_id`.
- **`domain_dns_records`**: `id (uuid, pk)`, `domain_id (uuid, fk -> domains on delete cascade)`, `type (varchar(16), check in ('a','aaaa','cname','txt','mx','ns','srv','ptr','caa','soa','aname'))`, `name (varchar(255))`, `value (text, nullable)`, `ttl (int, nullable)`, `priority (int, nullable, check >= 0)`, `purpose (varchar(40), nullable)`, `verification_status (varchar(16), check in ('pending','verified','failed'))`, `verified_at (timestamptz, nullable)`, `last_checked_at (timestamptz, nullable)`, `is_proxied (bool)`, `provider_record_id (varchar(255), nullable)`, `meta (jsonb)`, `created_at`, `updated_at`, `deleted_at` — ایندکس‌های جزئی `idx_domain_dns_records_domain_id` و `idx_domain_dns_records_domain_type_name`.

---

### 🛡️ ایندکس‌ها، یکتایی جزئی و محدودیت‌های `CHECK` (`20261126000001`)

1. **ایندکس‌های یکتای جزئی (`WHERE deleted_at IS NULL`):**
   - `uq_ip_pools_name_active` روی `ip_pools(name)`
   - `uq_sending_ips_ip_address_active` روی `sending_ips(ip_address)`
   - `uq_suppressions_email_active` روی `suppressions(email)` (از مهاجرت `20261205000001`)

2. **ایندکس‌های جست‌وجو (`WHERE deleted_at IS NULL`):**
   - `idx_sending_ips_ip_pool_id`

3. **محدودیت‌های `CHECK` و نگاشت Enum به `snake_case`:**
   - `ip_pools`: `stream_type IN ('transactional','marketing')`
   - `sending_ips`: `status IN ('active','warming_up','paused','blacklisted')`، `warmup_stage BETWEEN 1 AND 255`، `daily_limit >= 0`، `sent_today >= 0`، `reputation_score BETWEEN 0 AND 100`
   - `suppressions`: `reason IN ('hard_bounce','spam_complaint','unsubscribe','manual')`، `email = lower(email)`
   - `inbound_events`: `event_type IN ('hard_bounce','soft_bounce','spam_complaint','inbound_reply')`
   - `webhook_endpoints`: `url ~ '^https?://'`
   - `mail_accounts` (`20261201000002`):
     - ایندکس یکتای جزئی `uq_mail_accounts_email_active` روی `mail_accounts(email) WHERE deleted_at IS NULL`
     - ایندکس‌های `idx_mail_accounts_domain_active` و `idx_mail_accounts_user_active`
     - محدودیت‌های `quota_mb > 0`، `daily_send_limit > 0`، `accept_replies (bool, default true)` (`20261208000001`)، `status IN ('active','suspended')`، `local_part = LOWER(local_part)`، `email = LOWER(email)`
   - `mail_logs` (`20261201000003`):
     - ایندکس‌های `idx_mail_logs_user_active`، `idx_mail_logs_account_active`، `idx_mail_logs_domain_active` (`WHERE deleted_at IS NULL`)
     - محدودیت `status IN ('queued','dry_run','delivered','failed')`
   - `servers` (`20261205000002`, `20261206000001`):
     - `status IN ('without_super_admin','init','active','inactive')`، `ssl_status IN ('pending','active','expired','failed')`، `storage_disk (text, default 'local')`، `enforce_domain_only (bool)`، `ssl_expires_at (timestamptz, nullable)`، `meta (jsonb)`
   - `media` (`20261206000001`):
     - `disk (text)`، `object_key (text)`، `original_name (text)`، `extension (text)`، `mime_type (text)`، `size (bigint)`، `checksum (text)`، `meta (jsonb)`
     - `domains.bimi_media_id -> media(id)` (`ON DELETE SET NULL`)
   - `server_domains`, `server_domain_dns_records`, `server_mail_accounts`, `server_mail_logs` (`20261208000001`, `20261208000002`):
     - ایندکس یکتای جزئی `uq_server_domains_domain_active` و `uq_server_mail_accounts_email_active` (`WHERE deleted_at IS NULL`)
     - قیدهای `chk_server_domains_domain_lower`، `chk_server_domains_ssl_status` (`pending`,`active`,`expired`,`failed`)، `chk_server_domains_dns_status`، `chk_server_domains_status`، `chk_server_dns_type` (حروف کوچک مطابق `domain_dns_records`)، `chk_server_dns_verif_status`، `chk_server_mail_accounts_email_lower`، `chk_server_mail_accounts_status`، `chk_server_mail_logs_status`
     - ستون `accept_replies (bool, default true)` روی `server_mail_accounts` و `mail_accounts`
