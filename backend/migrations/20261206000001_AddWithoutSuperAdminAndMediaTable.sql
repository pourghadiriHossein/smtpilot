ALTER TABLE servers DROP CONSTRAINT IF EXISTS servers_status_check;
ALTER TABLE servers
    ADD CONSTRAINT servers_status_check
    CHECK (status IN ('without_super_admin', 'init', 'active', 'inactive'));

ALTER TABLE servers
    ADD COLUMN IF NOT EXISTS storage_disk VARCHAR(32) NOT NULL DEFAULT 'local'
    CHECK (storage_disk IN ('local', 's3'));

CREATE TABLE IF NOT EXISTS media (
    id UUID PRIMARY KEY,
    disk VARCHAR(32) NOT NULL CHECK (disk IN ('local', 's3')),
    object_key TEXT NOT NULL,
    original_name VARCHAR(255) NOT NULL,
    extension VARCHAR(32),
    mime_type VARCHAR(150) NOT NULL,
    size BIGINT NOT NULL CHECK (size >= 0),
    checksum VARCHAR(128) NOT NULL,
    meta JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_media_disk_active
    ON media (disk)
    WHERE deleted_at IS NULL;

ALTER TABLE domains
    ADD COLUMN IF NOT EXISTS bimi_media_id UUID REFERENCES media(id) ON DELETE SET NULL;
