-- Add partial unique indexes, lookup indexes, and CHECK constraints

-- 1. Replace full UNIQUE constraints with partial unique indexes so soft-deleted rows do not block reuse
ALTER TABLE tenants DROP CONSTRAINT tenants_slug_key;
CREATE UNIQUE INDEX uq_tenants_slug_active ON tenants(slug) WHERE deleted_at IS NULL;

ALTER TABLE ip_pools DROP CONSTRAINT ip_pools_name_key;
CREATE UNIQUE INDEX uq_ip_pools_name_active ON ip_pools(name) WHERE deleted_at IS NULL;

ALTER TABLE sending_ips DROP CONSTRAINT sending_ips_ip_address_key;
CREATE UNIQUE INDEX uq_sending_ips_ip_address_active ON sending_ips(ip_address) WHERE deleted_at IS NULL;

CREATE UNIQUE INDEX uq_sending_domains_tenant_domain_active ON sending_domains(tenant_id, domain) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX uq_suppressions_tenant_email_active ON suppressions(tenant_id, email) WHERE deleted_at IS NULL;

-- 2. Partial lookup indexes for active records
CREATE INDEX idx_api_keys_tenant_id ON api_keys(tenant_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_sending_ips_ip_pool_id ON sending_ips(ip_pool_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_sending_domains_tenant_id ON sending_domains(tenant_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_sending_domains_ip_pool_id ON sending_domains(ip_pool_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_email_messages_tenant_id_created_at ON email_messages(tenant_id, created_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX idx_email_messages_sending_domain_id ON email_messages(sending_domain_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_email_messages_sending_ip_id ON email_messages(sending_ip_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_webhook_endpoints_tenant_id ON webhook_endpoints(tenant_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_inbound_events_tenant_id_created_at ON inbound_events(tenant_id, created_at DESC) WHERE deleted_at IS NULL;

-- 3. CHECK constraints (enum columns stored as snake_case)
ALTER TABLE tenants
    ADD CONSTRAINT chk_tenants_status CHECK (status IN ('active', 'suspended')),
    ADD CONSTRAINT chk_tenants_daily_quota CHECK (daily_quota >= 0),
    ADD CONSTRAINT chk_tenants_monthly_quota CHECK (monthly_quota >= 0),
    ADD CONSTRAINT chk_tenants_sent_today CHECK (sent_today >= 0),
    ADD CONSTRAINT chk_tenants_sent_this_month CHECK (sent_this_month >= 0),
    ADD CONSTRAINT chk_tenants_slug_format CHECK (slug ~ '^[a-z0-9-]+$');

ALTER TABLE ip_pools
    ADD CONSTRAINT chk_ip_pools_stream_type CHECK (stream_type IN ('transactional', 'marketing'));

ALTER TABLE sending_ips
    ADD CONSTRAINT chk_sending_ips_status CHECK (status IN ('active', 'warming_up', 'paused', 'blacklisted')),
    ADD CONSTRAINT chk_sending_ips_warmup_stage CHECK (warmup_stage BETWEEN 1 AND 255),
    ADD CONSTRAINT chk_sending_ips_daily_limit CHECK (daily_limit >= 0),
    ADD CONSTRAINT chk_sending_ips_sent_today CHECK (sent_today >= 0),
    ADD CONSTRAINT chk_sending_ips_reputation_score CHECK (reputation_score BETWEEN 0 AND 100);

ALTER TABLE sending_domains
    ADD CONSTRAINT chk_sending_domains_status CHECK (status IN ('pending', 'verified', 'failed')),
    ADD CONSTRAINT chk_sending_domains_domain_lower CHECK (domain = lower(domain));

ALTER TABLE email_messages
    ADD CONSTRAINT chk_email_messages_stream_type CHECK (stream_type IN ('transactional', 'marketing')),
    ADD CONSTRAINT chk_email_messages_status CHECK (status IN ('queued', 'delivered', 'dry_run', 'bounced', 'suppressed', 'failed'));

ALTER TABLE suppressions
    ADD CONSTRAINT chk_suppressions_reason CHECK (reason IN ('hard_bounce', 'spam_complaint', 'unsubscribe', 'manual')),
    ADD CONSTRAINT chk_suppressions_email_lower CHECK (email = lower(email));

ALTER TABLE inbound_events
    ADD CONSTRAINT chk_inbound_events_event_type CHECK (event_type IN ('hard_bounce', 'soft_bounce', 'spam_complaint', 'inbound_reply'));

ALTER TABLE webhook_endpoints
    ADD CONSTRAINT chk_webhook_endpoints_url_scheme CHECK (url ~ '^https?://');
