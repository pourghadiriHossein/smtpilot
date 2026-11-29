-- Expand settings categories (seo, ssl) and create AGS domains and domain_dns_records tables

ALTER TABLE settings
    DROP CONSTRAINT chk_settings_category,
    ADD CONSTRAINT chk_settings_category CHECK (
        category IN ('general', 'dns', 'seo', 'ssl', 'security', 'mail', 'notifications')
    );

CREATE TABLE domains (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    domain VARCHAR(255) NOT NULL,
    ssl_status VARCHAR(16) NOT NULL DEFAULT 'invalid',
    privkey_path TEXT NULL,
    fullchain_path TEXT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    admin_permit BOOLEAN NOT NULL DEFAULT FALSE,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    CONSTRAINT chk_domains_ssl_status CHECK (ssl_status IN ('valid', 'invalid')),
    CONSTRAINT chk_domains_status CHECK (status IN ('active', 'inactive'))
);

CREATE UNIQUE INDEX uq_domains_domain_active
    ON domains(domain) WHERE deleted_at IS NULL;
CREATE INDEX idx_domains_user_id
    ON domains(user_id) WHERE deleted_at IS NULL;

CREATE TABLE domain_dns_records (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    domain_id UUID NOT NULL REFERENCES domains(id) ON DELETE CASCADE,
    type VARCHAR(16) NOT NULL,
    name VARCHAR(255) NOT NULL,
    value TEXT NULL,
    ttl INTEGER NULL,
    is_proxied BOOLEAN NOT NULL DEFAULT FALSE,
    provider_record_id VARCHAR(255) NULL,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    CONSTRAINT chk_domain_dns_records_type CHECK (
        type IN ('a', 'aaaa', 'cname', 'txt', 'mx', 'ns', 'srv', 'ptr', 'caa', 'soa', 'spf', 'dkim', 'aname')
    )
);

CREATE INDEX idx_domain_dns_records_domain_id
    ON domain_dns_records(domain_id) WHERE deleted_at IS NULL;
