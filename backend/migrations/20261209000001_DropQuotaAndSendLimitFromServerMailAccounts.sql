-- Exempt server mail accounts from storage quota and pilo daily send-token limits.

ALTER TABLE server_mail_accounts
    DROP COLUMN IF EXISTS quota_mb,
    DROP COLUMN IF EXISTS daily_send_limit;
