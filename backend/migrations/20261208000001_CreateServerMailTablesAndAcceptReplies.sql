-- Separate server infrastructure mail (server_domains, server_domain_dns_records,
-- server_mail_accounts, server_mail_logs) from customer/user mail, and add accept_replies
-- flag to both mail_accounts and server_mail_accounts for one-way (no-reply) mailboxes.

ALTER TABLE mail_accounts
    ADD COLUMN IF NOT EXISTS accept_replies BOOLEAN NOT NULL DEFAULT true;

CREATE TABLE IF NOT EXISTS server_domains (
    id                  UUID PRIMARY KEY,
    domain              VARCHAR(255) NOT NULL,
    ssl_status          VARCHAR(24) NOT NULL DEFAULT 'pending',
    privkey_path        VARCHAR(512) NULL,
    fullchain_path      VARCHAR(512) NULL,
    dkim_selector       VARCHAR(100) NULL,
    dkim_public_key     TEXT NULL,
    dkim_private_key    TEXT NULL,
    mx_verified         BOOLEAN NOT NULL DEFAULT false,
    spf_verified        BOOLEAN NOT NULL DEFAULT false,
    dkim_verified       BOOLEAN NOT NULL DEFAULT false,
    dmarc_verified      BOOLEAN NOT NULL DEFAULT false,
    dns_status          VARCHAR(24) NOT NULL DEFAULT 'pending',
    last_dns_checked_at TIMESTAMPTZ NULL,
    status              VARCHAR(24) NOT NULL DEFAULT 'active',
    admin_permit        BOOLEAN NOT NULL DEFAULT true,
    meta                JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at          TIMESTAMPTZ NULL,
    CONSTRAINT chk_server_domains_domain_lower CHECK (domain = LOWER(domain)),
    CONSTRAINT chk_server_domains_ssl_status CHECK (ssl_status IN ('pending', 'active', 'failed')),
    CONSTRAINT chk_server_domains_dns_status CHECK (dns_status IN ('pending', 'partial', 'verified')),
    CONSTRAINT chk_server_domains_status CHECK (status IN ('active', 'inactive'))
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_server_domains_domain_active
    ON server_domains (domain)
    WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS server_domain_dns_records (
    id                  UUID PRIMARY KEY,
    server_domain_id    UUID NOT NULL REFERENCES server_domains(id) ON DELETE CASCADE,
    type                VARCHAR(16) NOT NULL,
    name                VARCHAR(255) NOT NULL,
    value               TEXT NOT NULL,
    ttl                 INTEGER NOT NULL DEFAULT 3600,
    priority            INTEGER NULL,
    purpose             VARCHAR(64) NULL,
    verification_status VARCHAR(24) NOT NULL DEFAULT 'pending',
    verified_at         TIMESTAMPTZ NULL,
    last_checked_at     TIMESTAMPTZ NULL,
    is_proxied          BOOLEAN NOT NULL DEFAULT false,
    provider_record_id  VARCHAR(255) NULL,
    meta                JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at          TIMESTAMPTZ NULL,
    CONSTRAINT chk_server_dns_type CHECK (type IN ('A', 'AAAA', 'CNAME', 'MX', 'TXT', 'NS', 'PTR', 'SRV', 'CAA')),
    CONSTRAINT chk_server_dns_verif_status CHECK (verification_status IN ('pending', 'verified', 'failed'))
);

CREATE INDEX IF NOT EXISTS idx_server_domain_dns_records_domain
    ON server_domain_dns_records (server_domain_id, type, name)
    WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS server_mail_accounts (
    id               UUID PRIMARY KEY,
    server_domain_id UUID NOT NULL REFERENCES server_domains(id) ON DELETE CASCADE,
    local_part       VARCHAR(128) NOT NULL,
    email            VARCHAR(320) NOT NULL,
    display_name     VARCHAR(255) NULL,
    password_hash    TEXT NOT NULL,
    quota_mb         INTEGER NOT NULL DEFAULT 1024,
    daily_send_limit INTEGER NOT NULL DEFAULT 500,
    accept_replies   BOOLEAN NOT NULL DEFAULT true,
    status           VARCHAR(24) NOT NULL DEFAULT 'active',
    last_login_at    TIMESTAMPTZ NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at       TIMESTAMPTZ NULL,
    CONSTRAINT chk_server_mail_accounts_email_lower CHECK (email = LOWER(email)),
    CONSTRAINT chk_server_mail_accounts_status CHECK (status IN ('active', 'suspended'))
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_server_mail_accounts_email_active
    ON server_mail_accounts (email)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_server_mail_accounts_domain
    ON server_mail_accounts (server_domain_id)
    WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS server_mail_logs (
    id                     UUID PRIMARY KEY,
    server_mail_account_id UUID NOT NULL REFERENCES server_mail_accounts(id) ON DELETE CASCADE,
    server_domain_id       UUID NOT NULL REFERENCES server_domains(id) ON DELETE CASCADE,
    from_email             VARCHAR(320) NOT NULL,
    to_email               VARCHAR(320) NOT NULL,
    subject                VARCHAR(512) NOT NULL,
    body_text              TEXT NULL,
    body_html              TEXT NULL,
    message_id             VARCHAR(512) NOT NULL,
    dkim_signed            BOOLEAN NOT NULL DEFAULT false,
    status                 VARCHAR(24) NOT NULL DEFAULT 'queued',
    smtp_response          TEXT NULL,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at             TIMESTAMPTZ NULL,
    CONSTRAINT chk_server_mail_logs_status CHECK (status IN ('queued', 'dry_run', 'delivered', 'failed'))
);

CREATE INDEX IF NOT EXISTS idx_server_mail_logs_account_created
    ON server_mail_logs (server_mail_account_id, created_at DESC)
    WHERE deleted_at IS NULL;
