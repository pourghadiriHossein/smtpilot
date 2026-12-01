-- Phase 1: Separate Server/Platform Infrastructure (settings) from Mail Domains (domains).

-- 1. Remove server/panel/SSL columns from domains and add mail-domain DNS tracking columns
DROP INDEX IF EXISTS uq_domains_primary_active;

ALTER TABLE domains
    DROP CONSTRAINT IF EXISTS chk_domains_ssl_status,
    DROP COLUMN IF EXISTS is_primary,
    DROP COLUMN IF EXISTS is_locked,
    DROP COLUMN IF EXISTS ns_verified_at,
    DROP COLUMN IF EXISTS ssl_status,
    DROP COLUMN IF EXISTS privkey_path,
    DROP COLUMN IF EXISTS fullchain_path,
    ADD COLUMN mx_verified BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN dns_status VARCHAR(16) NOT NULL DEFAULT 'pending',
    ADD COLUMN last_dns_checked_at TIMESTAMPTZ NULL,
    ADD CONSTRAINT chk_domains_dns_status CHECK (dns_status IN ('pending', 'partial', 'verified'));

-- 2. Rename legacy dns.server_ip setting to dns.server_ipv4 if needed
UPDATE settings
SET key = 'dns.server_ipv4', title = 'Server Public IPv4'
WHERE key = 'dns.server_ip'
  AND deleted_at IS NULL
  AND NOT EXISTS (
      SELECT 1 FROM settings s2 WHERE s2.key = 'dns.server_ipv4' AND s2.deleted_at IS NULL
  );
