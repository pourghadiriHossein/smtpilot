# 🔐 تاریخچه Entity: `Code` (`codes`)

## ۱۴۰۵/۰۹/۰۸ (۲۰۲۶/۱۱/۲۹) — ایجاد جدول `codes` در سرویس AGS
- **خواسته کاربر:** افزودن جدول `codes` در بخش AGS با ستون‌های `id` (UUID)، `user_id` (UUID nullable FK و index)، `destination` (index)، `ip` (nullable)، `language` (enum حروف کوچک `en` / `fa`)، `type` (enum حروف کوچک `email` / `sms`)، `value`، `expired_at` (datetime nullable)، `used_at` (datetime nullable)، `status` (enum حروف کوچک `valid` / `invalid`)، `created_at`، `updated_at` و `deleted_at` (datetime nullable).
- **تصمیم و پیاده‌سازی:**
  - ایجاد مهاجرت `backend/migrations/20261129000001_CreateCodesTable.sql` با کلید خارجی `user_id -> users(id) ON DELETE SET NULL`، محدودیت‌های `CHECK` برای `language`، `type` و `status` و ایندکس‌های جزئی (`WHERE deleted_at IS NULL`) روی `user_id` و `destination`.
  - افزودن enumهای `Language`، `CodeType` و `CodeStatus` با `#[serde(rename_all = "lowercase")]` در `smtpilot-domain/src/enums.rs`.
  - افزودن موجودیت `Code` در `smtpilot-domain/src/entities.rs`.
