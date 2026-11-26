# 🏗️ معماری Clean Architecture و اصول SOLID در `smtpilot`

## ۱. لایه‌بندی ۴-گانه در Rust Workspace

```text
smtpilot-api (Presentation / HTTP Controllers / Watchdog)
       │
       ▼
smtpilot-application (Use Cases / Validation / Guards)
       │
       ▼
smtpilot-domain (Entities / PatchField<T> / AppError / Traits)
       ▲
       │ (implements traits)
smtpilot-infrastructure (MIME / DKIM / Bounce Parser / DNSBL / Transport / Store)
```

## ۲. تطبیق دقیق با ۵ اصل SOLID

1. **Single Responsibility Principle (SRP):**
   - کنترلرهای `smtpilot-api` صرفاً درخواست HTTP را به DTO نگاشت کرده و به سرویس مربوطه پاس می‌دهند.
   - `DeletionDependencyGuard` فقط مسئول چک کردن تداخل حذف است.
   - `StalwartMimeComposer` فقط MIME می‌سازد؛ `RsaDkimSigner` فقط کلید و امضای DKIM تولید می‌کند؛ `SystemDnsInspector` فقط استعلام DNS/DNSBL می‌گیرد.
2. **Open/Closed Principle (OCP):**
   - موتور ذخیره‌سازی `PgStore` (با `sqlx` روی PostgreSQL) و `InMemoryStore` هر دو Traitهای `smtpilot-domain` را پیاده‌سازی می‌کنند و بدون تغییر در `smtpilot-application` جایگزین یکدیگر می‌شوند. ترکیب وابستگی‌ها در `smtpilot-api/src/state.rs` از طریق `Repositories` و `Adapters` انجام می‌شود.
3. **Liskov Substitution Principle (LSP):**
   - تمام پیاده‌سازی‌های Mock (در تست‌های `integration_tests.rs`) و پیاده‌سازی‌های واقعی بدون تغییر رفتار قراردادی جایگزین یکدیگر می‌شوند.
4. **Interface Segregation Principle (ISP):**
   - Traitها به صورت مجزا تعریف شده‌اند (`TenantRepository`, `SendingIpRepository`, `MimeComposer`, `DkimSigner`, `DnsInspector`, `MailTransport`, `BounceParser`).
5. **Dependency Inversion Principle (DIP):**
   - لایه `smtpilot-application` هیچ وابستگی به `smtpilot-infrastructure` یا `axum` ندارد و تنها از طریق `Arc<dyn Trait>` با لایه‌های بیرونی کار می‌کند.

## ۳. استانداردهای سخت‌گیرانه API

- **Tri-State Partial Update (`PatchField<T>`):**
  - کلید غایب در JSON -> `Unspecified` (بدون تغییر و بدون اعتبارسنجی)
  - مقدار صریح `null` -> `Null` (روی فیلدهای اجباری خطای `422` و روی فیلدهای Nullable مقدار `None`)
  - مقدار برابر با مقدار فعلی -> No-op (`updatedAt` دست‌نخورده می‌ماند و `200 OK` برمی‌گردد).
- **DELETE Dependency Conflict (`409 Conflict`):**
  - پیش از Soft Delete، وجود رکوردهای فعال در جداول وابسته بررسی می‌شود و در صورت وجود، خطای `409` همراه با `data.dependentTables` برگردانده می‌شود.
