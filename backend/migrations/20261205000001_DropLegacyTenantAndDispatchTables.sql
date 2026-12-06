-- Drop legacy tenant/dispatch tables and tenant_id columns from suppressions, webhook_endpoints, and inbound_events.

DROP INDEX IF EXISTS uq_suppressions_tenant_email_active;
DROP INDEX IF EXISTS idx_webhook_endpoints_tenant_id;
DROP INDEX IF EXISTS idx_inbound_events_tenant_id_created_at;

ALTER TABLE suppressions DROP COLUMN IF EXISTS tenant_id;
CREATE UNIQUE INDEX IF NOT EXISTS uq_suppressions_email_active
    ON suppressions (LOWER(email))
    WHERE deleted_at IS NULL;

ALTER TABLE webhook_endpoints DROP COLUMN IF EXISTS tenant_id;
ALTER TABLE inbound_events DROP COLUMN IF EXISTS tenant_id;

DROP TABLE IF EXISTS email_messages CASCADE;
DROP TABLE IF EXISTS sending_domains CASCADE;
DROP TABLE IF EXISTS api_keys CASCADE;
DROP TABLE IF EXISTS tenants CASCADE;
