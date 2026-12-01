-- Phase 4: Create mail_logs table for mailbox-backed HTTP email dispatch & logs

CREATE TABLE mail_logs (
    id UUID PRIMARY KEY,
    mail_account_id UUID NOT NULL REFERENCES mail_accounts(id) ON DELETE CASCADE,
    domain_id UUID NOT NULL REFERENCES domains(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    from_email TEXT NOT NULL,
    to_email TEXT NOT NULL,
    subject TEXT NOT NULL,
    body_text TEXT,
    body_html TEXT,
    message_id TEXT NOT NULL,
    dkim_signed BOOLEAN NOT NULL DEFAULT FALSE,
    status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'dry_run', 'delivered', 'failed')),
    smtp_response TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE INDEX idx_mail_logs_user_active
    ON mail_logs (user_id, created_at DESC)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_mail_logs_account_active
    ON mail_logs (mail_account_id, created_at DESC)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_mail_logs_domain_active
    ON mail_logs (domain_id, created_at DESC)
    WHERE deleted_at IS NULL;
