# 📜 تاریخچه تصمیمات و گفت‌وگوها به تفکیک Entity (`docs/history/`)

این پوشه خلاصه تمام گفت‌وگوها، تصمیمات معماری، خواسته‌های کاربر و تغییرات پیاده‌سازی‌شده را **به تفکیک Entity** نگهداری می‌کند تا در هر زمان مشخص باشد چه تصمیمی و چرا گرفته شده است.

## فهرست فایل‌های تاریخچه
- [tenants_and_api_keys.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/tenants_and_api_keys.md) — `Tenant` و `ApiKey`
- [ip_pools_and_sending_ips.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/ip_pools_and_sending_ips.md) — `IpPool` و `SendingIp`
- [sending_domains.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/sending_domains.md) — `SendingDomain`
- [email_messages.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/email_messages.md) — `EmailMessage`
- [suppressions_inbound_and_webhooks.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/suppressions_inbound_and_webhooks.md) — `Suppression`، `InboundEvent` و `WebhookEndpoint`
- [endpoints.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/endpoints.md) — `Endpoint` (`endpoints`)
- [users_and_roles.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/users_and_roles.md) — `User` و `Role` (`users`, `roles`, `role_user`, `permission_user`)
- [settings.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/settings.md) — `Setting` (`settings`)
- [domains.md](file:///home/pourghadirihossein/Desktop/smtpilot/docs/history/domains.md) — `ManagedDomain` و `DomainDnsRecord` (`domains`, `domain_dns_records`)

## قانون نگهداری
در پایان هر درخواست که تغییری در منطق، API، دیتابیس یا معماری یک Entity ایجاد کند، خلاصه تصمیم و تغییر با تاریخ به فایل مربوط به همان Entity اضافه می‌شود.
