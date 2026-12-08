-- Align server_domain_dns_records.type CHECK constraint with DnsRecordType::as_str() lowercase values,
-- and align server_domains.ssl_status CHECK constraint with ServerSslStatus::as_str() values.

ALTER TABLE server_domain_dns_records
    DROP CONSTRAINT IF EXISTS chk_server_dns_type;

ALTER TABLE server_domain_dns_records
    ADD CONSTRAINT chk_server_dns_type
    CHECK (type IN ('a', 'aaaa', 'cname', 'txt', 'mx', 'ns', 'srv', 'ptr', 'caa', 'soa', 'aname'));

ALTER TABLE server_domains
    DROP CONSTRAINT IF EXISTS chk_server_domains_ssl_status;

ALTER TABLE server_domains
    ADD CONSTRAINT chk_server_domains_ssl_status
    CHECK (ssl_status IN ('pending', 'active', 'expired', 'failed'));
