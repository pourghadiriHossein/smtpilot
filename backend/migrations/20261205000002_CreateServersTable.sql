CREATE TABLE IF NOT EXISTS servers (
    id UUID PRIMARY KEY,
    status VARCHAR(16) NOT NULL DEFAULT 'init' CHECK (status IN ('init', 'active', 'inactive')),
    domain VARCHAR(255),
    mail_hostname VARCHAR(255),
    ipv4 VARCHAR(45),
    ipv6 VARCHAR(64),
    enforce_domain_only BOOLEAN NOT NULL DEFAULT FALSE,
    ssl_status VARCHAR(16) NOT NULL DEFAULT 'pending' CHECK (ssl_status IN ('pending', 'active', 'expired', 'failed')),
    ssl_certbot_email VARCHAR(255),
    ssl_privkey_path TEXT,
    ssl_fullchain_path TEXT,
    ssl_expires_at TIMESTAMPTZ,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

UPDATE settings
SET deleted_at = NOW(), updated_at = NOW()
WHERE deleted_at IS NULL
  AND (
    category IN ('dns', 'ssl')
    OR key IN ('general.maintenance_mode', 'mail.default_daily_quota', 'mail.dry_run_mode')
  );
