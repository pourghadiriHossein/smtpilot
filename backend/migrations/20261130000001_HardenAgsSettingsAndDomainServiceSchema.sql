-- Harden AGS (endpoints, users, codes), settings (is_secret & deduplication),
-- and Domain service (domains, domain_dns_records) schemas.

-- 1. AGS endpoints: add 'domain' service
ALTER TABLE endpoints
    DROP CONSTRAINT chk_endpoints_service,
    ADD CONSTRAINT chk_endpoints_service CHECK (service IN ('ags', 'domain', 'mail'));

-- 2. AGS users: normalize case, require at least one identifier, and scope phone uniqueness by country_code
UPDATE users SET email = LOWER(TRIM(email)) WHERE email IS NOT NULL;
UPDATE users SET username = LOWER(TRIM(username)) WHERE username IS NOT NULL;

ALTER TABLE users
    ADD CONSTRAINT chk_users_identity_present CHECK (username IS NOT NULL OR email IS NOT NULL OR phone IS NOT NULL),
    ADD CONSTRAINT chk_users_email_lower CHECK (email IS NULL OR email = LOWER(email)),
    ADD CONSTRAINT chk_users_username_lower CHECK (username IS NULL OR username = LOWER(username));

DROP INDEX IF EXISTS uq_users_phone_active;
CREATE UNIQUE INDEX uq_users_phone_active
    ON users(COALESCE(country_code, ''), phone)
    WHERE deleted_at IS NULL AND phone IS NOT NULL;

-- 3. AGS codes: add purpose and composite lookup index
ALTER TABLE codes
    ADD COLUMN purpose VARCHAR(32) NOT NULL DEFAULT 'verify_email',
    ADD CONSTRAINT chk_codes_purpose CHECK (purpose IN ('login', 'verify_email', 'verify_phone', 'reset_password'));

CREATE INDEX idx_codes_lookup
    ON codes(destination, type, purpose, status, expired_at)
    WHERE deleted_at IS NULL;

-- 4. AGS settings: add is_secret and remove redundant domain/SSL operational keys
ALTER TABLE settings
    ADD COLUMN is_secret BOOLEAN NOT NULL DEFAULT FALSE;

DELETE FROM settings
WHERE key IN (
    'dns.panel_domain',
    'dns.panel_domain_locked',
    'dns.last_ns_verified_at',
    'ssl.privkey_path',
    'ssl.fullchain_path'
);

-- 5. Domain service domains: single source of truth for panel/SSL/DKIM state
UPDATE domains SET domain = LOWER(TRIM(domain));

ALTER TABLE domains
    ADD COLUMN is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN is_locked BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN ns_verified_at TIMESTAMPTZ NULL,
    ADD COLUMN dkim_selector VARCHAR(64) NULL,
    ADD COLUMN dkim_public_key TEXT NULL,
    ADD COLUMN dkim_private_key TEXT NULL,
    ADD COLUMN spf_verified BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN dkim_verified BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN dmarc_verified BOOLEAN NOT NULL DEFAULT FALSE,
    ADD CONSTRAINT chk_domains_domain_lower CHECK (domain = LOWER(domain));

UPDATE domains
SET
    dkim_selector = COALESCE(dkim_selector, NULLIF(meta->>'dkimSelector', '')),
    dkim_private_key = COALESCE(dkim_private_key, NULLIF(meta->>'dkimPrivateKeyPem', '')),
    meta = meta - 'dkimPrivateKeyPem';

CREATE UNIQUE INDEX uq_domains_primary_active
    ON domains(is_primary)
    WHERE deleted_at IS NULL AND is_primary = TRUE;

-- 6. Domain service domain_dns_records: priority, purpose, verification tracking, standard types
ALTER TABLE domain_dns_records
    ADD COLUMN priority INTEGER NULL,
    ADD COLUMN purpose VARCHAR(40) NULL,
    ADD COLUMN verification_status VARCHAR(16) NOT NULL DEFAULT 'pending',
    ADD COLUMN verified_at TIMESTAMPTZ NULL,
    ADD COLUMN last_checked_at TIMESTAMPTZ NULL;

UPDATE domain_dns_records
SET
    purpose = COALESCE(purpose, NULLIF(meta->>'purpose', ''), CASE WHEN type IN ('spf', 'dkim') THEN type ELSE NULL END),
    type = CASE WHEN type IN ('spf', 'dkim') THEN 'txt' ELSE type END;

ALTER TABLE domain_dns_records
    DROP CONSTRAINT chk_domain_dns_records_type,
    ADD CONSTRAINT chk_domain_dns_records_type CHECK (
        type IN ('a', 'aaaa', 'cname', 'txt', 'mx', 'ns', 'srv', 'ptr', 'caa', 'soa', 'aname')
    ),
    ADD CONSTRAINT chk_domain_dns_records_priority CHECK (priority IS NULL OR priority >= 0),
    ADD CONSTRAINT chk_domain_dns_records_verification_status CHECK (
        verification_status IN ('pending', 'verified', 'failed')
    );

CREATE INDEX idx_domain_dns_records_domain_type_name
    ON domain_dns_records(domain_id, type, name)
    WHERE deleted_at IS NULL;
