# 🪣 راهنمای ذخیره‌سازی S3 در `smtpilot` و Stalwart

`smtpilot` از تمام سرویس‌های سازگار با **S3** (مانند **MinIO**، **آروان‌کلود S3**، **Cloudflare R2** و **AWS S3**) با امضای استاندارد **AWS SigV4** پشتیبانی می‌کند.

---

## ۱. تنظیمات S3 در پنل ادمین `smtpilot` (`تنظیمات سیستم -> ایمیل`)

تنظیمات زیر بدون نیاز به ری‌استارت سرور، در لحظه قابل تغییر هستند (`backend/registries/settings.json`):

| کلید تنظیم | توضیحات | مثال (آروان‌کلود / MinIO) |
| :--- | :--- | :--- |
| `mail.s3_enabled` | فعال/غیرفعال‌سازی S3 | `true` |
| `mail.s3_endpoint` | آدرس Endpoint سرویس S3 | `https://s3.ir-thr-at1.arvanstorage.ir` یا `http://127.0.0.1:9000` |
| `mail.s3_region` | ناحیه (Region) | `us-east-1` |
| `mail.s3_bucket` | نام باکت (Bucket) | `smtpilot-files` |
| `mail.s3_access_key` | کلید دسترسی (`Access Key`) | `...` |
| `mail.s3_secret_key` | کلید محرمانه (`Secret Key` — مخفی در API) | `...` |
| `mail.s3_public_base_url` | دامنه عمومی/CDN باکت برای فایل‌های لوگوی BIMI (اختیاری) | `https://cdn.smart-space.xyz` |
| `mail.s3_force_path_style` | استفاده از سبک مسیر (`endpoint/bucket/key`) برای MinIO و آروان | `true` |

### کاربردهای خودکار S3 و ساختار سلسله‌مراتبی پوشه‌ها (`smtpilot/`):
تمام فایل‌های ذخیره‌شده در **S3** و **دیسک لوکال** (`MEDIA_LOCAL_DIR`) زیر یک پوشه ریشه واحد به نام `smtpilot/` و با ساختار منظم زیر نگهداری می‌شوند:

| نوع فایل | مسیر سلسله‌مراتبی (`object_key`) | توضیح |
| :--- | :--- | :--- |
| پیوست‌های ایمیل | `smtpilot/message/<media_id>_<filename>.<ext>` | پیوست‌های بیش از ۱۵ تا ۵۰ مگابایت با لینک امضاشده ۷ روزه |
| لوگوی BIMI دامنه‌ها | `smtpilot/domain/bimi/<user_id>/<media_id>.svg` | لوگوی SVG دامنه‌ها برای رکورد `default._bimi.<domain>` |

1. **پیوست‌های حجیم در ارسال ایمیل (بیشتر از ۱۵ تا ۵۰ مگابایت):**
   - فایل‌های تا **۱۵ مگابایت** مستقیم از حافظه (RAM) در بدنه MIME ایمیل قرار می‌گیرند.
   - اگر مجموع پیوست‌ها از **۱۵ مگابایت** بیشتر شود (تا ۵۰ مگابایت)، `smtpilot` فایل‌ها را در `smtpilot/message/...` آپلود کرده و **لینک دانلود امضاشده با اعتبار ۷ روز (Presigned URL)** را داخل متن ایمیل قرار می‌دهد تا سرورهای مقصد (مانند Gmail) ایمیل را به‌دلیل حجم بالا رد نکنند.
2. **آپلود مستقیم لوگوی BIMI (`SVG`):**
   - در فرم افزودن دامنه کاربران، دکمه **آپلود SVG** فایل `.svg` را اعتبارسنجی کرده، در `smtpilot/domain/bimi/<user_id>/<media_id>.svg` (در S3 یا لوکال) ذخیره می‌کند و لینک آن را در رکورد `default._bimi.<domain>` قرار می‌دهد.

---

## ۲. اتصال صندوق‌های ایمیل Stalwart (IMAP / Thunderbird) به S3

اگر می‌خواهید ایمیل‌ها و فایل‌های پیوستی صندوق‌های کاربری (دریافت/ارسال با Thunderbird یا کلاینت IMAP) به‌جای دیسک VPS روی **S3 / MinIO** ذخیره شوند، در فایل تنظیمات Stalwart (`config.toml` داخل حجم `/opt/stalwart-mail/etc/config.toml` یا از پنل ادمین Stalwart در `Storage -> Blob Store`) تنظیمات زیر را قرار دهید:

```toml
[storage]
data = "rocksdb"
fts = "rocksdb"
blob = "s3"
lookup = "rocksdb"
directory = "internal"

[store."s3"]
type = "s3"
bucket = "stalwart-blobs"
region = "us-east-1"
endpoint = "https://s3.ir-thr-at1.arvanstorage.ir" # یا آدرس MinIO مثل http://minio:9000
access-key = "YOUR_ACCESS_KEY"
secret-key = "YOUR_SECRET_KEY"
```

> **نکته:** با این تنظیم، تمام ایمیل‌ها و فایل‌های پیوست صندوق‌ها روی S3 ذخیره می‌شوند و فضای هارد VPS شما فقط برای ایندکس سبک و متادیتا مصرف می‌شود.

---

### 🧹 سرویس پس‌زمینه پاک‌سازی خودکار فایل‌ها و رکوردهای Soft-Delete شده `media` (هر ۲۴ ساعت)
سرویس پس‌زمینه `MediaCleanupService` در `smtpilot-api/src/main.rs` هر ۲۴ ساعت یک‌بار (قابل تنظیم با متغیر محیطی `MEDIA_CLEANUP_INTERVAL_SECS`، مقدار پیش‌فرض `86400` ثانیه) اجرا می‌شود:
1. تمام رکوردهای `media` که `deleted_at IS NOT NULL` دارند را واکشی می‌کند (`MediaRepository::list_soft_deleted`).
2. بر اساس فیلد `disk` (`local` یا `s3`) وجود فایل روی دیسک محلی (`delete_local`) یا باکت S3 (`HEAD` و سپس `DELETE` امضاشده با SigV4 در `delete_object`) بررسی می‌شود:
   - در صورت وجود فایل: ابتدا فایل پاک شده و سپس رکورد دیتابیس به صورت کامل (`hard_delete`) حذف می‌شود.
   - در صورت نبود فایل: مستقیم رکورد از جدول `media` به صورت `hard_delete` حذف می‌شود.
   - در صورت خطای شبکه/دیسک هنگام پاک‌سازی فایل: رکورد برای تلاش مجدد در چرخه بعدی نگه داشته می‌شود.
