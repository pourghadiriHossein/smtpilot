# 📥 پردازش Inbound Bounce (DSN) و شکایات اسپم (ARF/FBL)

## جریان پردازش در `smtpilot`

1. **دریافت گزارش (`POST /api/v1/inbound-events`):**
   - می‌تواند یک ایمیل خام RFC 822 (گزارش DSN از `mailer-daemon` یا گزارش ARF از FBL) یا یک Payload ساختاریافته دریافت کند.
2. **تحلیل با `mail-parser` (`StalwartBounceParser`):**
   - استخراج آدرس گیرنده آسیب‌دیده از بدنه گزارش Bounce (و fallback به هدر `To:` در پیام‌های عادی).
   - تشخیص نوع رویداد:
     - `hardBounce`: کدهای `550`، `user unknown`، `mailbox unavailable` یا عنوان `Delivery Status Notification (Failure)`.
     - `softBounce`: کدهای موقت `421` یا `try again later`.
     - `spamComplaint`: وجود `feedback-type: abuse` یا عنوان `complaint`/`fbl`.
3. **ثبت خودکار در `suppressions`:**
   - به محض شناسایی `hardBounce` یا `spamComplaint`، آدرس گیرنده به صورت خودکار وارد جدول `suppressions` همان مستاجر می‌شود تا ارسال‌های بعدی در لایه API مسدود شده (`status: suppressed`) و به اعتبار IP آسیب نرسد.
