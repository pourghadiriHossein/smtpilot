-- Phase 1: Media ownership/billing flags, 3-state mail_accounts status (without quota_mb / daily_send_limit),
-- user language & pricing notification preferences, 1-to-1 user profiles, notifications, and transactional job queue.

-- 1. mail_accounts: remove quota_mb and daily_send_limit; expand status to active | inactive | suspended
ALTER TABLE mail_accounts
    DROP COLUMN IF EXISTS quota_mb,
    DROP COLUMN IF EXISTS daily_send_limit;

DO $$
DECLARE
    r RECORD;
BEGIN
    FOR r IN
        SELECT conname
        FROM pg_constraint
        WHERE conrelid = 'mail_accounts'::regclass
          AND contype = 'c'
          AND pg_get_constraintdef(oid) LIKE '%status%'
    LOOP
        EXECUTE format('ALTER TABLE mail_accounts DROP CONSTRAINT %I', r.conname);
    END LOOP;
END $$;

ALTER TABLE mail_accounts
    ADD CONSTRAINT chk_mail_accounts_status
    CHECK (status IN ('active', 'inactive', 'suspended'));

-- 2. media: explicit ownership, mail_log link, purpose, and is_billable flag
ALTER TABLE media
    ADD COLUMN IF NOT EXISTS owner_scope VARCHAR(16) NOT NULL DEFAULT 'server' CHECK (owner_scope IN ('user', 'server')),
    ADD COLUMN IF NOT EXISTS user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS mail_account_id UUID REFERENCES mail_accounts(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS server_mail_account_id UUID REFERENCES server_mail_accounts(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS mail_log_id UUID REFERENCES mail_logs(id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS purpose VARCHAR(64) NOT NULL DEFAULT 'general',
    ADD COLUMN IF NOT EXISTS is_billable BOOLEAN NOT NULL DEFAULT false;

-- Best-effort backfill of existing media rows from meta
UPDATE media
SET owner_scope = 'user',
    purpose = 'email_attachment',
    is_billable = true
WHERE meta->>'purpose' = 'email_attachment';

UPDATE media
SET owner_scope = 'user',
    purpose = 'bimi_logo',
    is_billable = false
WHERE meta->>'purpose' = 'bimi_logo';

CREATE INDEX IF NOT EXISTS idx_media_owner_scope_user_active
    ON media (owner_scope, user_id)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_media_mail_account_active
    ON media (mail_account_id)
    WHERE deleted_at IS NULL AND mail_account_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_media_mail_log_active
    ON media (mail_log_id)
    WHERE deleted_at IS NULL AND mail_log_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_media_billable_user_active
    ON media (user_id)
    WHERE deleted_at IS NULL AND is_billable = true;

-- 3. users: preferred_language & notify_pricing_changes
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS preferred_language VARCHAR(8) NOT NULL DEFAULT 'fa' CHECK (preferred_language IN ('fa', 'en')),
    ADD COLUMN IF NOT EXISTS notify_pricing_changes BOOLEAN NOT NULL DEFAULT true;

-- 4. profiles: 1-to-1 optional natural/legal profile for users (used later for PDF invoices)
CREATE TABLE IF NOT EXISTS profiles (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    profile_type VARCHAR(16) NOT NULL DEFAULT 'natural' CHECK (profile_type IN ('natural', 'legal')),
    first_name VARCHAR(120),
    last_name VARCHAR(120),
    national_code VARCHAR(32),
    company_name VARCHAR(200),
    economic_code VARCHAR(64),
    registration_number VARCHAR(64),
    national_id VARCHAR(64),
    phone VARCHAR(32),
    postal_code VARCHAR(32),
    address TEXT,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_profiles_user_id_active
    ON profiles (user_id)
    WHERE deleted_at IS NULL;

-- 5. notifications: in-panel read/unread alerts mirrored to email via job queue
CREATE TABLE IF NOT EXISTS notifications (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    notification_type VARCHAR(64) NOT NULL,
    title VARCHAR(255) NOT NULL,
    body TEXT NOT NULL,
    is_read BOOLEAN NOT NULL DEFAULT false,
    read_at TIMESTAMPTZ,
    email_dispatched_at TIMESTAMPTZ,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_notifications_user_unread_active
    ON notifications (user_id, is_read, created_at DESC)
    WHERE deleted_at IS NULL;

-- 6. jobs: PostgreSQL-backed transactional queue
CREATE TABLE IF NOT EXISTS jobs (
    id UUID PRIMARY KEY,
    queue VARCHAR(64) NOT NULL DEFAULT 'default',
    job_type VARCHAR(128) NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    status VARCHAR(24) NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'processing', 'completed', 'failed')),
    attempts INT NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts INT NOT NULL DEFAULT 5 CHECK (max_attempts > 0),
    available_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    locked_at TIMESTAMPTZ,
    locked_by VARCHAR(128),
    completed_at TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_jobs_claimable
    ON jobs (queue, available_at)
    WHERE deleted_at IS NULL AND status = 'pending';
