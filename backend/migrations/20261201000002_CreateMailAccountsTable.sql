-- Phase 3: Create mail_accounts table for Send + Receive mailboxes (SMTP/IMAP/POP3)

CREATE TABLE mail_accounts (
    id UUID PRIMARY KEY,
    domain_id UUID NOT NULL REFERENCES domains(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    local_part TEXT NOT NULL,
    email TEXT NOT NULL,
    display_name TEXT,
    password_hash TEXT NOT NULL,
    quota_mb INTEGER NOT NULL DEFAULT 1024 CHECK (quota_mb > 0),
    daily_send_limit INTEGER NOT NULL DEFAULT 500 CHECK (daily_send_limit > 0),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended')),
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT chk_mail_accounts_local_part_lower CHECK (local_part = LOWER(local_part)),
    CONSTRAINT chk_mail_accounts_email_lower CHECK (email = LOWER(email))
);

CREATE UNIQUE INDEX uq_mail_accounts_email_active
    ON mail_accounts (email)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_mail_accounts_domain_active
    ON mail_accounts (domain_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_mail_accounts_user_active
    ON mail_accounts (user_id)
    WHERE deleted_at IS NULL;
